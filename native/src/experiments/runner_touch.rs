//! Endless Run gestures. A swipe commits on crossing the threshold. A tap commits on release,
//! so starting a slower swipe never spends a jump. The fixed-step driver also accepts pad and keyboard.
use super::runner_gen::LANES;
use crate::last_input::LastInput;
use crate::safe_area::SafeArea;
use crate::shell::AppState;
use crate::touch::{pause_rect, TouchControls};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use jumpman_sim::mario_runtime::MarioRuntime;
use jumpman_sim::state::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Finger travel (logical px) that makes a swipe. It fires the moment the finger gets this far.
pub const SWIPE_PX: f32 = 24.0;
const TAP_SECS: f32 = 0.32;
const TAP_SLOP: f32 = 16.0;
/// All durations are fixed steps at 30 Hz.
pub const SLIDE_TICKS: u32 = 23;
const JUMP_BUFFER: u32 = 5;
/// A tap completes on release. Allow 100 ms after running off an edge.
const EDGE_GRACE: u32 = 3;
const SLIDE_BUFFER: u32 = 10;
const LANE_STEP: f64 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Left,
    Right,
    Up,
    Down,
    Tap,
}

/// Which way a finger that moved `d` (screen px, y down) swiped, once it has moved [`SWIPE_PX`].
pub fn classify(d: Vec2) -> Option<Gesture> {
    if d.length() < SWIPE_PX {
        return None;
    }
    Some(if d.x.abs() > d.y.abs() {
        if d.x > 0.0 {
            Gesture::Right
        } else {
            Gesture::Left
        }
    } else if d.y < 0.0 {
        Gesture::Up
    } else {
        Gesture::Down
    })
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    origin: Vec2,
    t0: f32,
    swiped: bool,
    dragged: bool,
}

/// Turns fingers into gestures. Times are seconds on any clock.
#[derive(Default, Debug)]
pub struct SwipeTracker {
    fingers: Vec<Finger>,
}

impl SwipeTracker {
    pub fn press(&mut self, id: u64, pos: Vec2, t: f32) {
        if !self.fingers.iter().any(|f| f.id == id) {
            self.fingers.push(Finger {
                id,
                origin: pos,
                t0: t,
                swiped: false,
                dragged: false,
            });
        }
    }

    pub fn moved(&mut self, id: u64, pos: Vec2) -> Option<Gesture> {
        let f = self.fingers.iter_mut().find(|f| f.id == id)?;
        if f.swiped {
            return None;
        }
        let delta = pos - f.origin;
        f.dragged |= delta.length() > TAP_SLOP;
        let gesture = classify(delta)?;
        f.swiped = true;
        Some(gesture)
    }

    pub fn release(&mut self, id: u64, t: f32) -> Option<Gesture> {
        let i = self.fingers.iter().position(|f| f.id == id)?;
        let f = self.fingers.remove(i);
        (!f.swiped && !f.dragged && t - f.t0 <= TAP_SECS).then_some(Gesture::Tap)
    }

    pub fn cancel(&mut self, id: u64) {
        self.fingers.retain(|f| f.id != id);
    }
}

pub fn nearest_lane(z: f64) -> usize {
    (0..LANES.len())
        .min_by(|a, b| (LANES[*a] - z).abs().total_cmp(&(LANES[*b] - z).abs()))
        .unwrap()
}

/// Lateral travel is independent of forward speed, jumping and sliding. Multiple flicks
/// change the destination immediately, but the body still travels through each lane.
#[derive(Debug, Clone)]
pub struct SwipeDriver {
    pub lane: usize,
    side: i8,
    down: bool,
    edge_left: u32,
    jump_wait: u32,
    slide_wait: u32,
    slide_left: u32,
    jump_hold: u32,
}

impl Default for SwipeDriver {
    fn default() -> Self {
        Self {
            lane: 1,
            side: 0,
            down: false,
            edge_left: 0,
            jump_wait: 0,
            slide_wait: 0,
            slide_left: 0,
            jump_hold: 0,
        }
    }
}

impl SwipeDriver {
    pub fn gesture(&mut self, g: Gesture) {
        match g {
            Gesture::Left => self.lane = self.lane.saturating_sub(1),
            Gesture::Right => self.lane = (self.lane + 1).min(LANES.len() - 1),
            Gesture::Up | Gesture::Tap => {
                self.jump_wait = JUMP_BUFFER;
                self.slide_wait = 0;
            }
            Gesture::Down => {
                self.slide_wait = SLIDE_BUFFER;
                self.jump_wait = 0;
                self.jump_hold = 0;
            }
        }
    }

    pub fn controller(&mut self, input: &ControllerSnapshot) {
        // A held stick shouldn't repeat through both lanes. Rearm near neutral.
        let x = input.stick_x;
        let side = if x.abs() < 16. {
            0
        } else if x.abs() > 28. {
            x.signum() as i8
        } else {
            self.side
        };
        if side != self.side && side != 0 {
            self.gesture(if side > 0 { Gesture::Right } else { Gesture::Left });
        }
        self.side = side;
        let down = input.stick_y < -32.;
        if input.button_pressed & A_BUTTON != 0 {
            self.gesture(Gesture::Tap);
        } else if (down && !self.down) || input.button_pressed & Z_TRIG != 0 {
            self.gesture(Gesture::Down);
        }
        self.down = down;
    }

    pub fn apply(&mut self, m: &mut MarioRuntime) -> ControllerSnapshot {
        let mut c = ControllerSnapshot::default();
        let grounded = m.action & ACT_FLAG_AIR == 0;
        let can_move = m.action & (ACT_FLAG_INTANGIBLE | ACT_FLAG_INVULNERABLE) == 0;
        if can_move {
            m.pos[2] += (LANES[self.lane] - m.pos[2]).clamp(-LANE_STEP, LANE_STEP);
        }
        if grounded && can_move {
            self.edge_left = EDGE_GRACE;
        }
        let late = m.action == ACT_FREEFALL && self.edge_left > 0;
        if !grounded {
            self.edge_left = self.edge_left.saturating_sub(1);
        }
        if (grounded || late) && can_move && self.jump_wait > 0 {
            self.edge_left = 0;
            self.jump_wait = 0;
            self.slide_left = 0;
            // Resolve a tap on the landing frame or during a slide as an ordinary running jump.
            // Forwarding A during a crouch slide would trigger the base game's long jump.
            m.set_action(ACT_JUMP, 0.);
            self.jump_hold = 10;
        } else if self.slide_wait > 0 && can_move {
            self.edge_left = 0;
            if grounded {
                self.slide_left = SLIDE_TICKS;
                self.slide_wait = 0;
            } else {
                // Quick descent still needs a floor. Never snap across an open gap.
                m.vel[1] = m.vel[1].min(-52.);
            }
        }
        self.jump_wait = self.jump_wait.saturating_sub(1);
        self.slide_wait = self.slide_wait.saturating_sub(1);
        if !grounded || !can_move {
            self.slide_left = 0;
        } else if self.slide_left > 0 {
            self.slide_left -= 1;
            if m.action != ACT_CROUCH_SLIDE {
                m.set_action(ACT_CROUCH_SLIDE, 0.);
            }
            jumpman_sim::mario_helpers::mario_set_forward_vel(&mut m.state, 32.);
            c.button_down |= Z_TRIG;
        } else if m.action == ACT_CROUCH_SLIDE {
            m.set_action(ACT_WALKING, 0.);
        }
        if self.jump_hold > 0 {
            c.button_down |= A_BUTTON;
            self.jump_hold -= 1;
        }
        c
    }
}

/// The gestures not yet handed to the runner, and whether the swipe controls are on (touch is the last device).
static QUEUE: Mutex<Vec<Gesture>> = Mutex::new(Vec::new());
static ON: AtomicBool = AtomicBool::new(false);

/// The swipe controls are on: Endless Run is up and the last input came from a touch screen.
pub fn swipes_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Take the gestures since the last step.
pub fn drain() -> Vec<Gesture> {
    std::mem::take(&mut *QUEUE.lock().unwrap_or_else(|e| e.into_inner()))
}

fn push(g: impl IntoIterator<Item = Gesture>) {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).extend(g);
}

/// Present while Endless Run is up (the runner inserts it on enter and removes it on exit).
#[derive(Resource, Default)]
pub struct RunnerTouch {
    tracker: SwipeTracker,
    /// The swipe controls were on last frame (the overlay was hidden for them).
    on: bool,
}

pub struct RunnerTouchPlugin;

impl Plugin for RunnerTouchPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PreUpdate,
            read_swipes
                .after(crate::touch::drive_touch)
                .after(crate::last_input::detect)
                .run_if(resource_exists::<RunnerTouch>),
        );
    }
}

/// Whether a finger landing at `pos` may start a gesture: not on the pause button (nor just beside it), not on the
/// top-bar button next to it, not in the bottom and top safe-area strips.
pub fn swipe_zone_allows(pos: Vec2, size: Vec2, area: &SafeArea, top_extra: Option<Rect>) -> bool {
    let pause = pause_rect(size, area.right, area.top);
    let pause = Rect::from_corners(pause.min - Vec2::splat(8.0), pause.max + Vec2::splat(8.0));
    !pause.contains(pos) && !top_extra.is_some_and(|r| r.contains(pos)) && pos.y <= size.y - area.bottom && pos.y >= area.top
}

#[allow(clippy::too_many_arguments)]
fn read_swipes(
    touches: Res<Touches>,
    time: Res<Time<Real>>,
    last: Option<Res<LastInput>>,
    state: Option<Res<AppState>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    area: Res<SafeArea>,
    mut tc: ResMut<TouchControls>,
    mut rt: ResMut<RunnerTouch>,
    buttons: Query<(&super::arcade_hud::KeyButton, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>,
    mut clicks: ResMut<super::dock::DockClicks>,
) {
    let on = last.is_some_and(|l| l.touch());
    if on != rt.on {
        rt.on = on;
        // Hide the stick and the buttons and keep the overlay from grabbing fingers; the pause button stays.
        tc.hide_pad = on;
        tc.suppress = on;
    }
    ON.store(on, Ordering::Relaxed);
    let playing = state.is_none_or(|s| *s == AppState::Playing);
    let Ok(window) = windows.single() else { return };
    if !on || !playing {
        rt.tracker.fingers.clear();
        drain();
        return;
    }
    let t = time.elapsed_secs();
    let mut out = vec![];
    for f in touches.iter_just_pressed() {
        // Hit-test the card the player saw, before the first touch can rebuild the
        // keyboard layout. A button finger never becomes a jump or a buffered swipe.
        if let Some((key, ..)) = buttons.iter().find(|(_, node, transform, visible)| {
            let scale = node.inverse_scale_factor();
            visible.get() && Rect::from_center_size(transform.translation * scale, node.size() * scale).contains(f.start_position())
        }) {
            clicks.0.push(key.0);
        } else if swipe_zone_allows(f.start_position(), window.size(), &area, tc.top_extra) {
            rt.tracker.press(f.id(), f.start_position(), t);
        }
    }
    for f in touches.iter() {
        out.extend(rt.tracker.moved(f.id(), f.position()));
    }
    for f in touches.iter_just_released() {
        out.extend(rt.tracker.moved(f.id(), f.position()));
        out.extend(rt.tracker.release(f.id(), t));
    }
    for f in touches.iter_just_canceled() {
        rt.tracker.cancel(f.id());
    }
    if !out.is_empty() {
        crate::touch::touch_log(format_args!("runner swipes {out:?}"));
    }
    push(out);
}

/// Set up / tear down the swipe controls (the runner's enter / exit).
pub fn install(world: &mut World) {
    drain();
    world.insert_resource(RunnerTouch::default());
}

pub fn uninstall(world: &mut World) {
    if world.remove_resource::<RunnerTouch>().is_some_and(|r| r.on) {
        let mut tc = world.resource_mut::<TouchControls>();
        tc.hide_pad = false;
        tc.suppress = false;
    }
    ON.store(false, Ordering::Relaxed);
    drain();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swipe_fires_once_and_a_slow_drag_never_spends_a_jump() {
        let mut t = SwipeTracker::default();
        for (delta, gesture) in [
            ((-26., 9.), Gesture::Left),
            ((26., 0.), Gesture::Right),
            ((5., -26.), Gesture::Up),
            ((-9., 26.), Gesture::Down),
        ] {
            t.press(1, Vec2::ZERO, 0.);
            assert_eq!(t.moved(1, Vec2::from(delta) * 0.7), None);
            assert_eq!(t.moved(1, Vec2::from(delta)), Some(gesture));
            assert_eq!(t.moved(1, Vec2::new(150., 100.)), None);
            assert_eq!(t.release(1, 0.4), None);
        }
    }

    #[test]
    fn tap_hold_cancel_and_simultaneous_fingers() {
        let mut t = SwipeTracker::default();
        t.press(1, Vec2::ZERO, 0.);
        t.press(2, Vec2::ZERO, 0.);
        assert_eq!(t.moved(1, Vec2::new(7., 3.)), None);
        assert_eq!(t.moved(2, Vec2::Y * 40.), Some(Gesture::Down));
        assert_eq!(t.release(1, 0.15), Some(Gesture::Tap));
        assert_eq!(t.release(2, 0.2), None);
        t.press(3, Vec2::ZERO, 0.);
        assert_eq!(t.release(3, 1.), None);
        t.press(4, Vec2::ZERO, 0.);
        t.cancel(4);
        assert_eq!(t.release(4, 0.1), None);
        t.press(5, Vec2::ZERO, 0.);
        t.moved(5, Vec2::X * 20.);
        assert_eq!(t.release(5, 0.2), None);
    }

    #[test]
    fn stick_has_one_step_per_deflection_and_swipes_stop_at_edges() {
        let mut d = SwipeDriver::default();
        let mut c = ControllerSnapshot::default();
        c.stick_x = -64.;
        d.controller(&c);
        assert_eq!(d.lane, 0);
        c.stick_x = 64.;
        for _ in 0..12 {
            d.controller(&c);
        }
        assert_eq!(d.lane, 1);
        d.gesture(Gesture::Right);
        d.gesture(Gesture::Right);
        assert_eq!(d.lane, 2);
        for _ in 0..3 {
            d.gesture(Gesture::Left);
        }
        assert_eq!(d.lane, 0);
    }

    #[test]
    fn the_pause_button_and_the_home_indicator_strip_start_no_swipe() {
        let size = Vec2::new(844.0, 390.0);
        let area = SafeArea {
            left: 47.0,
            right: 47.0,
            bottom: 21.0,
            top: 0.0,
        };
        let pause = pause_rect(size, area.right, area.top);
        assert!(!swipe_zone_allows(pause.center(), size, &area, None));
        assert!(
            !swipe_zone_allows(pause.min - Vec2::splat(4.0), size, &area, None),
            "nor a near miss of it"
        );
        assert!(!swipe_zone_allows(Vec2::new(420.0, 380.0), size, &area, None), "home indicator strip");
        assert!(swipe_zone_allows(Vec2::new(420.0, 200.0), size, &area, None));
        assert!(
            swipe_zone_allows(Vec2::new(30.0, 300.0), size, &area, None),
            "a thumb resting over the notch side still swipes"
        );
        let extra = Rect::new(600.0, 30.0, 640.0, 70.0);
        assert!(!swipe_zone_allows(extra.center(), size, &area, Some(extra)));
    }
}
