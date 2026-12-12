//! Skyhook. Rope angles are measured from vertical, in screen space.
//! The player, race opponents and time-trial recording share the course clock.
use super::{
    art::*,
    scene::{Prop, Scene},
    voyage::*,
    Fx, Input, Play,
};
use crate::experiments::foes::Species;
use bevy::math::{vec2, Vec2};

const SAVE: &str = "skyhook_v1";
const NAMES: [&str; 4] = ["PALM ARCHES", "SUN SPIRES", "ORBIT RUINS", "CINDER FALLS"];
const LENGTH: [usize; 4] = [32, 38, 44, 50];
const EVENTS: [&str; 3] = ["RACE", "TRIAL", "STYLE"];
const TALENT: [&str; 6] = ["WIDE PERFECT", "HEAVY SWING", "LONG HOOK", "FAST RELEASE", "SOFT FALL", "AIR BOOST"];
const TARGET: [u32; 4] = [3600, 4500, 5400, 6400];
const DT: f32 = 1. / 120.;
const G: f32 = 610.;
const GOLD_MIN: f32 = 0.36;
const GOLD_MAX: f32 = 0.68;
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Book {
    time: [f32; 4],
    style: [u32; 4],
    wins: u8,
    // A sample every tenth of a second, with no model or ROM data.
    ghost: [Vec<[i16; 2]>; 4],
}
struct Anchor {
    home: Vec2,
    sway: Vec2,
    phase: f32,
    frequency: f32,
}
impl Anchor {
    fn motion(&self, time: f32) -> (Vec2, Vec2, Vec2) {
        let a = time * self.frequency + self.phase;
        let d = self.sway * a.sin();
        (self.home + d, self.sway * (a.cos() * self.frequency), -d * self.frequency * self.frequency)
    }
}
struct Course {
    site: usize,
    anchors: Vec<Anchor>,
    finish: f32,
}
impl Course {
    fn build(site: usize) -> Self {
        let mut anchors = vec![];
        let mut x = 150.;
        for j in 0..LENGTH[site] {
            let h = [0., 9., -7., 4., -4., 10., 2., -8.][j % 8];
            let sway = if j < 2 {
                Vec2::ZERO
            } else {
                match site {
                    1 if j % 3 == 1 => vec2(0., 14.),
                    2 if j % 2 == 0 => vec2(17., 8.),
                    3 => vec2(12., 15.),
                    _ => Vec2::ZERO,
                }
            };
            anchors.push(Anchor { home: vec2(x, 81. + h), sway, phase: j as f32 * 1.7, frequency: 1.35 + 0.18 * site as f32 });
            x += 205. + [0., 12., -9., 16., -11., 4.][j % 6];
        }
        Self { site, finish: x - 89., anchors }
    }
    fn spring(&self, j: usize) -> bool {
        j % 6 == 3 && j + 2 < self.anchors.len()
    }
    fn hazard(&self, j: usize, time: f32) -> Option<Vec2> {
        if j % 5 != 2 || self.spring(j) {
            return None;
        }
        let p = self.anchors[j].motion(time).0;
        Some(p + vec2(70. + 16. * (time * 1.8).cos(), 158. - self.site as f32 * 5.))
    }
    fn wind(&self, x: f32) -> f32 {
        if self.site >= 2 && (x / 510.) as i32 % 3 == 1 {
            -82.
        } else {
            0.
        }
    }
}
#[derive(Clone, Copy)]
struct Rope {
    angle: f32,
    omega: f32,
    len: f32,
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Beat {
    #[default]
    None,
    Catch,
    Release,
    Perfect,
    Shortcut,
    Hit,
    Miss,
    Finish,
}
#[derive(Clone)]
struct Rider {
    p: Vec2,
    v: Vec2,
    rope: Option<Rope>,
    next: usize,
    latched: f32,
    guard: f32,
    perk: usize,
    fall_count: u32,
    combo: u32,
    best: u32,
    points: u32,
    shortcuts: u32,
    done: Option<f32>,
}
impl Rider {
    fn new(perk: usize) -> Self {
        Self {
            p: vec2(60., 159.),
            v: vec2(125., 100.),
            rope: None,
            next: 0,
            latched: 0.,
            guard: 0.,
            perk,
            fall_count: 0,
            combo: 0,
            best: 0,
            points: 0,
            shortcuts: 0,
            done: None,
        }
    }
    fn window(&self) -> (f32, f32) {
        if self.perk == 0 {
            (GOLD_MIN - 0.06, GOLD_MAX + 0.06)
        } else {
            (GOLD_MIN, GOLD_MAX)
        }
    }
    fn recover(&mut self, c: &Course, t: f32) {
        self.combo = 0;
        self.fall_count += 1;
        self.rope = None;
        self.latched = 0.;
        self.next = self.next.min(c.anchors.len() - 1);
        let a = c.anchors[self.next].motion(t).0;
        self.p = a + vec2(-128., 55.);
        self.v = vec2(108., 32.);
        self.guard = 0.75;
    }
    fn can_catch(&self, delta: Vec2) -> bool {
        let reach = if self.perk == 2 { 184. } else { 170. };
        delta.x >= -106. && delta.x < 18. && delta.y > 47. && delta.length() <= reach
    }
    fn attach(&mut self, p: Vec2, vel: Vec2) {
        let d = self.p - p;
        let angle = d.x.atan2(d.y);
        let tangent = vec2(angle.cos(), -angle.sin());
        // Project away radial velocity. A short winch impulse rescues
        // low-energy catches without changing the release direction.
        let speed = (self.v - vel).dot(tangent).clamp(126., 288.);
        self.rope = Some(Rope { len: d.length(), angle, omega: speed / d.length() });
        self.latched = 0.;
    }
    fn in_window(&self, r: Rope) -> bool {
        let (lo, hi) = self.window();
        r.omega > 0. && (lo..=hi).contains(&r.angle)
    }
    fn fly(&mut self, c: &Course) {
        self.v.y += (if self.perk == 4 { G * 0.90 } else { G }) * DT;
        self.v.x = (self.v.x + c.wind(self.p.x) * DT).max(18.);
        self.p += self.v * DT;
    }
    fn release(&mut self, c: &Course) -> Beat {
        let rope = self.rope.take().unwrap();
        let k = self.next;
        self.next += 1;
        let good = self.in_window(rope);
        self.points += 25;
        if !good {
            self.combo = 0;
            return Beat::Release;
        }
        self.combo += 1;
        self.best = self.best.max(self.combo);
        self.points += 60 + 25 * self.combo.min(8);
        if c.spring(k) && rope.angle >= 0.54 {
            // The gold sling bypasses one tower. The next catch still
            // requires a fresh press.
            self.next += 1;
            self.shortcuts += 1;
            self.points += 320;
            self.v = vec2(385., -237.);
            Beat::Shortcut
        } else {
            let push = (if self.perk == 3 { 56. } else { 38. }) + (240. - self.v.length()).max(0.);
            self.v += vec2(rope.angle.cos(), -rope.angle.sin()) * push;
            if self.perk == 5 {
                self.v.y -= 18.;
            }
            Beat::Perfect
        }
    }
    fn advance(&mut self, c: &Course, t: f32, held: bool) -> Beat {
        if self.done.is_some() {
            return Beat::None;
        }
        self.guard = (self.guard - DT).max(0.);
        let mut beat = Beat::None;
        if let Some(anchor) = c.anchors.get(self.next) {
            let (p, vel, _) = anchor.motion(t);
            if held && self.rope.is_none() && self.can_catch(self.p - p) {
                self.attach(p, vel);
                beat = Beat::Catch;
            }
            if self.rope.is_some() && !held {
                beat = self.release(c);
            }
        }
        if let Some(r) = &mut self.rope {
            let a = &c.anchors[self.next];
            let accel = a.motion(t).2;
            let (p, vel, _) = a.motion(t + DT);
            let gravity = if self.perk == 1 { G * 1.13 } else { G };
            let tangent = vec2(r.angle.cos(), -r.angle.sin());
            r.omega += ((vec2(0., gravity) - accel).dot(tangent) / r.len - 0.06 * r.omega) * DT;
            if r.len > 122. {
                let new_len = (r.len - 125. * DT).max(122.);
                r.omega *= r.len / new_len;
                r.len = new_len;
            }
            r.angle += r.omega * DT;
            self.p = p + vec2(r.angle.sin(), r.angle.cos()) * r.len;
            self.v = vel + vec2(r.angle.cos(), -r.angle.sin()) * (r.omega * r.len);
            self.latched += DT;
        } else {
            self.fly(c);
        }
        if self.p.x >= c.finish && self.p.y < 291. {
            self.done = Some(t + DT);
            return Beat::Finish;
        }
        if self.p.y > 299.
            || self.latched > 2.4
            || self.rope.is_none() && c.anchors.get(self.next).is_some_and(|a| self.p.x > a.home.x + 56.)
        {
            self.recover(c, t + DT);
            return Beat::Miss;
        }
        if self.guard <= 0. {
            for j in self.next.saturating_sub(2)..=(self.next.min(c.anchors.len() - 1)) {
                if c.hazard(j, t).is_some_and(|p| self.p.distance(p) < 26.) {
                    self.guard = 0.8;
                    self.combo = 0;
                    self.points = self.points.saturating_sub(90);
                    if self.rope.is_none() {
                        self.v.x *= 0.84;
                    }
                    return Beat::Hit;
                }
            }
        }
        beat
    }
}
pub(super) struct Skyhook {
    course: Course,
    book: Book,
    event: usize,
    player: Rider,
    bots: [Rider; 3],
    samples: Vec<[i16; 2]>,
    active: bool,
    held: bool,
    frames: usize,
    accum: f32,
    notice: &'static str,
    until: f32,
    trail: Vec<Vec2>,
}
impl Skyhook {
    pub fn new() -> Self {
        Self::run(0, 0, read(SAVE))
    }
    fn run(site: usize, event: usize, book: Book) -> Self {
        Self {
            course: Course::build(site),
            book,
            event,
            player: Rider::new(0),
            bots: [Rider::new(1), Rider::new(3), Rider::new(4)],
            active: false,
            held: false,
            frames: 0,
            accum: 0.,
            samples: vec![],
            notice: "",
            until: 0.,
            trail: vec![],
        }
    }
    fn time(&self) -> f32 {
        self.frames as f32 * DT
    }
    fn place(&self) -> usize {
        1 + self.bots.iter().filter(|b| b.done.is_some() || b.p.x > self.player.p.x).count()
    }
    fn complete(&mut self, fx: &mut Fx, clear: bool) {
        let site = self.course.site;
        let time = self.time();
        let place = self.place();
        let won = clear
            && match self.event {
                0 => place == 1,
                1 => true,
                _ => self.player.points >= TARGET[site],
            };
        if clear {
            fx.score = self.player.points
                + match self.event {
                    0 => [2400, 1200, 600, 0][place - 1],
                    1 => ((100. - time).max(0.) * 65.) as u32,
                    _ => 0,
                };
            if self.event == 0 && won {
                self.book.wins |= 1 << site;
            }
            if self.event == 1 && (self.book.time[site] == 0. || time < self.book.time[site]) {
                self.book.time[site] = time;
                self.book.ghost[site] = std::mem::take(&mut self.samples);
            }
            if self.event == 2 {
                self.book.style[site] = self.book.style[site].max(self.player.points);
            }
            save(SAVE, &self.book);
        }
        fx.summary = if !clear {
            format!("{}M   /   BEST STREAK {}", (self.player.p.x / 10.) as u32, self.player.best)
        } else {
            let result = match self.event {
                0 => format!("PLACE {}", place),
                1 => format!("{:.2} S", time),
                _ => format!("{} PTS", self.player.points),
            };
            format!("{}   /   {} SHORTCUTS   /   {} BEST CHAIN", result, self.player.shortcuts, self.player.best)
        };
        fx.end = Some(won);
    }
    fn step(&mut self, fx: &mut Fx) {
        let t = self.time();
        let c = &self.course;
        if self.event == 0 {
            for (j, b) in self.bots.iter_mut().enumerate() {
                if t < 0.5 + j as f32 * 0.55 {
                    continue;
                }
                let target = [0.56, 0.62, 0.51][j] + 0.065 * (b.next as f32 * 2.7 + j as f32).sin();
                let held = b.rope.is_none_or(|r| r.angle < target);
                b.advance(c, t, held);
            }
        }
        let beat = self.player.advance(c, t, self.held);
        self.frames += 1;
        if self.frames % 4 == 0 {
            self.trail.push(self.player.p);
            if self.trail.len() > 12 {
                self.trail.remove(0);
            }
        }
        if self.event == 1 && self.frames % 12 == 1 {
            self.samples.push([self.player.p.x as i16, self.player.p.y as i16]);
        }
        fx.score = self.player.points;
        match beat {
            Beat::None => {}
            Beat::Catch => fx.cue = Some("coin_bounce"),
            Beat::Finish => self.complete(fx, true),
            Beat::Miss => {
                self.trail.clear();
                fx.cue = Some("bonk");
                self.notice = "MISSED   /   HOLD TO CATCH";
                self.until = t + 0.7;
                if self.player.fall_count >= 3 {
                    self.complete(fx, false);
                }
            }
            Beat::Hit => {
                self.notice = "CLIPPED   /   STREAK LOST";
                self.until = t + 0.6;
                fx.cue = Some("bonk");
            }
            Beat::Release => {
                self.notice = if self.player.v.y > -60. { "EARLY" } else { "LATE" };
                self.until = t + 0.48;
                fx.cue = Some("wall_kick");
            }
            Beat::Perfect | Beat::Shortcut => {
                self.notice = if beat == Beat::Shortcut { "HIGH ROAD   /   +320" } else { "PERFECT" };
                self.until = t + 0.53;
                fx.burst(172, self.player.p.y as i32, GOLD);
                fx.cue = Some(if beat == Beat::Shortcut { "triple_jump" } else { "coin" });
            }
        }
    }
}
impl Play for Skyhook {
    fn restart(&mut self) -> bool {
        *self = Self::run(self.course.site, self.event, std::mem::take(&mut self.book));
        true
    }
    fn cancel(&mut self) {
        self.held = false;
    }
    fn tick(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        if !self.active {
            if let Some(j) = course(i, self.course.site, NAMES.len()) {
                *self = Self::run(j, self.event, std::mem::take(&mut self.book));
                fx.cue = Some("teleport");
                return;
            }
            if let Some(j) = (0..3).find(|&j| i.hit(option(j)) || i.choice == Some(j)) {
                self.event = j;
                fx.cue = Some("coin");
                return;
            }
            if !i.press && !i.held && !i.accept {
                return;
            }
            self.active = true;
            self.player.perk = talent(fx.hero);
        }
        self.held = (!i.lift && (i.point.is_some() || i.press)) || i.held || i.accept;
        self.accum += dt;
        while self.accum >= DT && fx.end.is_none() {
            self.step(fx);
            self.accum -= DT;
        }
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, s: &mut Scene) {
        self.draw(f, fx, s);
    }
}
#[path = "aerie.rs"]
mod aerie;
#[cfg(test)]
#[path = "hook_tests.rs"]
mod tests;
