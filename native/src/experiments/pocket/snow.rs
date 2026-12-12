use super::{
    art::*,
    scene::{Prop, Scene},
    store, Fx, Input, Play,
};
use crate::experiments::foes::Species;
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
fn course() -> Vec<Feature> {
    let mut list = vec![];
    for n in 0..46 {
        let z = 32. + n as f32 * 25.;
        let lane = [0., -0.55, -0.55, 0., 0.55, 0., 0.55, -0.55][n % 8];
        let mut put = |x, kind| list.push(Feature { z, x, kind });
        match n % 10 {
            2 => put(lane, Rail),
            4 => put(0., Ramp),
            5 | 9 => {
                put(0., Log);
                continue;
            }
            7 => {
                put(-0.76, Arch);
                put(0.55, Flag)
            }
            _ => put(lane, Flag),
        }
        if n % 10 != 7 {
            put(if lane < 0. { 0.58 } else { -0.62 }, Pine)
        }
        if n >= 15 && n % 10 != 7 {
            put(if lane == 0. { 0.62 } else { 0. }, Pine)
        }
    }
    list
}
pub(super) struct Run {
    course: Vec<Feature>,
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
        let ghost = store::get(GHOST).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        Self {
            course: course(),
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
            self.air = (self.air - dt).max(0.);
            if self.air == 0. && self.spin.abs() > 0.38 {
                self.reward("AIR SPIN", 150, fx)
            }
        }
        self.v += (dir * 1.72 - self.v) * (dt * 10.).min(1.);
        if self.rail == 0. && self.stun == 0. {
            self.x = (self.x + self.v * dt).clamp(-0.96, 0.96);
        }
        let target = if self.stun > 0. {
            6.
        } else if self.x.abs() > 0.84 {
            13.
        } else if both || self.rail > 0. {
            31.
        } else {
            21.
        };
        self.speed += (target - self.speed) * (dt * 4.).min(1.);
        self.lead = (self.lead + (self.speed - 20. - self.z / 480.) * dt).min(75.);
        let prev = self.z;
        self.z += self.speed * dt;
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
                Log if self.air <= 0.05 && self.x.abs() < 0.79 => self.crash(fx),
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
                    self.reward("ICE TUNNEL", 300, fx);
                    self.speed = 38.;
                }
                _ => (),
            }
        }
        if self.lead <= 0. {
            fx.end = Some(false)
        } else if self.z >= FINISH {
            fx.end = Some(true);
            fx.score += (100. - self.time).max(0.) as u32 * 100;
        }
    }
    fn crash(&mut self, fx: &mut Fx) {
        if self.stun > 0. {
            return;
        }
        self.lead -= 10.;
        self.stun = 0.65;
        self.speed = 7.;
        self.combo = 0;
        self.banner = "WIPEOUT";
        self.until = self.time + 1.;
        fx.burst(320, 230, ROSE);
    }
    fn project(&self, x: f32, d: f32) -> (f32, f32, f32) {
        let k = 1. / (1. + d / 20.);
        let bend = (self.z / 65. + d / 85.).sin() * d * 1.15;
        (320. + (x * 230. - self.x * 175. + bend) * k, 86. + 164. * k, k)
    }
}
impl Play for Run {
    fn cancel(&mut self) {
        self.tuck = 0.;
    }
    fn tick(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        self.update(dt, i, fx);
        if fx.end == Some(true) && (self.ghost.is_empty() || self.line.len() < self.ghost.len()) {
            store::set(GHOST, serde_json::json!(&self.line));
        }
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        self.scene(f, fx, scene)
    }
}

fn pine(f: &mut Fb, x: f32, y: f32, k: f32, scene: &Scene, key: &str) {
    let r = R::new((x - 30. * k) as i32, (y - 112. * k) as i32, (60. * k) as i32, (112. * k) as i32);
    if key == "fir" && scene.draw(f, key, R::new((x - 43. * k) as i32, (y - 86. * k) as i32, (86. * k) as i32, (86. * k) as i32))
    {
        return;
    }
    if scene.draw(f, "pine", r) {
        return;
    }
    let w = 32. * k;
    rect(f, (x - 4. * k) as i32, (y - 28. * k) as i32, (8. * k) as i32, (28. * k) as i32, rgb(0x333658));
    for i in 0..3 {
        let a = w * (1. - i as f32 * 0.2);
        let h = y - (14. + 22. * i as f32) * k;
        f.poly(&[(x - a, h), (x, h - w * 1.5), (x + a, h)], rgb(0x143559));
        f.poly(&[(x - a * 0.81, h - w * 0.3), (x, h - w * 1.5), (x + a * 0.8, h - w * 0.3), (x, h - w * 0.59)], rgb(0xceeeff));
        f.poly(&[(x, h - w * 1.5), (x + a, h), (x, h - w * 0.32)], with_alpha(rgb(0x1e6392), 112))
    }
}
fn rider(scene: &mut Scene, spin: f32, f: &mut Fb, x: f32, y: f32, k: f32, air: f32, lean: f32, color: Rgba) {
    let lift = air * (1. - air) * 264. * k;
    let a = lean * 0.24;
    let px = x as i32;
    let py = (y - lift) as i32;
    f.disc(x, y, k * 13., with_alpha(rgb(0x4362a0), 88));
    for j in -23..=23 {
        f.disc(x + j as f32 * k * a.cos(), y - lift + j as f32 * k * a.sin(), 4. * k, INK);
        f.disc(x + j as f32 * k * a.cos(), y - lift + j as f32 * k * a.sin() - 2., 2.5 * k, color);
    }
    if color == VIOLET {
        if scene.prop(Prop::Penguin, x, y - lift - 21. * k, k * 56., std::f32::consts::PI) {
            return;
        }
    } else {
        let yaw = 2.64 - lean * 0.4 + if air > 0. { spin * std::f32::consts::TAU } else { 0. };
        if scene.player(x, y - lift - 3., 64. * k, yaw, -lean * 0.3, if air > 0. { 1. - air } else { 0. }) {
            return;
        }
    }
    let size = (k * 3.).round().clamp(1., 4.) as i32;
    hero(f, px + (lean * 6.) as i32, py - size * 7 - 3, size, color);
    rect(f, px + (lean * 6.) as i32 - 5 * size, py - 10 * size - 3, size * 10, size * 2, INK);
    rect(f, px + (lean * 6.) as i32 - 4 * size, py - 10 * size - 3, size * 8, size, ICE);
}
impl Run {
    fn scene(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        let zone = (self.z / 400.).min(2.) as usize;
        let sun = [rgb(0xffadaa), rgb(0x94e5fa), rgb(0xf99668)][zone];
        gradient(f, 0, 114, rgb(0x473994), sun);
        f.disc(444., 75., 32., with_alpha(GOLD, 92));
        f.disc(444., 75., 24., rgb(0xffefb0));
        for j in 0..12 {
            let x = j as f32 * 63. - 28. - self.x * 21.;
            let top = 42. + (j * 31 % 48) as f32;
            f.poly(&[(x - 101., 133.), (x, top), (x + 80., 133.)], rgb(0x767cc1));
            f.poly(&[(x - 101., 133.), (x, top), (x - 8., 92.), (x - 27., 104.)], rgb(0xa5b8e6));
            f.poly(
                &[
                    (x - 32., top + (133. - top) * 0.32),
                    (x, top),
                    (x + 24., top + (133. - top) * 0.30),
                    (x + 3., top + 12.),
                    (x - 7., top + 16.),
                ],
                PAPER,
            );
        }
        if scene.sky(f, "ccm", 0, 113, 300 + (self.x * 90. + self.z * 0.18) as i32) {
            rect(f, 0, 0, 640, 113, with_alpha(sun, 38));
        }
        gradient(f, 113, 207, rgb(0xb1cef4), rgb(0xf6ffff));
        for y in 113..320 {
            let k = (y - 86) as f32 / 164.;
            let d = 20. / k - 20.;
            let (l, _, _) = self.project(-1.06, d);
            let (r, _, _) = self.project(1.06, d);
            let c = if ((d + self.z) / 5.).floor() as i32 % 2 == 0 { rgb(0x8aaee3) } else { rgb(0x829fda) };
            f.hline(0, y, l as i32, c);
            f.hline(r as i32, y, 640 - r as i32, c);
            if ((d + self.z) / 2.).floor() as i32 % 2 == 0 {
                for a in [l, r] {
                    f.hline(a as i32 - 3, y, 6, PAPER);
                }
            }
        }
        for n in (0..17).rev() {
            let d = n as f32 * 7. - self.z % 7.;
            for side in [-1., 1.] {
                let (x, y, k) = self.project(side * 1.25, d);
                let index = (self.z / 7.) as u32 + n;
                if index % 8 == 3 && side < 0. && scene.foe(index, Species::SirSlush, x, y, 16. * k, fx.time) {
                    continue;
                }
                pine(
                    f,
                    x,
                    y,
                    k,
                    scene,
                    match index % 5 {
                        1 => "fir",
                        3 => "fir",
                        _ => "pine",
                    },
                );
            }
        }
        for feat in self.course.iter().rev() {
            let d = feat.z - self.z;
            if !(-6.0..100.).contains(&d) {
                continue;
            }
            let (x, y, k) = self.project(feat.x, d);
            let (a, b) = (x as i32, y as i32);
            match feat.kind {
                Pine => pine(f, x, y, k, scene, "pine"),
                Flag => {
                    for dir in [-1., 1.] {
                        let u = (x + dir * k * 55.) as i32;
                        let h = (50. * k) as i32;
                        rect(f, u, b - h, (5. * k).ceil() as i32, h, INK);
                        f.poly(
                            &[(u as f32, y - 50. * k), (u as f32, y - 27. * k), (u as f32 - dir * 22. * k, y - 40. * k)],
                            ROSE,
                        );
                    }
                }
                Log => {
                    let w = (k * 182.) as i32;
                    rect(f, a - w, b - (19. * k) as i32, w * 2, (20. * k) as i32, rgb(0x632f46));
                    for i in -6..=6 {
                        let u = x + i as f32 * 27. * k;
                        f.poly(&[(u - 10. * k, y - 3. * k), (u, y - 17. * k), (u + 10. * k, y - 3. * k)], GOLD)
                    }
                }
                Ramp => {
                    f.poly(
                        &[(x - 64. * k, y), (x - 42. * k, y - 37. * k), (x + 42. * k, y - 37. * k), (x + 64. * k, y)],
                        rgb(0x3078c7),
                    );
                    f.poly(&[(x - 28. * k, y - 8. * k), (x, y - 31. * k), (x + 28. * k, y - 8. * k), (x, y - 16. * k)], PAPER)
                }
                Rail => {
                    let (u, v, _) = self.project(feat.x, d + 17.);
                    for j in -3..=3 {
                        f.line((u + j as f32, v - 9.), (x + j as f32, y - 12. * k), if j == 0 { GOLD } else { INK })
                    }
                }
                Arch => {
                    f.disc(x, y, k * 58., rgb(0x407cd2));
                    f.disc(x, y, k * 47., INK);
                    jewel(f, a, b - (25. * k) as i32, (13. * k) as i32, GOLD)
                }
            }
        }
        if let Some(&[x, z, air]) =
            self.ghost.get((self.time * 10.) as usize).filter(|g| g[1] >= self.z - 4. && g[1] < self.z + 70.)
        {
            let (a, b, k) = self.project(x, z - self.z);
            rider(scene, 0., f, a, b, k, air, 0., VIOLET)
        }
        let (x, y, k) = self.project(self.x, 0.);
        if self.air <= 0. {
            for n in 0..19 {
                let h = (n * 19 + (fx.time * 75.) as i32) % 43;
                f.disc(x + (n * 31 % 37 - 18) as f32 - self.v * h as f32 * 0.38, y + h as f32, 3., PAPER)
            }
        }
        rider(
            scene,
            self.spin,
            f,
            x,
            y,
            if self.tuck > 0. { k * 0.65 } else { k },
            self.air,
            self.v * 0.6,
            if self.stun > 0. { ROSE } else { GOLD },
        );
        for j in 0..50 {
            let x = (j * 127 + (fx.time * 10.) as i32) % 640;
            let y = (j * 73 + (fx.time * 70.) as i32) % 320;
            f.disc(x as f32, y as f32, 1.3, PAPER);
        }
        for j in 0..24 {
            f.disc((j * 29) as f32, 302. + self.lead * 0.68 + (fx.time * 4. + j as f32).sin() * 7., 26., rgb(0x9dc9f4));
        }
        bar(f, ["SUNRISE PASS", "ICE FOREST", "DUSK RIDGE"][zone], fx.score, 0);
        label(f, 514, 10, &format!("{}M", (FINISH - self.z).ceil().max(0.) as i32), 2, ICE);
        rect(f, 0, 32, (640. * self.z / FINISH) as i32, 4, GOLD);
        if !self.started {
            label(f, 320, 118, "AVALANCHE", 4, PAPER);
            label(f, 320, 158, "HOLD LEFT OR RIGHT TO CARVE", 2, GOLD);
            hint(f, "HOLD BOTH TO TUCK   /   RELEASE TO JUMP")
        } else {
            label(f, 144, 291, &format!("SNOW  {}M", self.lead.max(0.) as i32), 2, if self.lead < 24. { ROSE } else { PAPER });
            label(f, 491, 291, &format!("{:.1} S", self.time), 2, PAPER);
            if self.tuck > 0.08 {
                label(f, 320, 76, "RELEASE TO JUMP", 2, GOLD)
            } else if self.course.iter().any(|p| p.kind == Log && (0.0..38.).contains(&(p.z - self.z))) && self.air == 0. {
                label(f, 320, 76, "HOLD BOTH - RELEASE TO JUMP", 2, GOLD);
            } else if self.time < self.until {
                label(f, 320, 76, &format!("{}  X{}", self.banner, self.combo), 2, PAPER)
            }
        }
    }
}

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
