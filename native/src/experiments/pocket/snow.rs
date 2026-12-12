use super::{
    art::*,
    scene::{Prop, Scene},
    store, Fx, Input, Play,
};
use crate::experiments::foes::Species;
use bevy::{math::vec3, prelude::*};
const FINISH: f32 = 1200.;
const GHOST: &str = "avalanche.best-line";
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Pine,
    Log,
    Flag,
    Ramp,
    Rail,
    Arch,
}
use Kind::*;
#[derive(Clone, Copy)]
struct Feature {
    z: f32,
    x: f32,
    kind: Kind,
}
const PEAKS: [&str; 3] = ["SUNRISE PASS", "GLACIER BOWL", "NIGHTFALL"];
const BOARDS: [&str; 3] = ["CARVER", "JET", "CLOUD"];
const BOARD: R = R::new(70, 173, 166, 42);
fn mountain(n: usize) -> R {
    R::new(65 + 172 * n as i32, 63, 166, 49)
}
fn finish(m: usize) -> f32 {
    FINISH + m as f32 * 300.
}
fn fork(z: f32) -> bool {
    (110.0..194.).contains(&(z % 300.))
}
fn express(z: f32, m: usize) -> f32 {
    if ((z / 300.) as usize + m) % 2 == 0 {
        -1.
    } else {
        1.
    }
}
fn course(m: usize) -> Vec<Feature> {
    let mut list = vec![];
    let mut rng = crate::experiments::swarm_core::Rng::new(4147 + m as u64);
    for sector in 0..4 + m {
        let base = sector as f32 * 300.;
        let fast = express(base, m);
        let mut put = |z, x, kind| list.push(Feature { z: base + z, x, kind });
        let side = if rng.chance(0.5) { 1. } else { -1. };
        put(30., 0., Flag);
        put(48., 0.57 * side, if m == 1 { Rail } else { Ramp });
        put(48., -0.56 * side, Pine);
        put(78., 0., Log);
        put(103., fast * 0.54, Arch);
        put(122., -fast * 0.52, Rail);
        put(141., fast * 0.54, Log);
        put(170., fast * 0.54, Arch);
        put(173., -fast * 0.52, Flag);
        for n in 0..4 {
            let x = ([-0.56, 0., 0.56])[rng.below(3) as usize];
            let z = 211. + n as f32 * 23.;
            put(
                z,
                x,
                match (n + sector + m) % 5 {
                    0 => Ramp,
                    2 => Rail,
                    _ => Flag,
                },
            );
            put(z, if x < 0. { 0.57 } else { -0.57 }, Pine);
            if m > 0 && n == 2 {
                put(z, if x == 0. { 0.57 } else { 0. }, Pine);
            }
        }
    }
    list
}

pub(super) struct Run {
    course: Vec<Feature>,
    mountain: usize,
    board: usize,
    medals: u32,
    branch: f32,
    boost: f32,
    clean: bool,
    rivals: [f32; 3],
    tricks: u32,
    x: f32,
    v: f32,
    z: f32,
    speed: f32,
    air: f32,
    tuck: f32,
    spin: f32,
    rail: f32,
    stun: f32,
    lead: f32,
    started: bool,
    time: f32,
    combo: u32,
    banner: &'static str,
    until: f32,
    ghost: Vec<[f32; 3]>,
    line: Vec<[f32; 3]>,
}
impl Run {
    pub fn new() -> Self {
        Self::peak(0)
    }
    fn peak(m: usize) -> Self {
        let ghost = store::get(&Self::ghost_key(m)).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        Self {
            course: course(m),
            mountain: m,
            board: 0,
            medals: store::get_f64("avalanche.medals").unwrap_or(0.) as u32,
            branch: 0.,
            boost: 0.,
            clean: true,
            rivals: [4., 8., 12.],
            tricks: 0,
            x: 0.,
            v: 0.,
            z: 0.,
            speed: 18.,
            air: 0.,
            tuck: 0.,
            spin: 0.,
            rail: 0.,
            stun: 0.,
            lead: 55.,
            started: false,
            time: 0.,
            combo: 0,
            banner: "",
            until: 0.,
            ghost,
            line: vec![],
        }
    }
    fn ghost_key(m: usize) -> String {
        format!("{GHOST}.race-{m}")
    }
    fn rank(&self) -> usize {
        1 + self.rivals.iter().filter(|&&z| z > self.z).count()
    }
    fn jump(&mut self, fx: &mut Fx) {
        self.air = 1.;
        self.spin = 0.;
        self.rail = 0.;
        fx.cue = Some("triple_jump");
    }
    fn reward(&mut self, msg: &'static str, points: u32, fx: &mut Fx) {
        self.combo = (self.combo + 1).min(8);
        fx.score += points * self.combo;
        self.banner = msg;
        self.until = self.time + 0.9;
        self.lead = (self.lead + 4.).min(75.);
        fx.burst(320, 217, GOLD)
    }
    fn update(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        if !self.started {
            if let Some(m) = (0..3).find(|&n| i.hit(mountain(n)) || i.choice == Some(n)) {
                let board = self.board;
                *self = Self::peak(m);
                self.board = board;
                fx.cue = Some("coin");
                return;
            }
            if i.hit(BOARD) && !(i.left && i.right) {
                let count = 1 + self.medals.count_ones().min(2) as usize;
                self.board = (self.board + 1) % count;
                self.banner = if count == 1 { "FINISH TO UNLOCK JET" } else { BOARDS[self.board] };
                self.until = 2.;
                fx.cue = Some("coin_bounce");
                return;
            }
            if i.point.is_some() && !i.press {
                return;
            }
            self.started = i.left || i.right || i.press || i.accept;
            if !self.started {
                return;
            }
        }
        let both = i.left && i.right;
        let dir = (i.right as i32 - i.left as i32) as f32;
        self.time += dt;
        self.stun = (self.stun - dt).max(0.);
        self.rail = (self.rail - dt).max(0.);
        if both && self.air <= 0. {
            self.tuck += dt
        } else {
            if self.tuck > 0.08 && self.air <= 0. && self.stun <= 0. {
                self.jump(fx)
            }
            self.tuck = 0.;
        }
        if self.air > 0. {
            self.spin += dir * dt;
            self.air = (self.air - dt * if self.board == 2 { 0.76 } else { 1. }).max(0.);
            if self.air == 0. && self.spin.abs() > 0.38 {
                self.tricks += 1;
                self.boost = 1.25;
                self.reward(
                    if self.spin.abs() > 0.79 { "DOUBLE SPIN" } else { "AIR SPIN" },
                    if self.spin.abs() > 0.79 { 330 } else { 150 },
                    fx,
                )
            }
        }
        self.v += (dir * 1.72 - self.v) * (dt * if self.board == 0 { 13. } else { 9. }).min(1.);
        if self.rail == 0. && self.stun == 0. {
            self.x = (self.x + self.v * dt).clamp(-0.96, 0.96);
        }
        self.boost = (self.boost - dt).max(0.);
        if fork(self.z) {
            if self.branch == 0. {
                self.branch = if self.x < 0. { -1. } else { 1. };
                self.clean = true;
            }
            self.x = self.branch * (self.branch * self.x).max(0.22);
        } else {
            self.branch = 0.;
        }
        let target = if self.stun > 0. {
            6.
        } else if self.boost > 0. {
            38.
        } else if self.x.abs() > 0.88 {
            13.
        } else if both || self.rail > 0. {
            if self.board == 1 {
                34.
            } else {
                31.
            }
        } else {
            21.
        };
        self.speed += (target - self.speed) * (dt * 4.).min(1.);
        self.lead = (self.lead + (self.speed - 19.5 - self.z / 620. - self.mountain as f32 * 0.65) * dt).min(75.);
        let prev = self.z;
        self.z += self.speed * dt;
        for (j, r) in self.rivals.iter_mut().enumerate() {
            let pace = 20.6 + j as f32 * 1.65 + self.mountain as f32 * 0.85;
            let burst = if (*r % 300.) > 167. && (*r % 300.) < 205. && j == 2 { 5. } else { 0. };
            *r += dt * (pace + burst + 1.6 * (self.time * 0.81 + j as f32).sin());
        }
        if self.line.len() as f32 <= self.time * 10. {
            self.line.push([self.x, self.z, self.air])
        }
        for j in 0..self.course.len() {
            let Feature { z, x, kind } = self.course[j];
            if z <= prev || z > self.z {
                continue;
            }
            let dx = (self.x - x).abs();
            match kind {
                Pine if dx < 0.16 => self.crash(fx),
                Log if self.air <= 0.05 && (if x == 0. { self.x.abs() < 0.79 } else { self.x * x > 0. }) => self.crash(fx),
                Ramp if dx < 0.28 => {
                    self.jump(fx);
                    self.reward("KICKER", 60, fx)
                }
                Flag if dx < 0.24 => self.reward("CLEAN GATE", 80, fx),
                Rail if dx < 0.19 => {
                    self.x = x;
                    self.rail = 0.7;
                    self.air = 0.;
                    self.reward("RAIL GRIND", 160, fx)
                }
                Arch if dx < 0.22 => {
                    if fork(z) && self.clean {
                        self.reward("SHORTCUT", 450, fx);
                        self.boost = 2.;
                        self.z += 18.;
                    } else if !fork(z) {
                        self.reward("EXPRESS LINE", 100, fx)
                    }
                }
                _ => (),
            }
        }
        if self.lead <= 0. {
            fx.end = Some(false)
        } else if self.z >= finish(self.mountain) {
            fx.end = Some(true);
            fx.score += (100. - self.time).max(0.) as u32 * 100 + (4 - self.rank()) as u32 * 1200;
        }
    }
    fn crash(&mut self, fx: &mut Fx) {
        if self.stun > 0. {
            return;
        }
        self.clean = false;
        self.boost = 0.;
        self.lead -= 10.;
        self.stun = 0.65;
        self.speed = 7.;
        self.combo = 0;
        self.banner = "WIPEOUT";
        self.until = self.time + 1.;
        fx.burst(320, 230, ROSE);
    }
    // Local floating origin keeps the camera and track on the same slope over long runs.
    fn at(&self, x: f32, z: f32) -> Vec3 {
        let d = z - self.z;
        let bend = |a: f32| (a / 54. + self.mountain as f32).sin() * (4. + self.mountain as f32 * 2.);
        let split = ((z % 300. - 110.) / 84.).clamp(0., 1.) * std::f32::consts::PI;
        let width = 9. + split.sin() * 4.;
        vec3(x * width + bend(z) - bend(self.z), -d * 0.12 + ((z / 18.).sin() - (self.z / 18.).sin()) * 0.48, -d)
    }
}
impl Play for Run {
    fn cancel(&mut self) {
        self.tuck = 0.;
    }
    fn tick(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        self.update(dt, i, fx);
        if fx.end == Some(true) {
            self.medals |= 1 << self.mountain;
            store::set("avalanche.medals", serde_json::json!(self.medals));
            if self.ghost.is_empty() || self.line.len() < self.ghost.len() {
                store::set(&Self::ghost_key(self.mountain), serde_json::json!(&self.line));
            }
            fx.summary = format!("PLACE {} OF 4   /   {:.1} S   /   {} SPINS", self.rank(), self.time, self.tricks);
        }
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        self.scene(f, fx, scene)
    }
}

#[path = "slope.rs"]
mod slope;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tuck_release_jumps_and_cancel_does_not() {
        let mut g = Run::new();
        let mut fx = Fx::default();
        let both = Input { left: true, right: true, ..Default::default() };
        g.update(0.1, both, &mut fx);
        g.cancel();
        g.update(0.02, Input::default(), &mut fx);
        assert_eq!(g.air, 0.);
        g.update(0.1, both, &mut fx);
        g.update(0.02, Input::default(), &mut fx);
        assert!(g.air > 0.9);
    }
    #[test]
    fn forks_commit_to_one_side_and_clean_arch_skips_18_metres() {
        let mut g = Run::peak(0);
        let mut fx = Fx::default();
        g.z = 169.9;
        g.started = true;
        g.x = -0.54;
        g.update(0.02, Input::default(), &mut fx);
        assert!(g.z > 188. && g.boost > 0.);
        g.z = 180.;
        g.x = 0.4;
        g.update(0.02, Input::default(), &mut fx);
        assert!(g.x < 0.);
    }
    #[test]
    fn every_mountain_can_be_finished_with_the_starting_board() {
        for m in 0..PEAKS.len() {
            let mut g = Run::peak(m);
            let mut fx = Fx::default();
            for _ in 0..7200 {
                let tuck = !g.course.iter().any(|p| p.kind == Log && (7.0..13.).contains(&(p.z - g.z)));
                g.update(1. / 60., Input { left: tuck, right: tuck, ..Default::default() }, &mut fx);
                if fx.end.is_some() {
                    break;
                }
            }
            assert_eq!(fx.end, Some(true), "mountain {m} at {}m", g.z);
        }
    }
    #[test]
    fn carving_and_jumping_beats_the_snow_but_coasting_fails() {
        for jump in [false, true] {
            let mut g = Run::new();
            let mut fx = Fx::default();
            for n in 0..4800 {
                let tuck = jump && g.course.iter().any(|feat| feat.kind == Log && (11.0..19.).contains(&(feat.z - g.z)));
                let aim = g.course.iter().find(|p| p.z > g.z && p.kind != Pine).map_or(0., |p| p.x);
                let dx = aim - g.x - g.v * 0.08;
                g.update(
                    1. / 60.,
                    Input {
                        press: n == 0,
                        left: tuck || (jump && dx < -0.04),
                        right: tuck || (jump && dx > 0.04),
                        ..Default::default()
                    },
                    &mut fx,
                );
                if fx.end.is_some() {
                    break;
                }
            }
            assert_eq!(fx.end, Some(jump), "z {} lead {}", g.z, g.lead)
        }
    }
}
