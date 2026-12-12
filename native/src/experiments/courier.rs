//! Kart Courier: a kart taxi run through a real open course. Pick any passenger under a gold marker,
//! then race them to the green beam before their patience runs out. Each delivery puts time back on the run clock and
//! pays a tip that grows with speed, style (big airs off the course's slopes and bridges, drift boosts) and the chain of
//! deliveries in a row. The shift ends when the clock does; the best take is kept.
//!
//! The kart is the data-free one the player can call anywhere (`kart_anywhere`): its physics over the course's own
//! collision, its procedural body, dust, engine note and wall-aware chase camera. This mode holds it
//! ([`KartAnywhere::hold`]) and steps it itself. Rules live in `courier_core.rs`, the HUD and cards in `courier_view.rs`.
//!
//! The default route is Breezeport (`game::courier_city`), a seaside hill town built in code for this mode: passengers
//! there ask for one of its eleven landmarks by name, cars drive its streets (bumping one costs speed) and people on
//! the sidewalks scatter. The two SM64 courses stay as bonus routes on the ROUTE button.
//!
//! Test hooks: `JUMPMAN_COURIER_AUTO=1` (the shift starts at once and the road-map driver takes the wheel; no record
//! is saved), `JUMPMAN_COURIER_CLOCK=<secs>` (the starting clock), `JUMPMAN_COURIER_SEED=<n>`,
//! `JUMPMAN_COURIER_COURSE=<course id>` (the route), `JUMPMAN_COURIER_OVERVIEW=1|2` (a camera over the whole town:
//! straight down, or a high three-quarter view).
mod breezeport;
mod sprint;
mod events;
use super::courier_core::Trick;
use super::courier_view::Drive;
use super::courier_city_view::{footpaths,CityView};
use super::courier_core::{AutoDriver, Event, RoadMap, Run, V3, HZ, START_CLOCK};
use crate::game::courier_city::{self as cc, Traffic};
use super::courier_view::{coins, Cmd, IntroView, JobView, ResultsView, Screen};
use super::dock::DockItem;
use super::{records, Experiment, ExperimentId, Host, StepOverride};
use crate::audio::SfxCue;
use crate::fx::particles::BurstOptions;
use crate::kart_anywhere::ride::{Tick, SEAT};
use crate::render::{to_bevy, SCALE};
use bevy::prelude::*;
use jumpman_sim::state::*;
use std::f64::consts::PI;

/// The courses a shift can run on (the title card's ROUTE button cycles them), with their names.
pub const COURSES: [(&str, &str); 3] = [(cc::COURSE_ID, cc::NAME), ("bob", "BOB-OMB BATTLEFIELD"), ("castle_grounds", "CASTLE GROUNDS")];
/// The route picked last (the town became route 0, so the key was renamed: everyone starts in town once).
const ROUTE_KEY: &str = "jumpman.courier.route2";
/// The town's distances against the SM64 courses' (trip bands and clock bonuses grow with it) and its starting clock.
pub const CITY_SCALE: f64 = 4.0;
pub const CITY_CLOCK: f64 = 90.0;

/// The route picked last (`JUMPMAN_COURIER_COURSE=<course id>` overrides it).
fn chosen_route() -> usize {
    if let Ok(id) = std::env::var("JUMPMAN_COURIER_COURSE") {
        if let Some(i) = COURSES.iter().position(|c| c.0 == id) {
            return i;
        }
    }
    super::store::get_f64(ROUTE_KEY).map_or(0, |v| (v.max(0.0) as usize).min(COURSES.len() - 1))
}
/// Road map grid spacing (world units).
const CELL: f64 = 200.0;

/// A passenger: name, model, card colour, standing scale.
pub struct Passenger {
    pub name: &'static str,
    pub model: &'static str,
    pub color: [f32; 3],
    pub scale: f32,
}

pub const PASSENGERS: [Passenger; 5] = [
    Passenger { name: "Toad", model: "actors/toad/toad_geo.glb", color: [1.0, 0.45, 0.4], scale: 1.0 },
    Passenger { name: "Bob-omb Buddy", model: "actors/bobomb/bobomb_buddy_geo.glb", color: [1.0, 0.6, 0.8], scale: 1.0 },
    Passenger { name: "Koopa", model: "actors/koopa/koopa_with_shell_geo.glb", color: [0.5, 0.95, 0.45], scale: 1.0 },
    Passenger { name: "Penguin", model: "actors/penguin/penguin_geo.glb", color: [0.6, 0.85, 1.0], scale: 1.0 },
    Passenger { name: "Mips", model: "actors/mips/mips_geo.glb", color: [1.0, 0.85, 0.4], scale: 1.1 },
];

const GOLD: [f32; 3] = [1.0, 0.85, 0.3];
const GREEN: [f32; 3] = [0.4, 1.0, 0.5];
const RED: [f32; 3] = [1.0, 0.42, 0.32];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// The title card is up; the kart can roll about.
    Intro,
    Run,
    /// Time is up: a moment of "TIME UP", then the results card.
    Over,
}

/// Which device names the controls.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Device {
    Keys,
    Pad,
    Touch,
}

/// The player's controller turned into the kart ride's own convention (stick up throttles, Z or stick down brakes,
/// A hops and drifts). Keyboard: W / up gas (or B), S / down or Z brake, Space hops. Gamepad: A gas, B brake, R1 / Z
/// hops. Touch: hold GAS (A) or push the stick up to drive, BRAKE (B) or the stick pulled back brakes, HOP (Z) hops.
pub fn kart_controls(c: &ControllerSnapshot, device: Device) -> ControllerSnapshot {
    let down = |b: u32| c.button_down & b != 0;
    let pressed = |b: u32| c.button_pressed & b != 0;
    let (gas, brake, hop, hop_now) = match device {
        Device::Keys => (c.stick_y > 16.0 || down(B_BUTTON), c.stick_y < -16.0 || down(Z_TRIG), down(A_BUTTON), pressed(A_BUTTON)),
        Device::Pad => (c.stick_y > 16.0 || down(A_BUTTON), c.stick_y < -16.0 || down(B_BUTTON), down(Z_TRIG), pressed(Z_TRIG)),
        Device::Touch => {
            let brake = c.stick_y < -40.0 || down(B_BUTTON);
            (!brake && (down(A_BUTTON) || c.stick_y > 40.0), brake, down(Z_TRIG), pressed(Z_TRIG))
        }
    };
    let stick_y = if brake { c.stick_y.min(-40.0) } else if gas { 64.0 } else { 0.0 };
    let mut out = ControllerSnapshot { stick_x: c.stick_x, stick_y, stick_mag: c.stick_x.hypot(stick_y).min(64.0), ..Default::default() };
    if brake {
        out.button_down |= Z_TRIG;
    }
    if hop {
        out.button_down |= A_BUTTON;
    }
    if hop_now {
        out.button_pressed |= A_BUTTON;
    }
    out
}

fn device(host: &Host) -> Device {
    if host.pad {
        Device::Pad
    } else if host.touch {
        Device::Touch
    } else {
        Device::Keys
    }
}

pub(super) fn controls_text(d: Device) -> Vec<String> {
    match d {
        Device::Keys => vec!["W / UP  GAS     S / DOWN  BRAKE     A / D  STEER".into(), "SPACE  HOP - HOLD IT THROUGH A TURN TO DRIFT, LET GO TO BOOST".into()],
        Device::Pad => vec!["A  GAS     B  BRAKE     STICK  STEER".into(), "R1  HOP - HOLD IT THROUGH A TURN TO DRIFT, LET GO TO BOOST".into()],
        Device::Touch => vec!["HOLD GAS TO DRIVE     BRAKE TO SLOW     STICK  STEER".into(), "HOP + TURN TO DRIFT, LET GO TO BOOST".into()],
    }
}

fn hint_text(d: Device) -> &'static str {
    match d {
        Device::Keys => "W GAS   S BRAKE   SPACE HOP / DRIFT",
        Device::Pad => "A GAS   B BRAKE   R1 HOP / DRIFT",
        Device::Touch => "HOLD GAS   BRAKE   HOP + TURN TO DRIFT",
    }
}

fn record_key(route: usize) -> String {
    format!("courier.{}", COURSES[route].0)
}

#[derive(Default)]
struct Ents {
    pick_rings: Vec<Entity>,
    markers: Vec<Entity>,
    drop_ring: Option<Entity>,
    drop_beam: Option<Entity>,
    arrow: Option<Entity>,
    arrow_mat: Option<Handle<StandardMaterial>>,
    /// Per passenger type, a waiting model and a model for riding and getting out.
    flags: Vec<Entity>,
    standing: Vec<Entity>,
    riding: Vec<Entity>,
}

pub struct KartCourierExperiment {
    /// Index into [`COURSES`].
    drive: Drive,
    start: (V3,f64),
    sprint: sprint::Sprint,
    focus: Option<u32>,
    street: events::Street,
    shift: breezeport::Shift,
    radio: breezeport::Radio,
    sun_offset: f64,
    route: usize,
    phase: Phase,
    map: RoadMap,
    run: Run,
    auto: Option<AutoDriver>,
    ents: Ents,
    /// Kart floor point, heading (radians) and speed after the last tick.
    kart: V3,
    yaw: f64,
    speed: f64,
    /// Ticks spent without a kart (the driver was knocked out of it).
    lost_kart: u32,
    /// Seconds since the phase began.
    phase_t: f64,
    /// A passenger who just got out, waving at the drop-off: (passenger, where, seconds left).
    leaving: Option<(usize, V3, f64)>,
    bearing: Option<(u32, f64)>,
    best: Option<u32>,
    seed: u64,
    t: f64,
    /// On the town route: its look, its cars, and the landmarks' road points (for the run's named destinations).
    city: Option<CityView>,
    traffic: Option<Traffic>,
    dests: Vec<u32>,
}

impl Default for KartCourierExperiment {
    fn default() -> Self {
        Self::new()
    }
}

impl KartCourierExperiment {
    pub fn new() -> Self {
        let seed = std::env::var("JUMPMAN_COURIER_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0x5eed_c0de);
        KartCourierExperiment {
            drive: Drive::Shift,
            sprint: default(),
            start: ([0.;3],0.),
            focus: None,
            street: default(),
            shift: default(),
            radio: default(),
            sun_offset: std::env::var("JUMPMAN_COURIER_SUN").ok().and_then(|v| v.parse().ok()).unwrap_or(0.),
            route: chosen_route(),
            phase: Phase::Intro,
            map: RoadMap::default(),
            run: Run::new(seed, PASSENGERS.len()),
            auto: None,
            ents: Ents::default(),
            kart: [0.0; 3],
            yaw: 0.0,
            speed: 0.0,
            lost_kart: 0,
            phase_t: 0.0,
            leaving: None,
            bearing: None,
            best: None,
            seed,
            t: 0.0,
            city: None,
            traffic: None,
            dests: vec![],
        }
    }

    fn in_town(&self) -> bool {
        COURSES[self.route].0 == cc::COURSE_ID
    }

    fn start_clock(&self) -> f64 {
        std::env::var("JUMPMAN_COURIER_CLOCK").ok().and_then(|v| v.parse().ok()).unwrap_or(if self.in_town() { CITY_CLOCK } else { START_CLOCK })
    }

    /// A fresh run on this route (the town's named destinations and scale).
    fn new_run(&self) -> Run {
        let mut run = Run::new(self.seed, PASSENGERS.len());
        run.clock = self.start_clock();
        if self.in_town() {
            run.dests = self.dests.clone();
            run.scale = CITY_SCALE;
        }
        run
    }

    /// The landmark a passenger asked for (an index into [`Run::dests`], which follows the town's landmark order).
    fn landmark(&self, dest: Option<usize>) -> Option<&'static cc::Landmark> {
        dest.filter(|_| self.in_town()).and_then(|k| cc::city().landmarks.get(k))
    }

    fn respawn(&mut self, host: &mut Host, p: V3, yaw: f64) {
        host.kart.release(host.sim);
        host.place_mario(p, Some(yaw));
        crate::kart_anywhere::ride::walk_up(host.sim,p,yaw);
        self.kart=host.sim.mario.pos;
        self.yaw=yaw*PI/32768.;
        self.speed=0.;
        self.lost_kart=0;
        host.kart.snap_camera();
    }

    fn cycle_fare(&mut self) {
        let offers=&self.run.waiting;
        if offers.is_empty() {return}
        let current=self.focus.or(self.bearing.map(|b|b.0));
        let i=offers.iter().position(|f|Some(f.pickup)==current).map_or(0,|i|(i+1)%offers.len());
        self.focus=Some(offers[i].pickup);
    }

    fn start_run(&mut self, host: &mut Host, drive: Drive) {
        if drive==Drive::Sprint && self.sprint.gates.len()!=3 {host.toast("No checkpoint route here",1.5); return}
        self.drive=drive;
        self.street=default();
        self.focus=None;
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.run = self.new_run();
        self.shift = default();
        self.phase = Phase::Run;
        self.phase_t = 0.0;
        self.leaving = None;
        self.bearing = None;
        match drive {
            Drive::Shift=>{
                if let Some(e)=self.run.new_passenger(&self.map,self.kart) {self.on_event(host,e);}
                host.courier.banner("GO!", "Tap the fare card to compare rides", GOLD);
            }
            Drive::Free=>host.courier.banner("FREE DRIVE","Explore at your own pace",GREEN),
            Drive::Sprint=>{
                self.respawn(host,self.start.0,self.start.1);
                if self.city.is_some(){self.traffic=Some(Traffic::new(cc::city()));}
                self.sprint.restart();
                self.run.field=self.map.distances(self.sprint.gates[0].0);
                host.courier.banner("GHOST RUN", "Follow the green checkpoints", GREEN);
            }
        }
        host.courier.screen = Screen::None;
        host.shell.cues.push(SfxCue::Effect { kind: "select_mission", pos: None });
    }

    /// The next route: remembered, and the mode starts over on that course.
    fn next_route(&mut self, host: &mut Host) {
        self.route = (self.route + 1) % COURSES.len();
        super::store::set(ROUTE_KEY, serde_json::json!(self.route));
        host.shell.cues.push(SfxCue::Effect { kind: "move_menu", pos: None });
        host.shell.reenter = true;
    }

    fn show_intro(&mut self, host: &mut Host) {
        self.phase = Phase::Intro;
        self.bearing=None;
        self.leaving=None;
        self.street=default();
        self.shift=default();
        self.phase_t = 0.0;
        self.run = self.new_run();
        host.courier.intro = IntroView { ghost: self.sprint.best.as_ref().map(|g|sprint::time(g.total)), best: self.best, controls: controls_text(device(host)), course: COURSES[self.route].1.into() };
        host.courier.screen = Screen::Intro;
    }

    fn finish(&mut self, host: &mut Host) {
        let s = &self.run.stats;
        let score = self.run.score;
        let (before, record) = if self.auto.is_some() { (self.best.map(|b| b as f64), false) } else { records::submit(&record_key(self.route), score as f64, false) };
        if record {
            self.best = Some(score);
        }
        let verdict = if record && score > 0 {
            match before {
                Some(b) => format!("NEW BEST!  (was {})", coins(b as u32)),
                None => "NEW BEST!".to_string(),
            }
        } else {
            before.map_or(String::new(), |b| format!("BEST  {}", coins(b as u32)))
        };
        let mut rows = vec![
            ("Deliveries".to_string(), s.deliveries.to_string()),
            ("Best chain".to_string(), if s.best_chain > 0 { format!("x{}", s.best_chain) } else { "-".into() }),
            ("Biggest tip".to_string(), if s.best_tip > 0 { coins(s.best_tip) } else { "-".into() }),
            ("Quickest delivery".to_string(), s.fastest.map_or("-".into(), |f| format!("{f:.1} s"))),
            ("Biggest air".to_string(), if s.best_air > 0.0 { format!("{:.1} s", s.best_air) } else { "-".into() }),
            ("Boosts / best style".to_string(), format!("{} / x{}",s.boosts,s.best_combo)),
        ];
        if self.city.is_some() && (self.shift.passes > 0 || self.shift.visited != 0) {
            rows.push(("Near misses / cuts".into(), format!("{} / {}", self.shift.passes, self.shift.visited.count_ones())));
        }
        if s.lost > 0 {
            rows.push(("Passengers lost".to_string(), s.lost.to_string()));
        }
        rows.push(("Shift length".to_string(), super::courier_view::clock_text(s.seconds as f32)));
        host.courier.results = ResultsView { sprint:None, score, verdict, record: record && score > 0, rows };
        host.courier.screen = Screen::Results;
    }

    fn on_event(&mut self, host: &mut Host, e: Event) {
        let at = self.kart;
        let exit = |t:&Option<Traffic>| match t {
            Some(traffic)=>footpaths::exit(at,self.yaw,traffic),
            None=>Some([at[0] + self.yaw.cos() * 185.0, at[1], at[2] - self.yaw.sin() * 185.0]),
        };
        match e {
            Event::Waiting { .. } => {}
            Event::PickedUp { passenger, limit, dest } => {
                self.focus=None;
                self.shift.limit = limit;
                self.shift.next_call = self.t + 4.;
                let p = &PASSENGERS[passenger];
                match self.landmark(dest) {
                    Some(l) => host.courier.banner(format!("TO {}!", l.name.to_uppercase()), format!("{}: \"Take me to {}!\"  {:.0} s", p.name, l.spoken(), limit), GREEN),
                    None => host.courier.banner("ALL ABOARD!", format!("{}: {:.0} seconds to the green beam", p.name, limit), GREEN),
                }
                host.shell.cues.push(SfxCue::Effect { kind: "coin", pos: Some(at) });
                host.particles.burst([at[0], at[1] + 80.0, at[2]], BurstOptions { color: 0xfff1a0, count: 16, speed: 260.0, life: 0.6, gravity: 300.0, size: 18.0, upward: 220.0, spread: 1.0 });
            }
            Event::Delivered { passenger, tip, chain, bonus, time_left } => {
                self.shift.fast = time_left >= self.shift.limit * 0.5;
                if self.shift.fast {
                    self.shift.say(host, passenger, self.t, ["A new record pace!", "Dynamite!", "Speed champ!", "That was cool!", "Faster than me!"][passenger]);
                }
                let sub = if chain > 1 { format!("+{bonus:.0} s   CHAIN x{chain}") } else { format!("+{bonus:.0} s on the clock") };
                let sub=if self.shift.fast && passenger==4 {format!("{sub}   FAST +15")}else{sub};
                host.courier.banner(&format!("+{}", coins(tip)), &sub, GOLD);
                host.shell.cues.push(SfxCue::RedCoin((chain.saturating_sub(1)).min(7)));
                host.shell.cues.push(SfxCue::Effect { kind: "coin", pos: Some(at) });
                for (color, up) in [(0xffcc33, 320.0), (0x58d26a, 260.0), (0xff7a62, 280.0), (0x7fd8ff, 300.0)] {
                    host.particles.burst([at[0], at[1] + 60.0, at[2]], BurstOptions { color, count: 10, speed: 300.0, life: 0.9, gravity: 420.0, size: 16.0, upward: up, spread: 1.0 });
                }
                self.leaving = exit(&self.traffic).map(|p|(passenger,p,1.6));
            }
            Event::Lost { passenger } => {
                self.shift.fast = false;
                self.shift.say(host,passenger,self.t,["I missed my train!", "My fuse ran out!", "We lost the race!", "My ice melted!", "I could have hopped!"][passenger]);
                host.courier.banner("TOO SLOW!", &format!("{} got out - chain lost", PASSENGERS[passenger].name), RED);
                host.shell.cues.push(SfxCue::Effect { kind: "bonk", pos: None });
                self.leaving = exit(&self.traffic).map(|p|(passenger,p,1.2));
            }
            Event::Air { ticks, coins: c } => {
                if c > 0 && ticks >= 20 {
                    host.courier.banner("BIG AIR!", &format!("+{c} style for the tip"), [0.6, 0.85, 1.0]);
                }
            }
            Event::Boost { coins } => {
                if coins>0 && self.t >= self.shift.voice_until {
                    if let Some(j)=self.run.job.as_ref().filter(|j|j.carrying) {
                        self.shift.drift_voice(host,j.passenger,self.t);
                    }
                }
            }
            Event::Tick { .. } => host.shell.cues.push(SfxCue::Sound { name: "GENERAL2_SWITCH_TICK_FAST", pos: None }),
            Event::TimeUp => {
                host.courier.banner("TIME UP!", "", RED);
                host.shell.cues.push(SfxCue::Effect { kind: "round_end", pos: None });
                self.phase = Phase::Over;
                self.phase_t = 0.0;
            }
        }
    }

    fn spawn_scene(&mut self, host: &mut Host) {
        let glow = |host: &mut Host, c: [f32; 3], a: f32| host.materials.add(StandardMaterial { base_color: Color::srgba(c[0], c[1], c[2], a), emissive: LinearRgba::rgb(c[0] * 2.0, c[1] * 2.0, c[2] * 2.0), unlit: true, alpha_mode: if a < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque }, cull_mode: None, ..default() });
        // Leave the space between the pavement and the marker clear, even looking through several fares.
        let ring = host.meshes.add(Torus::new(PICK_RING * 0.95 * SCALE, PICK_RING * SCALE));
        let marker = host.meshes.add(Cone::new(55.0 * SCALE, 90.0 * SCALE));
        let gold = glow(host, GOLD, 1.0);
        for _ in &PASSENGERS {
            self.ents.pick_rings.push(host.spawn((Mesh3d(ring.clone()), MeshMaterial3d(gold.clone()), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster)));
            self.ents.markers.push(host.spawn((Mesh3d(marker.clone()), MeshMaterial3d(gold.clone()), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster)));
        }
        let green = glow(host, GREEN, 1.0);
        self.ents.drop_ring = Some(host.spawn((Mesh3d(ring), MeshMaterial3d(green), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster)));
        let beam = host.meshes.add(Cylinder::new(BEAM_R * SCALE, BEAM_H as f32 * SCALE).mesh().resolution(28).segments(1));
        let beam_mat = glow(host, GREEN, 0.25);
        self.ents.drop_beam = Some(host.spawn((Mesh3d(beam), MeshMaterial3d(beam_mat), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster)));
        // The arrow ahead of the kart: a flat arrowhead on a short tail along +z, drawn on a plane tipped up toward the chase camera.
        let mat = host.materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.85, 0.3), unlit: true, ..default() });
        let rim = host.materials.add(StandardMaterial { base_color: Color::srgb(0.06, 0.06, 0.12), unlit: true, ..default() });
        let head = host.meshes.add(Extrusion::new(Triangle2d::new(Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)), 1.0));
        let tail = host.meshes.add(Cuboid::new(1.0, 1.0, 1.0));
        let arrow = host.spawn((Transform::default(), Visibility::Hidden));
        let flat = Quat::from_rotation_x(PI as f32 / 2.0);
        let mut parts = vec![];
        for (m, grow, lift) in [(&rim, 1.22, -15.0), (&mat, 1.0, 0.0)] {
            let h = host.spawn((Mesh3d(head.clone()), MeshMaterial3d(m.clone()), Transform::from_xyz(0.0, lift * SCALE, -10.0 * SCALE * grow).with_rotation(flat).with_scale(Vec3::new(70.0 * grow, 90.0 * grow, 14.0) * SCALE), bevy::light::NotShadowCaster));
            let t = host.spawn((Mesh3d(tail.clone()), MeshMaterial3d(m.clone()), Transform::from_xyz(0.0, lift * SCALE, -45.0 * SCALE).with_scale(Vec3::new(44.0 * grow, 12.0, 70.0 * grow) * SCALE), bevy::light::NotShadowCaster));
            parts.extend([h, t]);
        }
        host.commands.entity(arrow).add_children(&parts);
        self.ents.arrow = Some(arrow);
        self.ents.arrow_mat = Some(mat);
        // Passengers: one standing and one riding each, from the player's imported data (a simple figure without it).
        let body = host.meshes.add(Capsule3d::new(30.0 * SCALE, 60.0 * SCALE));
        for p in &PASSENGERS {
            let make = |host: &mut Host| -> Entity {
                if host.asset_root.exists(p.model) {
                    let inner = crate::render::object_view::spawn_model(host.commands, host.assets, host.asset_root, p.model, true).insert(super::XpEntity).id();
                    // Waiting and seated characters use their stationary pose.
                    let idle = match p.name {
                        "Toad" => 2,
                        "Koopa" => 7,
                        "Penguin" => 2,
                        "Mips" => 2,
                        _ => 0,
                    };
                    host.commands.entity(inner).entry::<crate::render::object_view::AnimRig>().and_modify(move |mut rig| {
                        rig.want = idle;
                        if idle == 0 {
                            rig.seek = Some(0.0);
                        }
                    });
                    let outer = host.spawn((Transform::default(), Visibility::Hidden));
                    host.commands.entity(outer).add_child(inner);
                    outer
                } else {
                    let m = host.lit(Color::srgb(p.color[0], p.color[1], p.color[2]));
                    let outer = host.spawn((Transform::default(), Visibility::Hidden));
                    let b = host.spawn((Mesh3d(body.clone()), MeshMaterial3d(m), Transform::from_xyz(0.0, 60.0 * SCALE, 0.0)));
                    host.commands.entity(outer).add_child(b);
                    outer
                }
            };
            let a = make(host);
            let b = make(host);
            // A pivot beside the shoulder lets even the non-humanoid fares wave a pennant.
            let flag = host.spawn((Transform::default(), Visibility::Inherited));
            let stick_mesh = host.meshes.add(Cuboid::new(5. * SCALE, 102. * SCALE, 5. * SCALE));
            let stick = host.spawn((Mesh3d(stick_mesh), MeshMaterial3d(gold.clone()), Transform::from_xyz(0., 51. * SCALE, 0.)));
            let cloth_mesh = host.meshes.add(Cuboid::new(54. * SCALE, 34. * SCALE, 6. * SCALE));
            let cloth_mat = host.unlit(Color::srgb(p.color[0], p.color[1], p.color[2]));
            let cloth = host.spawn((Mesh3d(cloth_mesh), MeshMaterial3d(cloth_mat), Transform::from_xyz(28. * SCALE, 84. * SCALE, 0.)));
            host.commands.entity(flag).add_children(&[stick, cloth]);
            host.commands.entity(a).add_child(flag);
            self.ents.flags.push(flag);
            self.ents.standing.push(a);
            self.ents.riding.push(b);
        }
    }

    /// Place and show the markers, the passengers and the arrow for this frame.
    fn draw(&mut self, host: &mut Host, dt: f64) {
        let t = self.t as f32;
        let show = |host: &mut Host, e: Option<Entity>, on: bool, tf: Transform| {
            if let Some(e) = e {
                host.commands.entity(e).insert((tf, if on { Visibility::Inherited } else { Visibility::Hidden }));
            }
        };
        let job = self.run.job.clone().filter(|_| self.phase == Phase::Run);
        let sprint=self.drive==Drive::Sprint && self.phase==Phase::Run;
        let gate=self.sprint.target().filter(|_|sprint);
        let drop = gate.or_else(||job.as_ref().filter(|j| j.carrying).map(|j|j.drop)).map(|n| self.map.pos(n));
        let ring_tf = |p: V3| Transform::from_translation(to_bevy([p[0], p[1] + 16.0, p[2]])).with_scale(Vec3::new(1.0, 0.6, 1.0));
        let beam_tf = |p: V3| Transform::from_translation(to_bevy([p[0], p[1] + BEAM_H / 2.0, p[2]])).with_scale(Vec3::new(1.0 + 0.15 * (t * 3.0).sin(), 1.0, 1.0 + 0.15 * (t * 3.0).sin()));
        show(host, self.ents.drop_ring, drop.is_some(), drop.map_or(Transform::default(), ring_tf));
        show(host, self.ents.drop_beam, drop.is_some(), drop.map_or(Transform::default(), beam_tf));

        // The kart as drawn this frame (interpolated), for the rider and the arrow.
        let (pos, yaw) = host.sim.mario_at(host.alpha);
        let floor = [pos[0], pos[1] - SEAT, pos[2]];
        let yaw = yaw * PI / 32768.0;
        self.sprint.draw(host,sprint,floor);
        let size = crate::kart_anywhere::kart_scale(host.character) as f64;
        let riding = job.as_ref().filter(|j| j.carrying).map(|j| j.passenger);
        if let Some((_, _, left)) = self.leaving.as_mut() {
            *left -= dt;
        }
        if self.leaving.is_some_and(|l| l.2 <= 0.0) {
            self.leaving = None;
        }
        for i in 0..PASSENGERS.len() {
            let p = &PASSENGERS[i];
            let pick = self.run.waiting.iter().find(|f| f.passenger == i && job.is_some()).map(|f| self.map.pos(f.pickup));
            show(host, self.ents.pick_rings.get(i).copied(), pick.is_some(), pick.map_or(Transform::default(), ring_tf));
            let marker = pick.map_or(Transform::default(), |q| {
                let y = q[1] + 295.0 + 14.0 * (self.t * 3.0 + i as f64).sin();
                Transform::from_translation(to_bevy([q[0], y, q[2]])).with_rotation(Quat::from_rotation_x(PI as f32))
            });
            show(host, self.ents.markers.get(i).copied(), pick.is_some(), marker);
            let stand = |q: V3, k: f32| {
                let face = (floor[0] - q[0]).atan2(floor[2] - q[2]);
                let ground = host.sim.course.world.find_floor(q[0], q[1] + 100.0, q[2]).height.max(q[1] - 100.0);
                Transform::from_translation(to_bevy([q[0], ground + 8.0, q[2]])).with_rotation(Quat::from_rotation_y(face as f32)).with_scale(Vec3::splat(p.scale * k))
            };
            let waiting_tf = pick.map_or(Transform::default(), |q| stand(q, 1.0));
            if pick.is_some() {
                let wave = (t * 7.5 + i as f32 * 1.8).sin();
                host.commands
                    .entity(self.ents.flags[i])
                    .insert(Transform::from_xyz(43. * SCALE, 59. * SCALE, 15. * SCALE).with_rotation(Quat::from_rotation_z(-0.48 + 0.39 * wave)));
            }
            let mut exiting = self.leaving.filter(|l| l.0 == i && riding != Some(i)).map(|(_, q, left)| stand(q, (left / 0.3).min(1.0) as f32));
            if self.shift.fast {
                if let (Some(tf), Some((_, _, left))) = (exiting.as_mut(), self.leaving) {
                    let f = ((1.6 - left) / 0.85).clamp(0., 1.) as f32;
                    tf.translation.y += 4. * f * (1. - f) * 130. * SCALE;
                    tf.rotate_y(f * std::f32::consts::TAU);
                }
            }
            show(host, self.ents.standing.get(i).copied(), pick.is_some(), waiting_tf);
            // Reuse the rider for the exit so another fare of the same type can already be waiting.
            if let Some(tf) = exiting {
                show(host, self.ents.riding.get(i).copied(), true, tf);
                continue;
            }
            let on = riding == Some(i);
            let mut back = -92.0 * size;
            if on && self.city.is_some() && !footpaths::clear([floor[0]+yaw.sin()*back,floor[1]+46.*size,floor[2]+yaw.cos()*back]){
                back=-42.*size;
            }
            let at = [floor[0] + yaw.sin() * back, floor[1] + 46.0 * size, floor[2] + yaw.cos() * back];
            let lift = (self.shift.air as f32 / 6.).min(1.);
            let tf = Transform::from_translation(to_bevy(at) + Vec3::Y * (lift * 22. * SCALE))
                .with_rotation(Quat::from_rotation_y(yaw as f32) * Quat::from_rotation_x(-0.32 * lift))
                .with_scale(Vec3::splat(p.scale * 0.72 * size as f32));
            show(host, self.ents.riding.get(i).copied(), on, tf);
        }

        // Aim at the actual destination. Only the automated driver follows individual road nodes.
        let target = gate.or_else(||job.as_ref().map(|j| {
            if j.carrying {
                return j.drop;
            }
            if let Some(n)=self.focus { return n; }
            // Suggest a nearby fare, keeping the current one until another is clearly closer.
            let distance = |id| {
                let p = self.map.pos(id);
                let d = (p[0] - floor[0]).hypot(p[2] - floor[2]) + (p[1] - floor[1]).abs();
                if self.bearing.is_some_and(|(old, _)| old == id) {
                    d * 0.75
                } else {
                    d
                }
            };
            self.run.waiting.iter().map(|f| f.pickup).min_by(|&a, &b| distance(a).total_cmp(&distance(b))).unwrap_or(j.pickup)
        }));
        if let Some(target) = target {
            let angle = destination_bearing(self.bearing, target, floor, self.map.pos(target), dt);
            self.bearing = Some((target, angle));
            // Place it just in front of the camera below the clock. This keeps the road
            // clear and the compass steady even when a wall pulls the camera in close.
            let view = (host.rig.look_at - host.rig.eye).normalize_or_zero();
            let heading = view.x.atan2(view.z);
            let up = (bevy::math::DVec3::Y - view * view.y).normalize_or_zero();
            let at = host.rig.eye + view * 90.0 + up * 23.0;
            let rotation = Quat::from_rotation_y(heading as f32) * Quat::from_rotation_x((-view.y.asin() - 1.1) as f32) * Quat::from_rotation_y((angle - heading) as f32);
            let tf = Transform::from_translation(to_bevy(at.into())).with_rotation(rotation).with_scale(Vec3::splat(0.061));
            show(host, self.ents.arrow, true, tf);
            if let Some(mut m) = self.ents.arrow_mat.as_ref().and_then(|h| host.materials.get_mut(h)) {
                let c = if drop.is_some() { [0.25, 0.95, 0.35] } else { [1.0, 0.7, 0.05] };
                m.base_color = Color::srgb(c[0], c[1], c[2]);
            }
        } else {
            show(host, self.ents.arrow, false, Transform::default());
        }
    }

    fn update_hud(&mut self, host: &mut Host) {
        let run = &self.run;
        let job = match &run.job {
            Some(j) if self.phase == Phase::Run => {
                let p = &PASSENGERS[j.passenger];
                if j.carrying {
                    let dest = self.landmark(j.dest).map_or(String::new(), |l| l.name.to_uppercase());
                    let wish=if j.delighted {"FAVE +15"}else{["DRIFT","PASS","CUT","AIR","FAST"][j.passenger]};
                    JobView::Riding { name: format!("{}   {}   {:.0}s",p.name,wish,j.left.ceil()), color: p.color, frac: (j.left / j.limit.max(1.0)) as f32, left: j.left as f32, dest }
                } else {
                    let i=run.waiting.iter().position(|f|Some(f.pickup)==self.bearing.map(|b|b.0)).unwrap_or(0);
                    let f=run.waiting[i];
                    let dest=self.landmark(f.dest).map(|l|l.name.to_uppercase()).unwrap_or_else(||{
                        let (p,q)=(self.map.pos(f.pickup),self.map.pos(f.drop));
                        let dir=(q[0]-p[0]).atan2(p[2]-q[2]);
                        let compass=["N","NE","E","SE","S","SW","W","NW"][((dir*4./PI).round() as i32).rem_euclid(8) as usize];
                        format!("{}  {:.0} M",compass,f.dist/100.)
                    });
                    JobView::Waiting { title:format!("{}  {}/{}",PASSENGERS[f.passenger].name.to_uppercase(),i+1,run.waiting.len()), detail:format!("{}   {:.0}s   {}+",dest,f.limit,f.base_pay(run.chain)) }
                }
            }
            _ => JobView::None,
        };
        let hint = if self.phase==Phase::Run && self.drive==Drive::Shift && !run.waiting.is_empty() && self.phase_t<7. {
            if device(host)==Device::Keys {"F  COMPARE FARES     TIME / BASE TIP"}else{"TAP FARE TO COMPARE     TIME / BASE TIP"}.to_string()
        } else if self.phase == Phase::Run && self.phase_t < 9.0 { hint_text(device(host)).to_string() } else { String::new() };
        let h = &mut host.courier.hud;
        h.drive=self.drive;
        h.active=self.phase==Phase::Run;
        h.trial=if self.drive==Drive::Sprint {sprint::time(self.sprint.ticks)} else {String::new()};
        h.street=self.street.message();
        let combo=&run.combo;
        h.style=if let Some(trick)=combo.last {
            let name=match trick {Trick::Drift=>"DRIFT",Trick::Air=>"AIR",Trick::Pass=>"PASS",Trick::Cut=>"CUT"};
            format!("{} x{}  +{}   {:.1}s",name,combo.count,combo.earned,combo.left as f64/HZ)
        } else {String::new()};
        h.sprint_goal=self.sprint.gates.get(self.sprint.splits.len()).map_or(String::new(),|g|format!("{}/3   {}",self.sprint.splits.len()+1,g.1.to_uppercase()));
        h.ghost=self.sprint.best.as_ref().map_or("SET A TIME".into(),|g|format!("PB  {}",sprint::time(g.total)));
        h.cuts=self.shift.visited.count_ones();
        h.speed=(self.speed.abs()*HZ*0.036).round() as u32;
        h.clock = run.clock as f32;
        h.score = run.score;
        h.chain = run.chain;
        h.deliveries = run.stats.deliveries;
        h.job = job;
        h.hint = if self.t < self.shift.voice_until { self.shift.quote.clone() } else { hint };
    }
}

/// Snap on a new fare, otherwise smooth the shortest arc in world space, independently of frame rate.
fn destination_bearing(previous: Option<(u32, f64)>, target: u32, kart: V3, goal: V3, dt: f64) -> f64 {
    let (dx, dz) = (goal[0] - kart[0], goal[2] - kart[2]);
    let want = dx.atan2(dz);
    let Some((_, last)) = previous.filter(|(id, _)| *id == target) else { return want };
    if dx.hypot(dz) < 40.0 {
        return last;
    }
    let delta = (want - last + PI).rem_euclid(std::f64::consts::TAU) - PI;
    last + delta * (1.0 - (-dt * 7.0).exp())
}

const PICK_RING: f32 = 230.0;
const BEAM_H: f64 = 3200.0;
const BEAM_R: f32 = 120.0;

impl Experiment for KartCourierExperiment {
    fn id(&self) -> ExperimentId {
        ExperimentId::Courier
    }
    fn course(&self) -> Option<&'static str> {
        Some(COURSES[self.route].0)
    }
    fn keeps_course(&self) -> bool {
        true
    }

    fn enter(&mut self, host: &mut Host) {
        host.shell.plain_camera = true;
        host.set_dock(vec![DockItem::new("New shift", KeyCode::KeyR, 0)]);
        host.status("");
        let world = host.course_world();
        let m = host.sim.mario.pos;
        let started = std::time::Instant::now();
        self.map = if self.in_town() { RoadMap::build_with(&world, m, CELL, 40_000, cc::KART_ROOM, &|p| cc::city().shut_in(p)) } else { RoadMap::build(&world, m, CELL, 40_000) };
        if std::env::var_os("JUMPMAN_XP_LOG").is_some() {
            eprintln!("courier: road map {} points ({} stops) in {:?}", self.map.len(), self.map.nodes.iter().filter(|n| n.stop).count(), started.elapsed());
        }
        self.kart = [m[0], m[1], m[2]];
        self.start=(m,host.sim.mario.face_angle[1]);
        self.best = records::best(&record_key(self.route)).map(|b| b as u32);
        if self.in_town() && host.world_name() == cc::COURSE_ID {
            let city = cc::city();
            // A stop also needs space for a waiting passenger beside the road furniture.
            for node in &mut self.map.nodes {
                if node.stop && !footpaths::clear(node.pos) {node.stop=false;}
            }
            self.dests = town_dests(&self.map);
            let traffic = Traffic::new(city);
            self.city = Some(CityView::spawn(host, city, &traffic));
            self.traffic = Some(traffic);
            // A long view over the town in the sea air.
            host.cam.far_scale = 2.5;
            host.cam.fog = Some((Color::srgb(0.78, 0.88, 0.98), 14000.0, 42000.0));
            if std::env::var_os("JUMPMAN_XP_LOG").is_some() {
                let names: Vec<String> = city.landmarks.iter().zip(&self.dests).map(|(l, d)| format!("{}@{:.0},{:.0}", l.name, self.map.pos(*d)[0], self.map.pos(*d)[2])).collect();
                eprintln!("courier: town landmarks {}", names.join(" "));
            }
        }
        self.sprint.load(self.route,&self.map,&self.dests);
        self.spawn_scene(host);
        host.courier.on = true;
        host.courier.banner = (String::new(), String::new(), 0);
        host.labels.jump = Some("GAS".into());
        host.labels.punch = Some("BRAKE".into());
        host.labels.crouch = Some("HOP\nDRIFT".into());
        if std::env::var_os("JUMPMAN_COURIER_AUTO").is_some() {
            self.auto = Some(AutoDriver::default());
            let drive=match std::env::var("JUMPMAN_COURIER_DRIVE").as_deref(){Ok("sprint")=>Drive::Sprint,Ok("free")=>Drive::Free,_=>Drive::Shift};
            self.start_run(host,drive);
        } else {
            self.show_intro(host);
        }
    }

    fn exit(&mut self, host: &mut Host) {
        host.kart.release(host.sim);
        if self.city.take().is_some() {
            host.cam.far_scale = 1.0;
            host.cam.fog = None;
            host.cam.pose = None;
        }
        self.traffic = None;
        if self.radio.playing.take().is_some() {
            host.shell.cues.push(SfxCue::ResumeCourseMusic);
        }
        host.courier.radar = None;
        host.courier.daylight = None;
        host.courier.on = false;
        host.courier.screen = Screen::None;
        host.shell.plain_camera = false;
    }

    fn keydown(&mut self, host: &mut Host, key: KeyCode) -> bool {
        match key {
            KeyCode::KeyF if self.phase==Phase::Run => {self.cycle_fare();true}
            KeyCode::KeyM if self.phase==Phase::Run => {self.show_intro(host);true}
            KeyCode::KeyF if self.phase==Phase::Intro => {self.start_run(host,Drive::Free);true}
            KeyCode::KeyG if self.phase==Phase::Intro => {self.start_run(host,Drive::Sprint);true}
            KeyCode::KeyR => {
                self.start_run(host,if self.phase==Phase::Intro{Drive::Shift}else{self.drive});
                true
            }
            KeyCode::KeyC if self.phase != Phase::Run => {
                self.next_route(host);
                true
            }
            KeyCode::Enter | KeyCode::Space if self.phase == Phase::Intro || (self.phase == Phase::Over && host.courier.screen == Screen::Results) => {
                self.start_run(host,if self.phase==Phase::Intro{Drive::Shift}else{self.drive});
                true
            }
            _ => false,
        }
    }

    fn before_step(&mut self, host: &mut Host, controller: &ControllerSnapshot) -> StepOverride {
        let idle = StepOverride { controller: Some(ControllerSnapshot::default()), camera_yaw: None };
        if host.kart.ride().is_none() {
            // Into the kart (at the start, or after something knocked the driver out of it).
            if host.kart.hold(host.sim).is_err() {
                self.lost_kart += 1;
                if self.lost_kart > 45 {
                    let at = self.map.nearest(self.kart).map(|i| self.map.pos(i)).unwrap_or(host.sim.mario.pos);
                    host.place_mario([at[0], at[1] + 10.0, at[2]], Some(self.yaw * 32768.0 / PI));
                    self.lost_kart = 0;
                }
                return idle;
            }
            self.lost_kart = 0;
        }
        let dev = device(host);
        let mut c = match self.phase {
            Phase::Run => kart_controls(controller, dev),
            // On the title card the kart can be rolled about; at the end it coasts to a stop.
            Phase::Intro => kart_controls(controller, if dev == Device::Touch { Device::Keys } else { dev }),
            Phase::Over => ControllerSnapshot::default(),
        };
        if let (Some(bot), Phase::Run) = (self.auto.as_mut(), self.phase) {
            let (x, y, hop) = bot.steer(&self.map, &self.run.field, self.kart, self.yaw, self.speed);
            c = ControllerSnapshot { stick_x: x, stick_y: y, stick_mag: x.hypot(y).min(64.0), button_down: if hop { A_BUTTON } else { 0 }, ..Default::default() };
        }
        let Some(ride) = host.kart.ride_mut() else { return idle };
        match ride.pre_tick(host.sim, &c) {
            Tick::Driving => {}
            Tick::Rescued => {
                host.kart.snap_camera();
                host.toast("Back on the road", 1.2);
            }
            Tick::Ended(_) => {
                host.kart.forget();
                return idle;
            }
        }
        let Some(ride) = host.kart.ride() else { return idle };
        self.kart = ride.pos();
        self.yaw = ride.yaw() * PI / 32768.0;
        self.speed = ride.speed();
        let (grounded, turbo) = (ride.grounded(), ride.kart.mini_turbo);
        if ride.kart.bumped { self.run.combo=default(); }
        let drift = ride.kart.drifting && grounded && self.speed>18. && ride.kart.slip_raw().abs()>900;
        if drift && self.phase==Phase::Run && self.drive==Drive::Shift {
            self.shift.drift_ticks+=1;
            if self.shift.drift_ticks==12 {
                self.run.style(Trick::Drift,5);
                if let Some(j)=self.run.job.as_ref().filter(|j|j.carrying && self.t>=self.shift.voice_until) {
                    self.shift.drift_voice(host,j.passenger,self.t);
                }
            }
        }else{self.shift.drift_ticks=0;}
        // Town traffic: the cars drive on; running into one costs most of the kart's speed (no crash, no game over).
        if let Some(t) = self.traffic.as_mut() {
            let walkers = self.city.as_ref().filter(|_|self.drive!=Drive::Sprint).map_or(&[][..], |v| v.walkers.as_slice());
            let events = t.drive(cc::city(), self.kart, self.speed, walkers, 1. / HZ);
            host.courier.honk |= events.honk && self.phase == Phase::Run;
            if let Some(push) = t.bump(self.kart) {
                if let Some(ride) = host.kart.ride_mut() {
                    bump_kart(&mut ride.kart, push);
                }
                self.speed *= 0.3;
                host.shell.cues.push(SfxCue::Effect { kind: "bonk", pos: Some(self.kart) });
                host.particles.burst([self.kart[0], self.kart[1] + 80.0, self.kart[2]], BurstOptions { color: 0xffffff, count: 10, speed: 220.0, life: 0.5, gravity: 200.0, size: 22.0, upward: 120.0, spread: 1.0 });
                if self.phase == Phase::Run {
                    self.run.combo=default();
                    host.courier.banner("BUMP!", "Watch the traffic", RED);
                }
            } else if self.phase == Phase::Run && self.drive==Drive::Shift && events.close_pass && self.t >= self.shift.next_pass {
                self.run.score += 5;
                self.run.style(Trick::Pass,5);
                if let Some(j)=self.run.job.as_ref().filter(|j|j.carrying && self.t>=self.shift.voice_until) {
                    self.shift.say(host,j.passenger,self.t,["Watch my hat!", "That was a blast!", "Room to spare!", "Too close!", "Can't catch us!"][j.passenger]);
                }
                self.shift.passes += 1;
                self.shift.next_pass = self.t + 1.5;
                host.courier.banner("NEAR MISS!", "+5   CLEAN PASS", GOLD);
                host.shell.cues.push(SfxCue::Effect { kind: "coin", pos: None });
            }
        }
        if self.phase == Phase::Run {
            if self.drive==Drive::Sprint {
                self.sprint_tick(host);
                return idle;
            }
            if self.city.is_some() {self.street_tick(host, c.button_pressed&A_BUTTON!=0);}
            self.react(host, grounded);
            if self.drive==Drive::Free { return idle; }
            for e in self.run.tick(&self.map, self.kart, grounded, turbo) {
                self.on_event(host, e);
            }
        }
        idle
    }

    fn frame(&mut self, host: &mut Host, dt: f64) {
        self.t += dt;
        self.phase_t += dt;
        for cmd in std::mem::take(&mut host.courier.cmds) {
            match cmd {
                Cmd::Start(drive) => self.start_run(host,drive),
                Cmd::Again=>self.start_run(host,self.drive),
                Cmd::Modes=>self.show_intro(host),
                Cmd::Compare=>self.cycle_fare(),
                Cmd::Route => self.next_route(host),
                Cmd::Leave => {}
            }
        }
        if self.phase == Phase::Over && self.phase_t > 2.0 && host.courier.screen != Screen::Results {
            self.finish(host);
        }
        self.draw(host, dt);
        self.update_hud(host);
        if self.city.is_some() {
            self.city_frame(host);
        }
        if let (Some(view), Some(traffic)) = (self.city.as_mut(), self.traffic.as_ref()) {
            let (pos, _) = host.sim.mario_at(host.alpha);
            let mut fares: Vec<_> = self.run.waiting.iter().map(|f| self.map.pos(f.pickup)).collect();
            if let Some((_, at, _)) = self.leaving {
                fares.push(at);
            }
            view.street_events(host,traffic,self.street.active());
            view.update(host, cc::city(), traffic, [pos[0], pos[1] - SEAT, pos[2]], &fares, dt);
            // Test hook: a camera over the whole town (1: straight down, 2: a high three-quarter view from the sea).
            let s = 1.0;
            let pose = |eye: [f64; 3], look: [f64; 3], up: bevy::math::DVec3, fov: f64| super::CamPose { eye: bevy::math::DVec3::from(eye) * s, look: bevy::math::DVec3::from(look) * s, up, fov, near: 50.0 * s, far: 150000.0 * s };
            match std::env::var("JUMPMAN_COURIER_OVERVIEW").ok().as_deref() {
                Some("1") => {
                    host.cam.pose = Some(pose([0.0, 33000.0, 500.0], [0.0, 0.0, 500.0], bevy::math::DVec3::NEG_Z, 60.0));
                    host.cam.fog = Some((Color::srgb(0.78, 0.88, 0.98), 90000.0, 140000.0));
                }
                Some("2") => {
                    host.cam.pose = Some(pose([-1500.0, 19000.0, 36000.0], [0.0, 600.0, -1500.0], bevy::math::DVec3::Y, 45.0));
                    host.cam.fog = Some((Color::srgb(0.78, 0.88, 0.98), 50000.0, 110000.0));
                }
                _ => {
                    // Test hook: a fixed camera at "eye x,y,z,look x,y,z" (for screenshots of one street).
                    let v: Vec<f64> = std::env::var("JUMPMAN_COURIER_EYE").ok().map(|e| e.split(',').filter_map(|t| t.trim().parse().ok()).collect()).unwrap_or_default();
                    if v.len() == 6 {
                        host.cam.pose = Some(pose([v[0], v[1], v[2]], [v[3], v[4], v[5]], bevy::math::DVec3::Y, 60.0));
                    }
                }
            }
        }
    }

    fn debug(&self) -> String {
        let j = self.run.job.as_ref();
        format!(
            "phase={:?} clock={:.1} score={} deliveries={} chain={} lost={} kart=({:.0},{:.0},{:.0}) speed={:.0} carrying={} target_dist={:.0} map={}",
            self.phase,
            self.run.clock,
            self.run.score,
            self.run.stats.deliveries,
            self.run.chain,
            self.run.stats.lost,
            self.kart[0],
            self.kart[1],
            self.kart[2],
            self.speed,
            j.is_some_and(|j| j.carrying),
            self.map.nearest(self.kart).and_then(|n| self.run.field.get(n as usize)).copied().unwrap_or(-1.0),
            self.map.len()
        )
    }
}

/// Ticks a second, for tests.
pub const TICKS: f64 = HZ;

/// The road points of the town's landmarks (their drop-offs), in landmark order.
pub fn town_dests(map: &RoadMap) -> Vec<u32> {
    let city = cc::city();
    city.landmarks.iter().filter_map(|l| map.nearest([l.stop[0], city.floor(l.stop[0], l.stop[1]), l.stop[1]])).collect()
}

/// A car hit: most of the kart's speed is gone and it is nudged away from the car.
pub fn bump_kart(k: &mut crate::experiments::kart_physics::Kart, push: [f64; 2]) {
    k.speed *= 0.3;
    k.current_speed *= 0.3;
    k.velocity = [k.velocity[0] * 0.3 + push[0] * 1.2, k.velocity[1], k.velocity[2] * 0.3 + push[1] * 1.2];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::runner::GameSim;
    use crate::game::world::CourseRequest;
    use crate::kart_anywhere::ride::Ride;

    fn pad(x: f64, y: f64, down: u32, pressed: u32) -> ControllerSnapshot {
        ControllerSnapshot { stick_x: x, stick_y: y, stick_mag: x.hypot(y).min(64.0), button_down: down, button_pressed: pressed, ..Default::default() }
    }

    #[test]
    fn compass_snaps_to_new_destinations_and_smooths_across_pi_at_any_frame_rate() {
        let goal = [-10.0, 0.0, -1000.0];
        let want = destination_bearing(Some((1, 0.0)), 2, [0.0; 3], goal, 0.0);
        assert!((want + PI - 0.01).abs() < 1e-5);
        for fps in [30, 60, 120] {
            let mut angle = PI - 0.01;
            for _ in 0..fps {
                angle = destination_bearing(Some((2, angle)), 2, [0.0; 3], goal, 1.0 / fps as f64);
                assert!((angle - PI).abs() < 0.011);
            }
            assert!((angle - PI - 0.01).abs() < 0.00003);
        }
    }

    #[test]
    fn each_device_drives_the_kart_its_own_way() {
        // Keyboard: W throttles, Space hops, Z brakes.
        let k = kart_controls(&pad(20.0, 64.0, A_BUTTON, A_BUTTON), Device::Keys);
        assert_eq!((k.stick_x, k.stick_y), (20.0, 64.0));
        assert!(k.button_down & A_BUTTON != 0 && k.button_pressed & A_BUTTON != 0);
        let k = kart_controls(&pad(0.0, 0.0, Z_TRIG, 0), Device::Keys);
        assert!(k.stick_y < 0.0 && k.button_down & Z_TRIG != 0);
        // Gamepad: A is the gas (not a hop), B the brake, Z (R1) the hop.
        let p = kart_controls(&pad(0.0, 0.0, A_BUTTON, A_BUTTON), Device::Pad);
        assert_eq!(p.stick_y, 64.0);
        assert_eq!(p.button_down & A_BUTTON, 0);
        let p = kart_controls(&pad(0.0, 0.0, Z_TRIG | A_BUTTON, Z_TRIG), Device::Pad);
        assert!(p.button_down & A_BUTTON != 0 && p.button_pressed & A_BUTTON != 0 && p.stick_y == 64.0);
        let p = kart_controls(&pad(0.0, 30.0, B_BUTTON, 0), Device::Pad);
        assert!(p.stick_y < 0.0 && p.button_down & Z_TRIG != 0, "B brakes even with the stick up");
        // Touch: GAS (A) drives, the stick steers; BRAKE (B) or the stick pulled back slows it; HOP is Z.
        let t = kart_controls(&pad(-40.0, 0.0, A_BUTTON, A_BUTTON), Device::Touch);
        assert_eq!((t.stick_x, t.stick_y), (-40.0, 64.0));
        assert_eq!(t.button_down & A_BUTTON, 0, "GAS is not a hop");
        assert_eq!(kart_controls(&pad(-40.0, 0.0, 0, 0), Device::Touch).stick_y, 0.0, "no gas, no throttle");
        let t = kart_controls(&pad(0.0, 0.0, Z_TRIG | A_BUTTON, Z_TRIG), Device::Touch);
        assert!(t.button_pressed & A_BUTTON != 0 && t.stick_y == 64.0, "HOP while holding GAS");
        let t = kart_controls(&pad(0.0, 20.0, B_BUTTON, 0), Device::Touch);
        assert!(t.stick_y < 0.0);
        let t = kart_controls(&pad(0.0, -60.0, 0, 0), Device::Touch);
        assert!(t.stick_y < 0.0);
        // No input, no throttle (keyboard / pad).
        assert_eq!(kart_controls(&pad(0.0, 0.0, 0, 0), Device::Keys).stick_y, 0.0);
    }

    /// The town as the game loads it, with no imported data at all (it is built in code).
    fn town_sim() -> GameSim {
        let mut sim = GameSim::new(cc::load(CourseRequest::new(cc::COURSE_ID)), &[]);
        for _ in 0..20 {
            sim.tick(&ControllerSnapshot::default());
        }
        sim
    }

    #[test]
    fn every_shortcut_is_drivable_with_kart_physics() {
        let mut failures = vec![];
        for r in &cc::SHORTCUTS {
            let mut sim = town_sim();
            let [x, z] = r.start;
            let [u, v] = r.end;
            sim.mario.pos = [x, cc::city().terrain.at(x, z) + 4., z];
            sim.mario.face_angle[1] = (u - x).atan2(v - z) * 32768. / PI;
            let mut ride = Ride::summon(&mut sim).unwrap();
            let mut shift = breezeport::Shift::default();
            let mut roof = false;
            let mut jumped = false;
            for tick in 0..240 {
                let p = ride.pos();
                if r.name == "Freight Flight" {
                    roof |= p[1] >= 295. && p[2] > 8050.;
                    jumped |= p[1] > 310. && p[2] > 7680. && p[2] < 7930.;
                }
                if shift.shortcut(p, tick as f64 / HZ).is_some() {
                    break;
                }
                if ride.pre_tick(&mut sim, &pad(0., 64., 0, 0)) != Tick::Driving {
                    break;
                }
                sim.tick(&ControllerSnapshot::default());
            }
            if shift.visited == 0 || (r.name == "Freight Flight" && !(roof && jumped)) {
                failures.push((r.name, ride.pos(), roof, jumped));
            }
        }
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn the_town_road_map_is_connected_and_reaches_every_landmark() {
        let sim = town_sim();
        let t0 = std::time::Instant::now();
        let map = RoadMap::build_with(&sim.course.world, sim.mario.pos, CELL, 40_000, cc::KART_ROOM, &|p| cc::city().shut_in(p));
        let stops = map.nodes.iter().filter(|n| n.stop).count();
        eprintln!("town road map: {} points, {stops} stops, {:?}", map.len(), t0.elapsed());
        assert!(map.len() > 6000 && map.len() < 40_000, "{} points", map.len());
        assert!(stops > 2000);
        let start = map.nearest(sim.mario.pos).unwrap();
        let from = map.distances(start);
        // One piece: the flood reached every point, and every point leads back to the spawn.
        assert!(from.iter().all(|d| d.is_finite()), "the road map is in pieces");
        // Every landmark's drop-off is on the map, close to where it should be, and reachable.
        let city = cc::city();
        let dests = town_dests(&map);
        assert_eq!(dests.len(), city.landmarks.len());
        for (l, d) in city.landmarks.iter().zip(&dests) {
            let p = map.pos(*d);
            let off = (p[0] - l.stop[0]).hypot(p[2] - l.stop[1]);
            assert!(off < 250.0, "{} drop-off {off} from its road point", l.name);
            assert!(from[*d as usize].is_finite() && from[*d as usize] > 500.0, "{}", l.name);
            eprintln!("  {:<18} {:>7.0} from the spawn", l.name, from[*d as usize]);
        }
        // The streets are covered: a road point within a cell of every sample down the middle of every street (on its
        // own storey: the bridges and the tunnel included), away from the ramps.
        let mut missing = vec![];
        let mut samples = 0;
        for r in &city.roads {
            let mut s = 0.0;
            while s <= r.length() {
                let (p, _) = r.at(s);
                s += 400.0;
                if city.ramps.iter().any(|m| (m.at[0] - p[0]).hypot(m.at[1] - p[1]) < m.length + 500.0) {
                    continue;
                }
                samples += 1;
                let y = city.road_y(p[0], p[1]);
                let near = map.nodes.iter().enumerate().any(|(k, _)| {
                    let q = map.pos(k as u32);
                    (q[0] - p[0]).abs() <= CELL * 1.5 && (q[2] - p[1]).abs() <= CELL * 1.5 && (q[1] - y).abs() < 150.0
                });
                if !near {
                    missing.push((r.name, p[0].round(), p[1].round()));
                }
            }
        }
        eprintln!("  {samples} street samples, {} without road points", missing.len());
        assert!(missing.is_empty(), "streets without road points: {missing:?}");
    }

    /// The `JUMPMAN_COURIER_AUTO` loop in town, with the traffic, and no imported data: the road-map driver picks up
    /// passengers and takes them to the landmarks they ask for.
    #[test]
    fn the_auto_driver_delivers_fares_in_town() {
        let mut sim = town_sim();
        let map = RoadMap::build_with(&sim.course.world, sim.mario.pos, CELL, 40_000, cc::KART_ROOM, &|p| cc::city().shut_in(p));
        let city = cc::city();
        let mut traffic = Traffic::new(city);
        let mut ride = Ride::summon(&mut sim).expect("the kart");
        let mut run = Run::new(11, PASSENGERS.len());
        run.dests = town_dests(&map);
        run.scale = CITY_SCALE;
        run.clock = 500.0;
        let mut bot = AutoDriver::default();
        let (mut delivered, mut lost, mut bumps) = (0, 0, 0);
        let mut picked_at = 0.0;
        let mut fares = vec![];
        for tick in 0..(420.0 * TICKS) as u32 {
            let now = tick as f64 / TICKS;
            let field = run.field.clone();
            let (x, y, _) = bot.steer(&map, &field, ride.pos(), ride.yaw() * PI / 32768.0, ride.speed());
            if matches!(ride.pre_tick(&mut sim, &pad(x, y, 0, 0)), Tick::Ended(_)) {
                for _ in 0..30 {
                    sim.tick(&ControllerSnapshot::default());
                }
                ride = Ride::summon(&mut sim).expect("back in the kart");
                continue;
            }
            sim.tick(&ControllerSnapshot::default());
            if std::env::var_os("JUMPMAN_COURIER_TRACE").is_some() && tick % 30 == 0 {
                let p = ride.pos();
                eprintln!("  t={now:.0} kart ({:.0},{:.0},{:.0}) speed {:.0} to go {:.0}", p[0], p[1], p[2], ride.speed(), map.nearest(p).and_then(|n| run.field.get(n as usize)).copied().unwrap_or(-1.0));
            }
            traffic.step(city, ride.pos(), 1.0 / TICKS);
            if let Some(push) = traffic.bump(ride.pos()) {
                bump_kart(&mut ride.kart, push);
                bumps += 1;
            }
            for e in run.tick(&map, ride.pos(), ride.grounded(), ride.kart.mini_turbo) {
                match e {
                    Event::PickedUp { limit, dest, .. } => {
                        picked_at = now;
                        let name = dest.map_or("?", |k| city.landmarks[k].name);
                        eprintln!("t={now:.1}s picked up for {name} (limit {limit}s, trip {:.0})", run.job.as_ref().unwrap().dist);
                        assert!(dest.is_some(), "town passengers name a landmark");
                    }
                    Event::Delivered { tip, chain, .. } => {
                        delivered += 1;
                        fares.push(now - picked_at);
                        eprintln!("t={now:.1}s delivered after {:.1}s: tip {tip}, chain {chain}", now - picked_at);
                    }
                    Event::Lost { .. } => {
                        lost += 1;
                        eprintln!("t={now:.1}s lost a passenger at {:?}", ride.pos());
                    }
                    _ => {}
                }
            }
            if delivered >= 6 {
                break;
            }
        }
        eprintln!("delivered {delivered}, lost {lost}, bumps {bumps}, fares {fares:.1?}, score {}", run.score);
        if std::env::var_os("JUMPMAN_COURIER_TRACE").is_some() {
            let p = ride.pos();
            for b in city.buildings.iter().filter(|b| (b.obb.c[0] - p[0]).hypot(b.obb.c[1] - p[2]) < 1500.0) {
                eprintln!("  near: building {:?} base {:.0} top {:.0}", b.obb, b.base, b.top);
            }
            for s in city.solids.iter().filter(|s| s.ring.iter().any(|q| (q[0] - p[0]).hypot(q[1] - p[2]) < 800.0)) {
                eprintln!("  near: solid {:?} {:.0}..{:.0}", s.ring, s.y0, s.y1);
            }
            eprintln!("  floors {:?}, road {:?}", city.floors(p[0], p[2]), city.road_at(p[0], p[2]).map(|r| r.name));
        }
        assert!(delivered >= 4, "only {delivered} deliveries (lost {lost})");
        assert!(lost <= 1);
    }

    /// The auto driver gets from the spawn out along the causeway to the Lighthouse, and from the beach up the hill
    /// (the far ends of the town) without getting stuck.
    #[test]
    fn the_auto_driver_reaches_the_far_ends_of_town() {
        let mut sim = town_sim();
        let map = RoadMap::build_with(&sim.course.world, sim.mario.pos, CELL, 40_000, cc::KART_ROOM, &|p| cc::city().shut_in(p));
        let city = cc::city();
        let mut ride = Ride::summon(&mut sim).expect("the kart");
        let mut bot = AutoDriver::default();
        for name in ["Lighthouse", "Windmill", "Chomp Square", "Pier"] {
            let l = city.landmarks.iter().find(|l| l.name == name).unwrap();
            let dest = map.nearest([l.stop[0], city.floor(l.stop[0], l.stop[1]), l.stop[1]]).unwrap();
            let field = map.distances(dest);
            let mut t = 0.0;
            let mut ended = 0;
            loop {
                let (x, y, _) = bot.steer(&map, &field, ride.pos(), ride.yaw() * PI / 32768.0, ride.speed());
                if let Tick::Ended(why) = ride.pre_tick(&mut sim, &pad(x, y, 0, 0)) {
                    ended += 1;
                    if ended < 4 {
                        eprintln!("  the ride ended ({why:?}) at {:?}", ride.pos());
                    }
                    for _ in 0..30 {
                        sim.tick(&ControllerSnapshot::default());
                    }
                    ride = Ride::summon(&mut sim).expect("back in the kart");
                }
                sim.tick(&ControllerSnapshot::default());
                t += 1.0 / TICKS;
                if std::env::var_os("JUMPMAN_COURIER_TRACE").is_some() && (t * TICKS) as u32 % 30 == 0 {
                    let p = ride.pos();
                    let n = map.nearest(p).unwrap();
                    let g = map.pos(map.ahead(&field, n, 3));
                    eprintln!("    t={t:.1} kart ({:.0},{:.0},{:.0}) yaw {:.2} speed {:.0} steer ({x:.0},{y:.0}) node {:?} f {:.0} goal {:?}", p[0], p[1], p[2], ride.yaw() * PI / 32768.0, ride.speed(), map.pos(n), field[n as usize], g);
                }
                let p = ride.pos();
                if (p[0] - l.stop[0]).hypot(p[2] - l.stop[1]) < 400.0 {
                    break;
                }
                if t >= 60.0 {
                    for w in city.rails.iter().chain(&city.walls).filter(|w| nearest_seg(w.a, w.b, [p[0], p[2]]) < 900.0) {
                        eprintln!("  near: wall {:?}-{:?} {:.0}..{:.0}", w.a, w.b, w.y0, w.y1);
                    }
                    for s in city.solids.iter().filter(|s| s.ring.iter().any(|q| (q[0] - p[0]).hypot(q[1] - p[2]) < 900.0)) {
                        eprintln!("  near: solid {:?} {:.0}..{:.0}", s.ring, s.y0, s.y1);
                    }
                    let n = map.nearest(p).unwrap();
                    eprintln!("  floors {:?} road {:?} node {:?} field {}", city.floors(p[0], p[2]), city.road_at(p[0], p[2]).map(|r| r.name), map.pos(n), field[n as usize]);
                }
                assert!(t < 60.0, "stuck on the way to the {name} at {p:?}");
            }
            eprintln!("  reached the {name} in {t:.1}s");
        }
    }

    fn nearest_seg(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
        cc::nearest_on(&[a, b], p).0
    }

    fn assets() -> Option<std::path::PathBuf> {
        let root = std::env::var_os("JUMPMAN_TEST_ASSETS").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../assets"));
        root.join("courses/bob.json").exists().then_some(root)
    }

    /// The whole loop on the real course, as the `JUMPMAN_COURIER_AUTO` hook plays it: the road-map driver picks up
    /// the first passengers and delivers them within the run clock.
    #[test]
    #[ignore = "needs the imported game data (JUMPMAN_TEST_ASSETS)"]
    fn the_auto_driver_delivers_on_bob() {
        let Some(root) = assets() else {
            eprintln!("no game data: skipped");
            return;
        };
        let mut sim = GameSim::load(&root, CourseRequest::new("bob")).unwrap();
        for _ in 0..40 {
            sim.tick(&ControllerSnapshot::default());
        }
        let world = sim.course.world.clone();
        let t0 = std::time::Instant::now();
        let map = RoadMap::build(&world, sim.mario.pos, CELL, 40_000);
        let stops = map.nodes.iter().filter(|n| n.stop).count();
        eprintln!("bob road map: {} points, {stops} stops, {:?}", map.len(), t0.elapsed());
        assert!(map.len() > 1500 && stops > 300, "the battlefield is mostly road: {} / {stops}", map.len());
        let mut ride = Ride::summon(&mut sim).expect("the kart");
        let mut run = Run::new(3, PASSENGERS.len());
        let mut bot = AutoDriver::default();
        let (mut picked, mut delivered, mut lost) = (0, 0, 0);
        for tick in 0..(90.0 * TICKS) as u32 {
            let field = run.field.clone();
            let (x, y, _) = bot.steer(&map, &field, ride.pos(), ride.yaw() * PI / 32768.0, ride.speed());
            let c = pad(x, y, 0, 0);
            if matches!(ride.pre_tick(&mut sim, &c), Tick::Ended(_)) {
                for _ in 0..30 {
                    sim.tick(&ControllerSnapshot::default());
                }
                ride = Ride::summon(&mut sim).expect("back in the kart");
                continue;
            }
            sim.tick(&ControllerSnapshot::default());
            for e in run.tick(&map, ride.pos(), ride.grounded(), ride.kart.mini_turbo) {
                match e {
                    Event::PickedUp { limit, .. } => {
                        picked += 1;
                        eprintln!("t={:.1}s picked up (limit {limit}s, trip {:.0})", tick as f64 / TICKS, run.job.as_ref().unwrap().dist);
                    }
                    Event::Delivered { tip, chain, .. } => {
                        delivered += 1;
                        eprintln!("t={:.1}s delivered: tip {tip}, chain {chain}, clock {:.1}", tick as f64 / TICKS, run.clock);
                    }
                    Event::Lost { .. } => {
                        lost += 1;
                        eprintln!("t={:.1}s lost a passenger at {:?}", tick as f64 / TICKS, ride.pos());
                    }
                    _ => {}
                }
            }
            if run.over || delivered >= 3 {
                break;
            }
        }
        eprintln!("picked {picked}, delivered {delivered}, lost {lost}, score {}", run.score);
        assert!(delivered >= 1, "no delivery: picked {picked}, lost {lost}");
        assert!(run.score > 0);
    }
}
