//! Treasure Dive. Coordinates are in board pixels, positive y goes deeper.
//! Currents, collision and pickups share one clock on both legs of the dive.
use super::{
    art::*,
    scene::{Prop, Scene},
    voyage::*,
    Fx, Input, Play,
};
use crate::experiments::foes::Species;
use bevy::math::{vec2, Vec2};

const SAVE: &str = "treasure_dive_v1";
const NAMES: [&str; 4] = ["SUNLIT REEF", "GALLEON GRAVE", "FROST TEMPLE", "MIDNIGHT RIFT"];
const PERKS: [&str; 6] = ["EXTRA AIR", "LIGHT CARGO", "ONE WARD", "FAST FINS", "EXTRA PEARLS", "LONGER GUARD"];
const GEAR: [&str; 3] = ["TANK", "FINS", "WARD"];
const PITCH: f32 = 300.;
const SURFACE: f32 = 32.;
const LIMIT: f32 = 49.;
const GATES: [&[f32]; 4] = [
    &[290., 405., 235., 315., 390.],
    &[360., 215., 155., 425., 360., 220.],
    &[252., 448., 324., 190., 395., 242., 430.],
    &[380., 175., 415., 250., 462., 196., 305., 400.],
];
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Log {
    pearls: u32,
    gear: [u8; 3],
    best: [u32; 4],
    idols: u8,
    vaults: u8,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Loot {
    Coin,
    Chest,
    Key,
    Air,
    Star,
    Relic,
    Boost,
}
struct Pickup {
    p: Vec2,
    kind: Loot,
    taken: bool,
}
#[derive(Clone, Copy)]
struct Shelf {
    y: f32,
    gap: f32,
    half: f32,
    side: f32,
}
impl Shelf {
    fn passage(&self, x: f32) -> bool {
        (x - self.gap).abs() <= self.half - 12. || (x - self.side).abs() <= 26.
    }
    fn edges(&self) -> [(f32, f32); 3] {
        let mut holes = [(self.gap - self.half, self.gap + self.half), (self.side - 38., self.side + 38.)];
        if self.side < self.gap {
            holes.swap(0, 1);
        }
        [(0., holes[0].0), (holes[0].1, holes[1].0), (holes[1].1, 640.)]
    }
}
struct Patrol {
    home: Vec2,
    range: f32,
    speed: f32,
    phase: f32,
}
impl Patrol {
    fn at(&self, t: f32) -> Vec2 {
        let a = t * self.speed + self.phase;
        self.home + vec2(self.range * a.sin(), 12. * (a * 2.).cos())
    }
}
pub(super) struct Dive {
    book: Log,
    site: usize,
    live: bool,
    origin: Option<(f32, f32)>,
    pos: Vec2,
    vel: Vec2,
    shelves: Vec<Shelf>,
    loot: Vec<Pickup>,
    patrols: Vec<Patrol>,
    mines: Vec<Vec2>,
    time: f32,
    air: f32,
    capacity: f32,
    shield: u8,
    grace: f32,
    boost: f32,
    keys: u8,
    cargo: u32,
    load: f32,
    idol: bool,
    relic: bool,
    deepest: f32,
    distance: f32,
    attack: f32,
    target: f32,
    tilt: f32,
    look: f32,
    notice: &'static str,
    until: f32,
}
impl Dive {
    pub fn new() -> Self {
        Self::site(0, read(SAVE))
    }
    fn site(site: usize, book: Log) -> Self {
        let mut shelves = vec![];
        let mut loot = vec![];
        let mut patrols = vec![];
        let mut mines = vec![];
        let mut put = |kind, x, y| loot.push(Pickup { p: vec2(x, y), kind, taken: false });
        let gates = GATES[site];
        let mut last = 320.;
        for (j, &gap) in gates.iter().enumerate() {
            let y = 250. + j as f32 * PITCH;
            let side = if gap < 320. { 522. } else { 118. };
            let half = 76. - site as f32 * 7.;
            shelves.push(Shelf { gap, y, side, half });
            let middle = (last + gap) * 0.5;
            put(Loot::Coin, middle, y - 140.);
            put(Loot::Coin, gap, y - 46.);
            put(Loot::Coin, gap, y + 54.);
            put(if j == 0 || j == gates.len() - 2 { Loot::Key } else { Loot::Chest }, side, y - 72.);
            put(if j % 2 == 0 { Loot::Air } else { Loot::Boost }, side, y + 61.);
            if j % 2 == 1 {
                put(Loot::Air, gap, y + 93.);
            }
            if j > 0 || site > 0 {
                let range = if site == 0 { 82. } else { 115. + site as f32 * 14. };
                patrols.push(Patrol {
                    home: vec2(middle.clamp(240., 400.), y - 141.),
                    range,
                    speed: 0.83 + site as f32 * 0.16,
                    phase: j as f32 * 1.7,
                });
            }
            let sign = (side - gap).signum();
            mines.push(vec2(gap + sign * (half + 19.), y - 57.));
            if site >= 2 && j % 2 == 1 {
                mines.push(vec2(side - sign * 35., y + 104.));
            }
            last = gap;
        }
        let bottom = gates.len() as f32 * PITCH + 144.;
        put(Loot::Star, 320., bottom);
        put(Loot::Relic, 99., bottom - 5.);
        put(Loot::Air, 438., bottom - 44.);
        put(Loot::Chest, 540., bottom - 28.);
        let capacity = 57. + site as f32 * 9. + book.gear[0] as f32 * 6.;
        let shield = book.gear[2];
        Self {
            book,
            site,
            live: false,
            origin: None,
            pos: vec2(320., 76.),
            vel: Vec2::ZERO,
            shelves,
            loot,
            patrols,
            mines,
            time: 0.,
            air: capacity,
            capacity,
            shield,
            grace: 0.,
            boost: 0.,
            keys: 0,
            cargo: 0,
            load: 0.,
            idol: false,
            relic: false,
            deepest: 0.,
            distance: 0.,
            attack: 0.,
            target: 0.,
            tilt: 0.,
            look: 0.,
            notice: "",
            until: 0.,
        }
    }
    fn bottom(&self) -> f32 {
        GATES[self.site].len() as f32 * PITCH + 144.
    }
    fn camera(&self) -> f32 {
        (self.pos.y - (158. - self.look)).clamp(-74., self.bottom() - 198.)
    }
    fn cost(&self, i: usize) -> u32 {
        [10, 14, 20][i] * (1 + self.book.gear[i] as u32)
    }
    fn say(&mut self, msg: &'static str) {
        self.notice = msg;
        self.until = self.time + 1.25;
    }
    fn current(&self, y: f32) -> f32 {
        if self.site == 0 {
            return 0.;
        }
        let band = ((y - 250.) / PITCH).floor();
        if band < 0. || band >= self.shelves.len() as f32 - 1. || ((y - 250.).rem_euclid(PITCH) - 134.).abs() > 47. {
            return 0.;
        }
        let sign = if band as usize % 2 == 0 { 1. } else { -1. };
        sign * match self.site {
            1 => 23.,
            2 => 34.,
            _ => 48. * (self.time * 1.4).cos(),
        }
    }
    fn hit(&mut self, fx: &mut Fx) {
        if self.grace > 0. {
            return;
        }
        self.grace = if talent(fx.hero) == 5 { 2.7 } else { 1.65 };
        if self.shield > 0 {
            self.shield -= 1;
            self.say("WARD BLOCKED THE HIT");
        } else {
            self.air -= 5.;
            self.say("HIT   /   LOST 5 AIR");
        }
        fx.burst(self.pos.x as i32, (self.pos.y - self.camera()) as i32, ROSE);
    }
    fn collect(&mut self, j: usize, fx: &mut Fx) {
        let item = &mut self.loot[j];
        item.taken = true;
        let kind = item.kind;
        let p = item.p;
        fx.burst(p.x as i32, (p.y - self.camera()) as i32, if kind == Loot::Air { ICE } else { GOLD });
        match kind {
            Loot::Coin => {
                self.cargo += 1;
                self.load += 0.24;
                fx.score += 60;
            }
            Loot::Chest => {
                self.cargo += 5;
                self.load += 3.;
                fx.score += 400;
                self.say("CHEST   /   +5 PEARLS   /   HEAVIER");
                fx.cue = Some("break_box");
            }
            Loot::Key => {
                self.keys += 1;
                self.say(if self.keys == 2 { "HIDDEN VAULT OPEN   /   BOTTOM LEFT" } else { "ONE MORE KEY FOR THE VAULT" });
                fx.cue = Some("teleport");
            }
            Loot::Air => {
                self.air = (self.air + 8.).min(self.capacity);
                self.say("AIR REFILL");
                fx.cue = Some("splash");
            }
            Loot::Boost => {
                self.boost = 4.;
                self.say("JET STREAM   /   SPEED UP");
                fx.cue = Some("triple_jump");
            }
            Loot::Relic => {
                self.relic = true;
                self.cargo += 12;
                self.load += 4.;
                fx.score += 1600;
                self.say("SECRET RELIC   /   +12 PEARLS");
                fx.cue = Some("secret");
            }
            Loot::Star => {
                self.idol = true;
                self.cargo += 10;
                self.load += 4.;
                fx.score += 2200;
                self.distance = 320.;
                self.attack = 5.5;
                self.air = (self.air + 13.).min(self.capacity);
                self.say("GUARDIAN AWAKE   /   SWIM UP");
                fx.cue = Some("star_sound");
            }
        }
    }
    fn finish(&mut self, fx: &mut Fx, ok: bool) {
        if ok {
            if talent(fx.hero) == 4 {
                self.cargo += self.cargo.div_ceil(4);
            }
            self.book.pearls += self.cargo;
            if self.idol {
                self.book.idols |= 1 << self.site;
            }
            if self.relic {
                self.book.vaults |= 1 << self.site;
            }
            fx.score += self.air.max(0.) as u32 * if self.idol { 20 } else { 2 };
            self.book.best[self.site] = self.book.best[self.site].max(fx.score);
            save(SAVE, &self.book);
            fx.summary = format!(
                "{}   /   +{} PEARLS   /   BANK {}",
                if self.idol { "IDOL SAVED" } else { "EARLY RETURN" },
                self.cargo,
                self.book.pearls
            );
        } else {
            fx.score = 0;
            fx.summary = format!("OUT OF AIR   /   {}M   /   LOOT LOST", (self.deepest / 10.) as i32);
        }
        fx.end = Some(ok);
    }
    fn step(&mut self, dt: f32, stick: Vec2, fx: &mut Fx) {
        self.time += dt;
        self.air -= dt;
        self.boost = (self.boost - dt).max(0.);
        self.grace = (self.grace - dt).max(0.);
        let perk = talent(fx.hero);
        let weight = (self.load * if perk == 1 { 0.009 } else { 0.017 }).min(0.34);
        let speed = (105. + self.book.gear[1] as f32 * 7. + if perk == 3 { 9. } else { 0. })
            * (1. - weight)
            * if self.boost > 0. { 1.48 } else { 1. };
        let desired = stick * speed + vec2(self.current(self.pos.y), 0.);
        self.vel = self.vel.lerp(desired, 1. - (-dt * 12.).exp());
        let old = self.pos;
        self.pos += dt * self.vel;
        self.pos.x = self.pos.x.clamp(LIMIT, 640. - LIMIT);
        self.pos.y = self.pos.y.clamp(SURFACE, self.bottom() + 28.);
        // Resolve both axes so sliding against the reef never pins the thumb.
        for shelf in &self.shelves {
            if (self.pos.y - shelf.y).abs() >= 24. || shelf.passage(self.pos.x) {
                continue;
            }
            if (old.y - shelf.y).abs() >= 24. {
                self.pos.y = shelf.y + 24. * (old.y - shelf.y).signum();
                self.vel.y = 0.;
            } else {
                self.pos.x = old.x;
                self.vel.x = 0.;
            }
        }
        if self.keys < 2 && self.pos.y > self.bottom() - 105. && self.pos.x < 178. {
            if old.x >= 178. {
                self.pos.x = 178.;
            } else {
                self.pos.y = self.bottom() - 105.;
            }
            self.say("SEALED VAULT   /   NEED TWO KEYS");
        }
        if self.vel.length() > 10. {
            let target = (self.vel.x / 100.).clamp(-1., 1.);
            self.tilt += (target - self.tilt) * (dt * 8.).min(1.);
        }
        self.look += (self.vel.y * 0.33 - self.look) * (1. - (-dt * 5.).exp());
        self.deepest = self.deepest.max(self.pos.y);
        for j in 0..self.loot.len() {
            let p = &self.loot[j];
            if !p.taken
                && (p.kind != Loot::Relic || self.keys == 2)
                && self.pos.distance(p.p)
                    < match p.kind {
                        Loot::Star => 38.,
                        Loot::Coin => 32.,
                        _ => 25.,
                    }
            {
                self.collect(j, fx);
            }
        }
        if self.mines.iter().any(|&p| p.distance(self.pos) < 25.)
            || self.patrols.iter().any(|e| e.at(self.time).distance(self.pos) < 27.)
        {
            self.hit(fx);
        }
        if self.idol {
            // The pursuer follows depth. Stopping costs the lead, and the
            // marked lane is sampled once, before the guardian surges.
            self.distance = (self.distance - (self.pos.y - old.y) - (41. + 5. * self.site as f32) * dt).min(340.);
            if self.distance < 35. {
                self.hit(fx);
                self.distance = 185.;
            }
            self.attack -= dt;
            if self.attack <= 1.45 && self.target == 0. {
                self.target = self.pos.x;
                fx.cue = Some("bonk");
            }
            if self.attack <= 0. {
                if (self.target - self.pos.x).abs() < 41. + self.site as f32 * 4. {
                    self.hit(fx);
                }
                self.attack = 5.8 - self.site as f32 * 0.45;
                self.target = 0.;
            }
        }
        if self.air <= 0. {
            self.finish(fx, false);
        } else if self.pos.y <= SURFACE && self.cargo > 0 {
            self.finish(fx, true);
        }
    }
}
impl Play for Dive {
    fn restart(&mut self) -> bool {
        *self = Self::site(self.site, self.book.clone());
        true
    }
    fn cancel(&mut self) {
        self.origin = None;
    }
    fn tick(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        if !self.live {
            self.time += dt;
            if let Some(j) = course(i, self.site, NAMES.len()) {
                *self = Self::site(j, self.book.clone());
                fx.cue = Some("teleport");
                return;
            }
            if let Some(j) = (0..3).find(|&j| i.hit(option(j)) || i.choice == Some(j)) {
                let cost = self.cost(j);
                if self.book.gear[j] >= 3 {
                    self.say("FULLY UPGRADED");
                    return;
                }
                if self.book.pearls < cost {
                    self.say("SURFACE WITH LOOT TO EARN PEARLS");
                    fx.cue = Some("bonk");
                    return;
                }
                self.book.pearls -= cost;
                self.book.gear[j] += 1;
                save(SAVE, &self.book);
                *self = Self::site(self.site, self.book.clone());
                fx.cue = Some("star_sound");
                return;
            }
            if !(i.press || i.accept || i.down) {
                return;
            }
            self.live = true;
            self.time = 0.;
            self.until = 0.;
            match talent(fx.hero) {
                0 => {
                    self.capacity += 5.;
                    self.air += 5.;
                }
                2 => self.shield += 1,
                _ => (),
            }
            fx.cue = Some("splash");
        }
        if i.press {
            self.origin = i.origin.or(i.point);
        }
        let stick = if let (Some(a), Some(p)) = (self.origin, i.point) {
            let v = vec2(p.0 - a.0, p.1 - a.1);
            // Slide the center on long drags so reversing is immediate.
            let short = v.clamp_length_max(46.);
            self.origin = Some((p.0 - short.x, p.1 - short.y));
            if short.length() < 3. {
                Vec2::ZERO
            } else {
                short / 46.
            }
        } else if i.point.is_none() {
            vec2((i.right as i32 - i.left as i32) as f32, (i.down as i32 - i.up as i32) as f32).normalize_or_zero()
        } else {
            Vec2::ZERO
        };
        if i.lift {
            self.origin = None;
        }
        let n = (dt * 120.).ceil().max(1.) as usize;
        for _ in 0..n {
            self.step(dt / n as f32, stick, fx);
            if fx.end.is_some() {
                break;
            }
        }
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, s: &mut Scene) {
        self.draw(f, fx, s);
    }
}
#[path = "reef.rs"]
mod reef;
#[cfg(test)]
#[path = "dive_tests.rs"]
mod tests;
