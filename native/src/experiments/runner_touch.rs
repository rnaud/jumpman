//! Endless Run's one-finger controls on a touch screen: swipe left / right to change lane, tap (or swipe up) to jump and
//! keep the finger down after the tap for a higher jump, swipe down to long jump.
//!
//! While Endless Run is up and the last device used was a touch screen ([`crate::last_input`]), [`read_swipes`] hides the
//! shared stick and A / B / Z buttons (the pause button stays), reads every finger from Bevy's `Touches` and turns it into
//! [`Gesture`]s with a [`SwipeTracker`]. A swipe fires as soon as the finger has moved [`SWIPE_PX`], not on release, and every
//! finger is tracked on its own, so quick swipes one after another (or with a second finger) all count. Fingers that land on
//! the pause button (or the top-bar button beside it) or in the bottom safe-area strip (the iPhone's home-indicator gesture)
//! are ignored. The gestures go through a small queue to the runner's 30 Hz step, where a [`SwipeDriver`] turns them into
//! discrete lanes (the stick then steers to the lane's centre) and the A / Z presses a keyboard player would make.
//!
//! The keyboard and the gamepad are untouched: they keep the analog steering and the A / Z+A buttons, and the overlay comes
//! back as soon as either is used. `JUMPMAN_TOUCH_SCRIPT=...,3:swipe=left,4:swipe=down` (see `touch_script`) drives real
//! swipes headlessly.
use crate::last_input::LastInput;
use crate::safe_area::SafeArea;
use crate::shell::AppState;
use crate::touch::{pause_rect, TouchControls};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use jumpman_sim::state::{ControllerSnapshot, A_BUTTON, Z_TRIG};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Finger travel (logical px) that makes a swipe. It fires the moment the finger gets this far.
pub const SWIPE_PX: f32 = 34.0;
/// A finger held still this long is a held jump (the jump starts now and A stays down until the finger lifts).
pub const HOLD_SECS: f32 = 0.1;
/// The three lanes across the track (Z, in SM64 units): the coin lines, the open side of every pillar, the narrow
/// bridges (at -200 / 0 / 200, at least 300 wide) and the split bridges (at +-380, at least 320 wide) all hold one.
pub const LANES: [f64; 3] = [-300.0, 0.0, 300.0];
/// How hard the lanes may turn the runner (the keyboard's and the pad's analog steering stops at 0.55 of the stick).
pub const LANE_STEER: f64 = 0.85;
/// Ticks of A for a tap, a swipe up and at least for a held jump (SM64 cuts the rise once A is up: 3 is the
/// autopilot's short hop, 10 the full jump).
pub const TAP_TICKS: u32 = 5;
pub const FULL_TICKS: u32 = 10;
/// A long jump asked for in the air waits this many ticks for the ground (Z in the air would ground-pound).
pub const LONG_BUFFER: u32 = 8;

/// One finger gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Left,
    Right,
    /// Swipe up: a full jump.
    Up,
    /// Swipe down: a long jump.
    Down,
    /// A quick tap: a jump.
    Tap,
    /// The finger stayed down after touching: a jump that lasts until [`Gesture::HoldEnd`].
    HoldStart,
    HoldEnd,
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
    holding: bool,
}

/// Turns fingers into gestures. Times are seconds on any clock.
#[derive(Default, Debug)]
pub struct SwipeTracker {
    fingers: Vec<Finger>,
}

impl SwipeTracker {
    pub fn press(&mut self, id: u64, pos: Vec2, t: f32) {
        if !self.fingers.iter().any(|f| f.id == id) {
            self.fingers.push(Finger { id, origin: pos, t0: t, swiped: false, holding: false });
        }
    }

    /// The finger is now at `pos`: a swipe once it is [`SWIPE_PX`] from where it touched. One swipe per finger; a finger
    /// already holding a jump may still slide sideways to change lane.
    pub fn moved(&mut self, id: u64, pos: Vec2) -> Option<Gesture> {
        let f = self.fingers.iter_mut().find(|f| f.id == id)?;
        if f.swiped {
            return None;
        }
        let g = classify(pos - f.origin)?;
        if f.holding && !matches!(g, Gesture::Left | Gesture::Right) {
            return None;
        }
        f.swiped = true;
        Some(g)
    }

    /// Fingers held still for [`HOLD_SECS`] start a held jump.
    pub fn tick(&mut self, t: f32) -> Vec<Gesture> {
        let mut out = vec![];
        for f in &mut self.fingers {
            if !f.swiped && !f.holding && t - f.t0 >= HOLD_SECS {
                f.holding = true;
                out.push(Gesture::HoldStart);
            }
        }
        out
    }

    /// The finger lifted: a tap if it neither swiped nor held, the end of its held jump if it held.
    pub fn release(&mut self, id: u64) -> Option<Gesture> {
        let i = self.fingers.iter().position(|f| f.id == id)?;
        let f = self.fingers.remove(i);
        if f.holding {
            Some(Gesture::HoldEnd)
        } else if !f.swiped {
            Some(Gesture::Tap)
        } else {
            None
        }
    }

    /// The system took the finger away (a call, a gesture of the OS): no tap, but a held jump ends.
    pub fn cancel(&mut self, id: u64) -> Option<Gesture> {
        let i = self.fingers.iter().position(|f| f.id == id)?;
        self.fingers.remove(i).holding.then_some(Gesture::HoldEnd)
    }

    /// Forget every finger (a menu opened, the device changed); a held jump ends.
    pub fn clear(&mut self) -> Option<Gesture> {
        let held = self.fingers.iter().any(|f| f.holding);
        self.fingers.clear();
        held.then_some(Gesture::HoldEnd)
    }
}

/// The lane index (0..3) closest to `z`.
pub fn nearest_lane(z: f64) -> usize {
    (0..LANES.len()).min_by(|a, b| (LANES[*a] - z).abs().total_cmp(&(LANES[*b] - z).abs())).unwrap_or(1)
}

/// The steering the runner gets for lane `lane` with Mario at `z`, as a stick x in [-64, 64] (before the runner's own
/// 0.55 steering scale): full lock until he is close, then easing in so he settles on the lane without weaving.
pub fn lane_stick(lane: usize, z: f64) -> f64 {
    ((LANES[lane.min(LANES.len() - 1)] - z) / 110.0).clamp(-1.0, 1.0) * 64.0
}

/// Endless Run's side of the swipes: the lane Mario holds and the A / Z presses still to send.
#[derive(Default, Debug, Clone)]
pub struct SwipeDriver {
    /// `None` until the first step (then the lane nearest Mario).
    pub lane: Option<usize>,
    /// Ticks of A still to hold for the current jump.
    a_left: u32,
    /// A finger is holding the current jump.
    held: bool,
    /// A jump to press on the next step (with how long to hold it).
    jump: Option<u32>,
    /// Ticks a long jump still waits for the ground; and Z went down last step (A follows now).
    long_wait: u32,
    long_z: bool,
}

impl SwipeDriver {
    pub fn gesture(&mut self, g: Gesture) {
        let lane = self.lane.unwrap_or(1);
        match g {
            Gesture::Left => self.lane = Some(lane.saturating_sub(1)),
            Gesture::Right => self.lane = Some((lane + 1).min(LANES.len() - 1)),
            Gesture::Up => self.jump = Some(FULL_TICKS),
            Gesture::Tap => self.jump = Some(TAP_TICKS),
            Gesture::HoldStart => {
                self.jump = Some(TAP_TICKS);
                self.held = true;
            }
            Gesture::HoldEnd => self.held = false,
            Gesture::Down => self.long_wait = LONG_BUFFER,
        }
    }

    /// Fill this step's controller: steer for the lane, press and hold A for a jump, Z then Z + A for a long jump.
    /// `grounded` = Mario is not airborne.
    pub fn apply(&mut self, grounded: bool, z: f64, c: &mut ControllerSnapshot) {
        let lane = *self.lane.get_or_insert_with(|| nearest_lane(z));
        c.stick_x = lane_stick(lane, z);
        if self.long_z {
            // SM64's long jump: Z while running starts a crouch slide, A during it leaps.
            self.long_z = false;
            c.button_down |= Z_TRIG | A_BUTTON;
            c.button_pressed |= A_BUTTON;
            self.a_left = FULL_TICKS;
            self.held = false;
            self.jump = None;
            return;
        }
        if self.long_wait > 0 {
            if grounded {
                self.long_wait = 0;
                self.long_z = true;
                c.button_down |= Z_TRIG;
                c.button_pressed |= Z_TRIG;
                return;
            }
            self.long_wait -= 1;
        }
        if let Some(ticks) = self.jump.take() {
            c.button_down |= A_BUTTON;
            c.button_pressed |= A_BUTTON;
            self.a_left = ticks.saturating_sub(1);
            return;
        }
        if self.a_left > 0 || self.held {
            self.a_left = self.a_left.saturating_sub(1);
            c.button_down |= A_BUTTON;
        }
    }

    /// A new run, or the run is not being played: no lane yet, nothing pending.
    pub fn reset(&mut self) {
        *self = Self::default();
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
        app.add_systems(PreUpdate, read_swipes.after(crate::touch::drive_touch).after(crate::last_input::detect).run_if(resource_exists::<RunnerTouch>));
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
pub fn read_swipes(
    touches: Res<Touches>,
    time: Res<Time<Real>>,
    last: Option<Res<LastInput>>,
    state: Option<Res<AppState>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    area: Res<SafeArea>,
    mut tc: ResMut<TouchControls>,
    mut rt: ResMut<RunnerTouch>,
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
        push(rt.tracker.clear());
        return;
    }
    let t = time.elapsed_secs();
    let mut out = vec![];
    for f in touches.iter_just_pressed() {
        if swipe_zone_allows(f.start_position(), window.size(), &area, tc.top_extra) {
            rt.tracker.press(f.id(), f.start_position(), t);
        }
    }
    for f in touches.iter() {
        out.extend(rt.tracker.moved(f.id(), f.position()));
    }
    // A finger that touched and moved in the same frame has its swipe above; only still fingers become a hold.
    out.extend(rt.tracker.tick(t));
    for f in touches.iter_just_released() {
        out.extend(rt.tracker.moved(f.id(), f.position()));
        out.extend(rt.tracker.release(f.id()));
    }
    for f in touches.iter_just_canceled() {
        out.extend(rt.tracker.cancel(f.id()));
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
    fn swipes_are_classified_by_their_main_direction() {
        assert_eq!(classify(Vec2::new(20.0, 5.0)), None, "too short");
        assert_eq!(classify(Vec2::new(-40.0, 10.0)), Some(Gesture::Left));
        assert_eq!(classify(Vec2::new(40.0, -12.0)), Some(Gesture::Right));
        assert_eq!(classify(Vec2::new(8.0, -40.0)), Some(Gesture::Up), "screen y grows downward");
        assert_eq!(classify(Vec2::new(-10.0, 38.0)), Some(Gesture::Down));
        assert_eq!(classify(Vec2::new(26.0, 26.0)), Some(Gesture::Down), "a diagonal past the threshold still counts");
    }

    #[test]
    fn a_swipe_fires_while_the_finger_is_still_moving() {
        let mut t = SwipeTracker::default();
        t.press(1, Vec2::new(400.0, 200.0), 0.0);
        assert_eq!(t.moved(1, Vec2::new(380.0, 202.0)), None, "20 px is not a swipe yet");
        assert_eq!(t.moved(1, Vec2::new(362.0, 204.0)), Some(Gesture::Left), "38 px: fired before the finger lifts");
        assert_eq!(t.moved(1, Vec2::new(300.0, 204.0)), None, "one swipe per finger: a long drag is not three lanes");
        assert!(t.tick(0.5).is_empty(), "a finger that swiped never turns into a held jump");
        assert_eq!(t.release(1), None, "and its release is not a tap");
    }

    #[test]
    fn quick_consecutive_swipes_all_count() {
        let mut t = SwipeTracker::default();
        let mut got = vec![];
        for (i, dx) in [40.0, 40.0, -40.0].into_iter().enumerate() {
            let id = i as u64 + 1;
            let t0 = i as f32 * 0.06;
            t.press(id, Vec2::new(400.0, 200.0), t0);
            got.extend(t.moved(id, Vec2::new(400.0 + dx, 200.0)));
            got.extend(t.tick(t0 + 0.02));
            got.extend(t.release(id));
        }
        assert_eq!(got, vec![Gesture::Right, Gesture::Right, Gesture::Left]);
        // A second finger swipes while the first is still down.
        t.press(10, Vec2::new(300.0, 200.0), 1.0);
        t.press(11, Vec2::new(500.0, 200.0), 1.01);
        assert_eq!(t.moved(11, Vec2::new(500.0, 250.0)), Some(Gesture::Down));
        assert_eq!(t.moved(10, Vec2::new(300.0, 150.0)), Some(Gesture::Up));
    }

    #[test]
    fn a_tap_jumps_and_a_held_tap_holds_the_jump() {
        let mut t = SwipeTracker::default();
        t.press(1, Vec2::new(400.0, 200.0), 0.0);
        assert_eq!(t.moved(1, Vec2::new(405.0, 198.0)), None, "a little slop is still a tap");
        assert!(t.tick(0.05).is_empty());
        assert_eq!(t.release(1), Some(Gesture::Tap));
        t.press(2, Vec2::new(400.0, 200.0), 1.0);
        assert!(t.tick(1.05).is_empty());
        assert_eq!(t.tick(1.0 + HOLD_SECS), vec![Gesture::HoldStart]);
        assert!(t.tick(1.5).is_empty(), "the hold starts once");
        assert_eq!(t.moved(2, Vec2::new(400.0, 150.0)), None, "no swipe up out of a held jump");
        assert_eq!(t.moved(2, Vec2::new(450.0, 200.0)), Some(Gesture::Right), "but a lane change mid-jump");
        assert_eq!(t.release(2), Some(Gesture::HoldEnd));
        t.press(3, Vec2::ZERO, 2.0);
        t.tick(2.5);
        assert_eq!(t.cancel(3), Some(Gesture::HoldEnd), "a cancelled hold still lets go of A");
        t.press(4, Vec2::ZERO, 3.0);
        assert_eq!(t.cancel(4), None, "a cancelled touch is no tap");
        t.press(5, Vec2::ZERO, 4.0);
        t.tick(4.5);
        assert_eq!(t.clear(), Some(Gesture::HoldEnd));
    }

    #[test]
    fn the_pause_button_and_the_home_indicator_strip_start_no_swipe() {
        let size = Vec2::new(844.0, 390.0);
        let area = SafeArea { left: 47.0, right: 47.0, bottom: 21.0, top: 0.0 };
        let pause = pause_rect(size, area.right, area.top);
        assert!(!swipe_zone_allows(pause.center(), size, &area, None));
        assert!(!swipe_zone_allows(pause.min - Vec2::splat(4.0), size, &area, None), "nor a near miss of it");
        assert!(!swipe_zone_allows(Vec2::new(420.0, 380.0), size, &area, None), "home indicator strip");
        assert!(swipe_zone_allows(Vec2::new(420.0, 200.0), size, &area, None));
        assert!(swipe_zone_allows(Vec2::new(30.0, 300.0), size, &area, None), "a thumb resting over the notch side still swipes");
        let extra = Rect::new(600.0, 30.0, 640.0, 70.0);
        assert!(!swipe_zone_allows(extra.center(), size, &area, Some(extra)));
    }

    fn step(d: &mut SwipeDriver, grounded: bool, z: f64) -> ControllerSnapshot {
        let mut c = ControllerSnapshot::default();
        d.apply(grounded, z, &mut c);
        c
    }

    #[test]
    fn lane_swipes_move_one_lane_and_stop_at_the_edges() {
        let mut d = SwipeDriver::default();
        step(&mut d, true, 20.0);
        assert_eq!(d.lane, Some(1), "starts in the lane nearest Mario");
        d.gesture(Gesture::Right);
        assert_eq!(d.lane, Some(2));
        assert!(step(&mut d, true, 0.0).stick_x > 60.0, "steers right, hard");
        assert!(step(&mut d, true, 290.0).stick_x.abs() < 10.0, "eases off on the lane");
        d.gesture(Gesture::Right);
        assert_eq!(d.lane, Some(2), "no lane past the edge");
        d.gesture(Gesture::Left);
        d.gesture(Gesture::Left);
        d.gesture(Gesture::Left);
        assert_eq!(d.lane, Some(0));
        assert!(step(&mut d, true, 300.0).stick_x < -60.0);
        let mut fresh = SwipeDriver::default();
        step(&mut fresh, true, -260.0);
        assert_eq!(fresh.lane, Some(0));
    }

    #[test]
    fn taps_swipes_and_holds_press_and_hold_a() {
        let a_ticks = |d: &mut SwipeDriver| {
            let first = step(d, true, 0.0);
            assert_eq!(first.button_pressed & A_BUTTON, A_BUTTON, "A pressed at once");
            let mut n = 1;
            while step(d, false, 0.0).button_down & A_BUTTON != 0 {
                n += 1;
                assert!(n < 100);
            }
            n
        };
        let mut d = SwipeDriver::default();
        d.gesture(Gesture::Tap);
        assert_eq!(a_ticks(&mut d), TAP_TICKS);
        d.gesture(Gesture::Up);
        assert_eq!(a_ticks(&mut d), FULL_TICKS, "a swipe up is the full jump");
        // Held: A stays down until the finger lifts.
        d.gesture(Gesture::HoldStart);
        assert_ne!(step(&mut d, true, 0.0).button_pressed & A_BUTTON, 0);
        for _ in 0..20 {
            assert_ne!(step(&mut d, false, 0.0).button_down & A_BUTTON, 0);
        }
        d.gesture(Gesture::HoldEnd);
        assert_eq!(step(&mut d, false, 0.0).button_down & A_BUTTON, 0);
    }

    #[test]
    fn a_swipe_down_is_z_then_a_and_waits_for_the_ground() {
        let mut d = SwipeDriver::default();
        d.gesture(Gesture::Down);
        // In the air: no Z (that would be a ground pound), it waits.
        for _ in 0..3 {
            assert_eq!(step(&mut d, false, 0.0).button_down, 0);
        }
        let z = step(&mut d, true, 0.0);
        assert_eq!((z.button_pressed, z.button_down), (Z_TRIG, Z_TRIG));
        let a = step(&mut d, true, 0.0);
        assert_eq!(a.button_pressed, A_BUTTON);
        assert_eq!(a.button_down, A_BUTTON | Z_TRIG);
        // Too long in the air: dropped.
        d.gesture(Gesture::Down);
        for _ in 0..LONG_BUFFER + 2 {
            step(&mut d, false, 0.0);
        }
        assert_eq!(step(&mut d, true, 0.0).button_pressed & Z_TRIG, 0);
    }
}
