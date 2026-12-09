//! Wing Cap Glide's flight core: engine-free, deterministic and unit-tested (no Bevy, no game data).
//!
//! * [`Flight`]: one-input kinematic flight. Holding pitches the nose up, letting go pitches it down; diving trades height
//!   for speed and climbing spends it, and a slow climb loses lift, so a long climb needs a dive first.
//! * [`Course`]: the endless, seeded course. Each segment carries a *band*: a wandering flyable corridor (centre and
//!   half height per control point, linear between them) whose climbs and dives stay within what the flight can follow.
//!   Every hazard is sized and placed so that it stays at least [`R`] + [`PAD`] clear of the band at every moment, so the
//!   band is always a way through. The ground, the cave ceilings and the hazards are all functions of the course alone
//!   (moving hazards move with the player's distance, not the clock), which keeps the run deterministic and testable.
//! * [`Score`], [`MissionBook`]: distance plus coin points, ring chains for a multiplier, three saved missions.
//! * [`GlideRun`]: a whole run (hearts, invulnerability after a hit, pickups, rings, events for the view) and
//!   [`bot_hold`], a look-ahead autopilot used by the tests and the `JUMPMAN_GLIDE_AUTO` screenshot hook.
//!
//! Coordinates: `s` is the distance flown along the course (SM64 units, 100 per metre), `y` the altitude above the
//! course's base level. The view maps them onto a gently curving path ([`path_z`]).
use serde_json::{json, Value};
use std::collections::HashSet;

/// Mario's flight hitbox: a circle of this radius in the (s, y) plane.
pub const R: f64 = 55.0;
/// Extra clearance every hazard keeps from the band on top of [`R`].
pub const PAD: f64 = 40.0;
/// The sky's soft ceiling: the flight cannot climb above it (no damage).
pub const TOP: f64 = 3200.0;
/// Where the band may go: its bottom never below `LO_MIN`, its top never above `HI_MAX`.
pub const LO_MIN: f64 = 420.0;
pub const HI_MAX: f64 = TOP - 160.0;
/// The ground stays at least this far under the band.
pub const CLEAR: f64 = 150.0;
/// Hearts per run, and ticks of invulnerability after a hit.
pub const HEARTS: u32 = 3;
pub const INVULN: u32 = 48;
/// The run starts here (a short open stretch lies behind it for the camera).
pub const START_S: f64 = 1200.0;
pub const START_Y: f64 = 1500.0;
/// Band slopes the flight can always follow (altitude per unit of distance).
pub const RISE: f64 = 0.17;
pub const FALL: f64 = 0.42;

// Hazard sizes (SM64 units).
pub const THWOMP_HW: f64 = 157.0;
pub const THWOMP_H: f64 = 330.0;
/// A thwomp starts falling when the player is `THWOMP_TRIG` short of it and lands when `THWOMP_LAND` short; it rises
/// again once the player is `THWOMP_RISE` past it.
pub const THWOMP_TRIG: f64 = 1500.0;
pub const THWOMP_LAND: f64 = 420.0;
pub const THWOMP_RISE: f64 = 420.0;
pub const PEDESTAL_HW: f64 = 130.0;
pub const BILL_R: f64 = 120.0;
/// A bullet bill flies back along the course at this fraction of the player's speed.
pub const BILL_RATE: f64 = 0.7;
/// The muzzle sits this far in front of (towards the player from) the cannon's centre.
pub const MUZZLE: f64 = 150.0;
pub const CANNON_H: f64 = 190.0;
pub const BOMB_R: f64 = 80.0;
pub const BALLOON_R: f64 = 105.0;
pub const BALLOON_UP: f64 = 210.0;
pub const CHOMP_R: f64 = 140.0;
pub const POST_HW: f64 = 60.0;
/// Pickups: how close the centre must come.
pub const COIN_REACH: f64 = R + 60.0;
pub const HEART_REACH: f64 = R + 80.0;

/// A small, fast, seedable generator (mulberry32).
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut x = seed.wrapping_mul(0x9e3779b97f4a7c15) ^ stream.wrapping_mul(0xbf58476d1ce4e5b9);
        x ^= x >> 31;
        Self((x as u32) ^ ((x >> 32) as u32) | 1)
    }
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }
}

/// Cruise speed (units per 30 Hz tick) at distance `s`: it rises with the run, quickly at first, then less and less.
pub fn cruise_at(s: f64) -> f64 {
    let m = (s - START_S).max(0.0) / 100.0;
    40.0 + 30.0 * (1.0 - (-m / 2200.0).exp())
}

/// How hard the course is at distance `s`, 0 to 1 (about three kilometres to the top).
pub fn difficulty_at(s: f64) -> f64 {
    ((s - START_S) / 300000.0).clamp(0.0, 1.0)
}

/// The path's sideways curve (view only): a slow double sine, so the camera banks gently through it.
pub fn path_z(s: f64) -> f64 {
    1500.0 * (s / 11000.0).sin() + 600.0 * (s / 4300.0 + 1.3).sin()
}

/// The path's heading change per unit of distance (dz/ds).
pub fn path_slope(s: f64) -> f64 {
    1500.0 / 11000.0 * (s / 11000.0).cos() + 600.0 / 4300.0 * (s / 4300.0 + 1.3).cos()
}

/// Flight model constants.
pub const CLIMB: f64 = 0.56;
pub const DIVE: f64 = 0.72;
const PITCH_EASE: f64 = 0.17;
const PITCH_RATE: f64 = 0.075;
const GRAVITY: f64 = 1.45;
const RECOVER: f64 = 0.03;
/// Speed limits as fractions of the cruise speed.
pub const MIN_SPEED: f64 = 0.62;
pub const MAX_SPEED: f64 = 1.75;

/// The glider: distance, altitude, airspeed and pitch (radians, nose up positive).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub s: f64,
    pub y: f64,
    pub speed: f64,
    pub pitch: f64,
}

impl Flight {
    pub fn new(s: f64, y: f64) -> Self {
        Self { s, y, speed: cruise_at(s), pitch: 0.0 }
    }
    /// How much of the full climb angle the wings give at this speed (a slow glider climbs shallowly).
    pub fn lift(&self, cruise: f64) -> f64 {
        0.4 + 0.6 * ((self.speed / cruise - MIN_SPEED) / (1.0 - MIN_SPEED)).clamp(0.0, 1.0)
    }
    /// One 30 Hz tick.
    pub fn step(&mut self, hold: bool, cruise: f64) {
        let target = if hold { CLIMB * self.lift(cruise) } else { -DIVE };
        self.pitch += ((target - self.pitch) * PITCH_EASE).clamp(-PITCH_RATE, PITCH_RATE);
        self.speed += -GRAVITY * self.pitch.sin() + (cruise - self.speed) * RECOVER;
        self.speed = self.speed.clamp(MIN_SPEED * cruise, MAX_SPEED * cruise);
        self.s += self.speed * self.pitch.cos();
        self.y += self.speed * self.pitch.sin();
        if self.y > TOP - R {
            self.y = TOP - R;
            if self.pitch > 0.0 {
                self.pitch *= 0.5;
            }
        }
    }
    pub fn vy(&self) -> f64 {
        self.speed * self.pitch.sin()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Zone {
    Battlefield,
    Fortress,
    Skyway,
    Cavern,
}

impl Zone {
    pub const CYCLE: [Zone; 4] = [Zone::Battlefield, Zone::Fortress, Zone::Skyway, Zone::Cavern];
    pub fn name(self) -> &'static str {
        match self {
            Zone::Battlefield => "Battlefield Hills",
            Zone::Fortress => "Fortress Towers",
            Zone::Skyway => "Sky Islands",
            Zone::Cavern => "Deep Cavern",
        }
    }
}

/// The mountainside over a cave mouth slopes down to the roof over this distance.
pub const FUNNEL: f64 = 2400.0;

/// Segments per zone.
pub const ZONE_LEN: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Open,
    Chomps,
    Balloons,
    Cannons,
    Towers,
    Thwomps,
    Islands,
    Cave,
}

/// Zone and kind of segment `index`.
pub fn plan(index: usize) -> (Zone, Kind) {
    use Kind::*;
    let zone = Zone::CYCLE[(index / ZONE_LEN) % Zone::CYCLE.len()];
    let slot = index % ZONE_LEN;
    let kinds = match zone {
        Zone::Battlefield => [Open, Chomps, Balloons, Open, Cannons],
        Zone::Fortress => [Open, Towers, Thwomps, Open, Cannons],
        Zone::Skyway => [Open, Islands, Balloons, Open, Cannons],
        Zone::Cavern => [Cave, Cave, Cave, Cave, Open],
    };
    (zone, kinds[slot])
}

/// One band control point: distance, centre altitude and half height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandPt {
    pub s: f64,
    pub c: f64,
    pub h: f64,
    /// Cave segments: the ceiling's clearance over the band top here.
    pub roof: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hazard {
    /// A Whomp's Fortress style tower from the ground (`base`, sunk a little) up to `top`; `cannon` puts a cannon on it.
    Tower { s: f64, hw: f64, base: f64, top: f64, cannon: bool },
    /// A floating block: a grassy sky island, or a fortress block hanging over a tower gate. `tree` grows one on top
    /// (counted in `top`).
    Island { s: f64, hw: f64, bottom: f64, top: f64, tree: bool, cannon: bool, stone: bool },
    /// A thwomp waiting at `rest` (its bottom) that slams down onto its pedestal (top `land`, from the ground `base`).
    Thwomp { s: f64, rest: f64, land: f64, base: f64 },
    /// A bullet bill fired from the cannon at `cannon_s` when the player reaches `trig`; it flies at altitude `y` and
    /// meets the player at `meet`.
    Bill { cannon_s: f64, y: f64, trig: f64, meet: f64 },
    /// A bob-omb hanging under a balloon.
    Bobomb { s: f64, y: f64 },
    /// A chain chomp on a post (from `ground` to `post_top`) that lunges up by `lunge` as the player passes.
    Chomp { s: f64, ground: f64, post_top: f64, lunge: f64 },
}

/// A solid at one moment, in the (s, y) plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Box { s0: f64, s1: f64, y0: f64, y1: f64 },
    Circle { s: f64, y: f64, r: f64 },
}

impl Shape {
    /// Whether a circle of radius `r` at (s, y) touches it.
    pub fn touches(&self, s: f64, y: f64, r: f64) -> bool {
        match *self {
            Shape::Box { s0, s1, y0, y1 } => {
                let ds = s - s.clamp(s0, s1);
                let dy = y - y.clamp(y0, y1);
                ds * ds + dy * dy < r * r
            }
            Shape::Circle { s: cs, y: cy, r: cr } => (s - cs).powi(2) + (y - cy).powi(2) < (r + cr).powi(2),
        }
    }
}

/// A thwomp's bottom when the player is at `sp`.
pub fn thwomp_bottom(s: f64, rest: f64, land: f64, sp: f64) -> f64 {
    let d = s - sp;
    if d > THWOMP_TRIG {
        rest
    } else if d > THWOMP_LAND {
        let t = (THWOMP_TRIG - d) / (THWOMP_TRIG - THWOMP_LAND);
        rest + (land - rest) * t * t
    } else if d > -THWOMP_RISE {
        land
    } else {
        let t = ((-d - THWOMP_RISE) / 1800.0).min(1.0);
        land + (rest - land) * t
    }
}

/// A bullet bill's distance along the course when the player is at `sp` (`None` before it is fired).
pub fn bill_s(cannon_s: f64, trig: f64, sp: f64) -> Option<f64> {
    (sp >= trig).then(|| cannon_s - MUZZLE - (sp - trig) * BILL_RATE)
}

/// A chomp's lunge height when the player is at `sp`.
pub fn chomp_lift(s: f64, lunge: f64, sp: f64) -> f64 {
    let d = s - sp;
    if (-300.0..900.0).contains(&d) {
        lunge * (std::f64::consts::PI * (900.0 - d) / 1200.0).sin().max(0.0)
    } else {
        0.0
    }
}

impl Hazard {
    pub fn s(&self) -> f64 {
        match *self {
            Hazard::Tower { s, .. } | Hazard::Island { s, .. } | Hazard::Thwomp { s, .. } | Hazard::Bobomb { s, .. } | Hazard::Chomp { s, .. } => s,
            Hazard::Bill { meet, .. } => meet,
        }
    }
    /// Its solids when the player is at `sp`.
    pub fn shapes(&self, sp: f64) -> Vec<Shape> {
        match *self {
            Hazard::Tower { s, hw, base, top, cannon } => {
                let mut v = vec![Shape::Box { s0: s - hw, s1: s + hw, y0: base, y1: top }];
                if cannon {
                    v.push(Shape::Box { s0: s - 110.0, s1: s + 110.0, y0: top, y1: top + CANNON_H });
                }
                v
            }
            Hazard::Island { s, hw, bottom, top, cannon, .. } => {
                let mut v = vec![Shape::Box { s0: s - hw, s1: s + hw, y0: bottom, y1: top }];
                if cannon {
                    v.push(Shape::Box { s0: s - 110.0, s1: s + 110.0, y0: top, y1: top + CANNON_H });
                }
                v
            }
            Hazard::Thwomp { s, rest, land, base } => {
                let b = thwomp_bottom(s, rest, land, sp);
                let mut v = vec![Shape::Box { s0: s - THWOMP_HW, s1: s + THWOMP_HW, y0: b, y1: b + THWOMP_H }];
                if land > base + 1.0 {
                    v.push(Shape::Box { s0: s - PEDESTAL_HW, s1: s + PEDESTAL_HW, y0: base, y1: land });
                }
                v
            }
            Hazard::Bill { cannon_s, y, trig, .. } => bill_s(cannon_s, trig, sp).map(|b| vec![Shape::Circle { s: b, y, r: BILL_R }]).unwrap_or_default(),
            Hazard::Bobomb { s, y } => vec![Shape::Circle { s, y, r: BOMB_R }, Shape::Circle { s, y: y + BALLOON_UP, r: BALLOON_R }],
            Hazard::Chomp { s, ground, post_top, lunge } => vec![
                Shape::Box { s0: s - POST_HW, s1: s + POST_HW, y0: ground - 100.0, y1: post_top },
                Shape::Circle { s, y: post_top + CHOMP_R + 20.0 + chomp_lift(s, lunge, sp), r: CHOMP_R },
            ],
        }
    }
    /// Which part of the run it hurts as (for the view's reaction).
    pub fn hit_kind(&self) -> HitKind {
        match self {
            Hazard::Tower { .. } | Hazard::Island { .. } => HitKind::Wall,
            Hazard::Thwomp { .. } => HitKind::Thwomp,
            Hazard::Bill { .. } => HitKind::Bill,
            Hazard::Bobomb { .. } => HitKind::Bobomb,
            Hazard::Chomp { .. } => HitKind::Chomp,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Coin,
    Red,
    Heart,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    pub s: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub s: f64,
    pub y: f64,
    pub r: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub index: usize,
    pub zone: Zone,
    pub prev_zone: Zone,
    pub kind: Kind,
    pub start: f64,
    pub end: f64,
    pub band: Vec<BandPt>,
    /// Cave segments: the ceiling starts here (the cave mouth).
    pub cave_from: Option<f64>,
    pub hazards: Vec<Hazard>,
    pub items: Vec<Item>,
    pub rings: Vec<Ring>,
    /// Phase of this course's rolling hills.
    pub phase: f64,
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The ground's own shape in a zone (before it is kept under the band).
fn ground_raw(zone: Zone, s: f64, phase: f64) -> f64 {
    match zone {
        Zone::Battlefield | Zone::Cavern => 110.0 + 160.0 * (s / 2100.0 + phase).sin() + 80.0 * (s / 830.0 + 2.0 * phase).sin(),
        Zone::Fortress => 30.0 + 50.0 * (s / 1500.0 + phase).sin(),
        // A sea of cloud far below.
        Zone::Skyway => -900.0,
    }
}

impl Segment {
    /// Band centre and half height at `s` (clamped to the segment).
    pub fn band_at(&self, s: f64) -> (f64, f64) {
        let b = &self.band;
        if s <= b[0].s {
            return (b[0].c, b[0].h);
        }
        for w in b.windows(2) {
            if s <= w[1].s {
                let t = (s - w[0].s) / (w[1].s - w[0].s).max(1e-9);
                return (lerp(w[0].c, w[1].c, t), lerp(w[0].h, w[1].h, t));
            }
        }
        let l = b[b.len() - 1];
        (l.c, l.h)
    }
    /// The band's bottom and top at `s`.
    pub fn lo_hi(&self, s: f64) -> (f64, f64) {
        let (c, h) = self.band_at(s);
        (c - h, c + h)
    }
    /// The lowest band bottom and the highest band top over `[s0, s1]` (the band is linear between control points).
    pub fn range(&self, s0: f64, s1: f64) -> (f64, f64) {
        let (mut lo, mut hi) = self.lo_hi(s0);
        let (l1, h1) = self.lo_hi(s1);
        lo = lo.min(l1);
        hi = hi.max(h1);
        for p in self.band.iter().filter(|p| p.s > s0 && p.s < s1) {
            lo = lo.min(p.c - p.h);
            hi = hi.max(p.c + p.h);
        }
        (lo, hi)
    }
    /// The ground at `s`.
    pub fn ground_at(&self, s: f64) -> f64 {
        let (lo, _) = self.lo_hi(s);
        let own = if self.zone == Zone::Cavern { lo - CLEAR } else { ground_raw(self.zone, s, self.phase) };
        let raw = if self.prev_zone != self.zone && s < self.start + 1500.0 {
            let before = if self.prev_zone == Zone::Cavern { lo - CLEAR } else { ground_raw(self.prev_zone, s, self.phase) };
            lerp(before, own, smooth((s - self.start) / 1500.0))
        } else {
            own
        };
        raw.min(lo - CLEAR)
    }
    /// The lowest ground over `[s0, s1]` (sampled).
    pub fn ground_min(&self, s0: f64, s1: f64) -> f64 {
        let n = ((s1 - s0) / 40.0).ceil().max(1.0) as usize;
        (0..=n).map(|i| self.ground_at(s0 + (s1 - s0) * i as f64 / n as f64)).fold(f64::INFINITY, f64::min)
    }
    pub fn ground_max(&self, s0: f64, s1: f64) -> f64 {
        let n = ((s1 - s0) / 40.0).ceil().max(1.0) as usize;
        (0..=n).map(|i| self.ground_at(s0 + (s1 - s0) * i as f64 / n as f64)).fold(f64::NEG_INFINITY, f64::max)
    }
    /// The cave ceiling at `s`, if any.
    pub fn ceil_at(&self, s: f64) -> Option<f64> {
        let from = self.cave_from?;
        if s < from {
            return None;
        }
        let b = &self.band;
        let mut roof = b[b.len() - 1].roof;
        for w in b.windows(2) {
            if s <= w[1].s {
                let t = ((s - w[0].s) / (w[1].s - w[0].s).max(1e-9)).clamp(0.0, 1.0);
                roof = lerp(w[0].roof, w[1].roof, t);
                break;
            }
        }
        let (_, hi) = self.lo_hi(s);
        Some(hi + roof)
    }
}

/// The band's target half height for a kind at a difficulty.
fn half_height(kind: Kind, d: f64) -> f64 {
    match kind {
        Kind::Open => lerp(440.0, 360.0, d),
        Kind::Cave => lerp(340.0, 285.0, d),
        _ => lerp(390.0, 290.0, d),
    }
}

/// The lowest the band's bottom goes in a kind of segment (room under it for posts, pedestals, towers and cannons).
fn band_floor(kind: Kind) -> f64 {
    match kind {
        Kind::Chomps => 950.0,
        Kind::Thwomps => 820.0,
        Kind::Towers | Kind::Cannons => 700.0,
        Kind::Balloons => 560.0,
        Kind::Open | Kind::Islands | Kind::Cave => LO_MIN,
    }
}

/// Build segment `index` from the end of the previous one.
fn generate(seed: u64, index: usize, start: f64, from: BandPt, prev_zone: Zone) -> Segment {
    let (zone, kind) = plan(index);
    let mut r = Rng::new(seed, index as u64 + 1);
    let d = difficulty_at(start);
    let k = cruise_at(start) / 40.0;
    let length = if index == 0 { START_S + 3600.0 } else { (3400.0 + r.range(0.0, 1200.0)) * k };
    let step = 600.0 * k;
    let n = (length / step).round().max(3.0) as usize;
    let step = length / n as f64;
    let target_h = half_height(kind, d);
    let cave = kind == Kind::Cave;
    let mut band = vec![BandPt { roof: if cave { r.range(110.0, 240.0) } else { 0.0 }, ..from }];
    let mut cave_from = None;
    for j in 1..=n {
        let p = band[j - 1];
        let s = start + step * j as f64;
        let h = p.h + (target_h - p.h).clamp(-35.0, 35.0);
        // Hazards that stand on the ground need the band high enough over it to fit under; the band starts climbing for
        // the next segment's in this one's second half.
        let floor = if 2 * j > n { band_floor(kind).max(band_floor(plan(index + 1).1)) } else { band_floor(kind) };
        let (lo_c, hi_c) = (floor + h, if cave { (1500.0 - h).max(LO_MIN + h) } else { HI_MAX - h });
        let mut c = if index == 0 && s < START_S + 1800.0 { START_Y } else { p.c + r.range(-1.0, 1.0) * step * 0.4 };
        // A pull back towards the middle of the sky keeps the band from hugging the top or the ground for long.
        if !cave {
            c += (1500.0 - c) * 0.12;
        }
        c = c.clamp(lo_c, hi_c);
        c = c.clamp(p.c - FALL * step, p.c + RISE * step);
        band.push(BandPt { s, c, h, roof: if cave { r.range(110.0, 240.0) } else { 0.0 } });
        if cave && cave_from.is_none() && c + h <= 1500.0 + 1.0 {
            cave_from = Some(if j == 1 && p.c + p.h <= 1501.0 { start } else { s });
        }
    }
    if cave && band[0].c + band[0].h <= 1501.0 && prev_zone == Zone::Cavern {
        cave_from = Some(start);
    }
    let mut seg = Segment { index, zone, prev_zone, kind, start, end: start + length, band, cave_from, hazards: vec![], items: vec![], rings: vec![], phase: (seed % 1000) as f64 * 0.37 };
    place_hazards(&mut seg, &mut r, k, d);
    place_pickups(&mut seg, &mut r, k);
    seg
}

/// Clearance a hazard keeps from the band.
const KEEP: f64 = R + PAD;

fn place_hazards(seg: &mut Segment, r: &mut Rng, k: f64, d: f64) {
    let (a, b) = (seg.start + 500.0 * k, seg.end - 400.0 * k);
    if b <= a {
        return;
    }
    let mut out = vec![];
    match seg.kind {
        Kind::Open | Kind::Cave => {}
        Kind::Chomps => {
            let n = 2 + (r.chance(0.4 + 0.4 * d)) as usize;
            for i in 0..n {
                let s = lerp(a, b, (i as f64 + r.range(0.25, 0.75)) / n as f64);
                let (lo, _) = seg.range(s - CHOMP_R - 60.0, s + CHOMP_R + 60.0);
                let ground = seg.ground_min(s - POST_HW, s + POST_HW);
                let post_top = ground + r.range(180.0, 320.0);
                let room = lo - KEEP - CHOMP_R * 2.0 - 20.0 - post_top;
                if room < 60.0 {
                    continue;
                }
                out.push(Hazard::Chomp { s, ground, post_top, lunge: (room - 20.0).min(700.0) });
            }
            // A bob-omb balloon or two above the chomps keeps the sky from being free.
            balloons(seg, r, a, b, 1, true, &mut out);
        }
        Kind::Balloons => {
            let n = 4 + (r.chance(0.3 + 0.6 * d)) as usize + (d > 0.5) as usize;
            balloons(seg, r, a, b, n, false, &mut out);
        }
        Kind::Cannons => {
            let n = 2 + (d > 0.4) as usize;
            let sky = seg.zone == Zone::Skyway;
            for i in 0..n {
                let cannon_s = lerp(a + 2200.0 * k, b + 300.0 * k, (i as f64 + r.range(0.5, 0.9)) / n as f64).min(seg.end - 250.0);
                let meet = cannon_s - r.range(1700.0, 2300.0) * k;
                if meet < seg.start + 250.0 {
                    continue;
                }
                let trig = meet - (cannon_s - MUZZLE - meet) / BILL_RATE;
                let near_c = seg.range(cannon_s - 290.0, cannon_s + 290.0);
                let near_m = seg.range(meet - 260.0, meet + 260.0);
                let above = sky || r.chance(0.3);
                if above {
                    // From a cannon on a floating island over the band.
                    // The island (260 thick, the muzzle 110 over its deck) clears the band, and so does the bill where it
                    // meets the player.
                    let y = (near_c.1 + KEEP + 370.0).max(near_m.1 + KEEP + BILL_R + 20.0);
                    let top = y - 110.0;
                    if y + BILL_R > TOP + 300.0 {
                        continue;
                    }
                    out.push(Hazard::Island { s: cannon_s, hw: 260.0, bottom: top - 260.0, top, tree: false, cannon: true, stone: !sky });
                    out.push(Hazard::Bill { cannon_s, y, trig, meet });
                } else {
                    let y = near_c.0.min(near_m.0) - KEEP - BILL_R - 20.0;
                    let top = y - 110.0;
                    let ground = seg.ground_min(cannon_s - 220.0, cannon_s + 220.0);
                    if top < ground + 60.0 {
                        continue;
                    }
                    out.push(Hazard::Tower { s: cannon_s, hw: 200.0, base: ground - 200.0, top, cannon: true });
                    out.push(Hazard::Bill { cannon_s, y, trig, meet });
                }
            }
            balloons(seg, r, a, b, 1 + (d > 0.3) as usize, false, &mut out);
        }
        Kind::Towers => {
            let n = 3 + (r.chance(0.3 + 0.5 * d)) as usize;
            for i in 0..n {
                let s = lerp(a, b, (i as f64 + r.range(0.3, 0.7)) / n as f64);
                let hw = r.range(180.0, 320.0);
                let (lo, hi) = seg.range(s - hw, s + hw);
                let ground = seg.ground_min(s - hw, s + hw);
                let top = lo - KEEP;
                if top > ground + 250.0 {
                    out.push(Hazard::Tower { s, hw, base: ground - 200.0, top, cannon: false });
                }
                // A fortress block hangs over each gate, up into the clouds: the way through is between them.
                let bottom = hi + KEEP;
                if bottom < TOP + 200.0 {
                    out.push(Hazard::Island { s, hw: hw + 40.0, bottom, top: TOP + 700.0, tree: false, cannon: false, stone: true });
                }
            }
        }
        Kind::Thwomps => {
            let n = 2 + (r.chance(0.4 + 0.5 * d)) as usize;
            for i in 0..n {
                let s = lerp(a + 600.0, b, (i as f64 + r.range(0.3, 0.7)) / n as f64);
                let (lo, hi) = seg.range(s - THWOMP_HW, s + THWOMP_HW);
                let ground = seg.ground_min(s - PEDESTAL_HW, s + PEDESTAL_HW);
                let land = lo - KEEP - THWOMP_H;
                if land < ground + 20.0 {
                    continue;
                }
                // It waits up out of the way: over the band, or well over its pedestal when the band is low.
                let rest = (hi + KEEP).max(land + 1000.0).min(TOP + 200.0);
                if rest < hi + KEEP {
                    continue;
                }
                out.push(Hazard::Thwomp { s, rest, land, base: ground - 200.0 });
            }
            // A tower gate between the thwomps.
            let s = lerp(a, b, 0.5);
            let (lo, hi) = seg.range(s - 220.0, s + 220.0);
            if !out.iter().any(|h| (h.s() - s).abs() < 700.0) {
                let ground = seg.ground_min(s - 220.0, s + 220.0);
                if lo - KEEP > ground + 250.0 {
                    out.push(Hazard::Tower { s, hw: 220.0, base: ground - 200.0, top: lo - KEEP, cannon: false });
                }
                if hi + KEEP < TOP {
                    out.push(Hazard::Island { s, hw: 260.0, bottom: hi + KEEP, top: TOP + 700.0, tree: false, cannon: false, stone: true });
                }
            }
        }
        Kind::Islands => {
            let n = 4 + (r.chance(0.5)) as usize;
            for i in 0..n {
                let s = lerp(a, b, (i as f64 + r.range(0.2, 0.8)) / n as f64);
                let hw = r.range(260.0, 520.0);
                let (lo, hi) = seg.range(s - hw, s + hw);
                let above = r.chance(0.5);
                if above {
                    let bottom = hi + KEEP;
                    let top = bottom + r.range(260.0, 500.0);
                    if top < TOP + 600.0 {
                        let tree = r.chance(0.6);
                        out.push(Hazard::Island { s, hw, bottom, top: top + if tree { 380.0 } else { 0.0 }, tree, cannon: false, stone: false });
                    }
                } else {
                    let tree = r.chance(0.5);
                    let top = lo - KEEP;
                    let thick = r.range(260.0, 420.0);
                    let deck = top - if tree { 380.0 } else { 0.0 };
                    if deck - thick > seg.ground_max(s - hw, s + hw) + 200.0 {
                        out.push(Hazard::Island { s, hw, bottom: deck - thick, top, tree, cannon: false, stone: false });
                    }
                }
            }
        }
    }
    seg.hazards = out;
}

/// Bob-ombs under balloons, over or under the band where there is room (`over_only`: only over it).
fn balloons(seg: &Segment, r: &mut Rng, a: f64, b: f64, n: usize, over_only: bool, out: &mut Vec<Hazard>) {
    for i in 0..n {
        let s = lerp(a, b, (i as f64 + r.range(0.15, 0.85)) / n as f64);
        let (lo, hi) = seg.range(s - BALLOON_R - 20.0, s + BALLOON_R + 20.0);
        let ground = seg.ground_max(s - 120.0, s + 120.0);
        let over = over_only || r.chance(0.5);
        let y = if over { hi + KEEP + BOMB_R + r.range(0.0, 260.0) } else { lo - KEEP - BALLOON_UP - BALLOON_R - r.range(0.0, 260.0) };
        if over && y + BALLOON_UP > TOP + 300.0 {
            continue;
        }
        if !over && y - BOMB_R < ground + 120.0 {
            continue;
        }
        out.push(Hazard::Bobomb { s, y });
    }
}

fn place_pickups(seg: &mut Segment, r: &mut Rng, k: f64) {
    let mut items = vec![];
    let mut rings = vec![];
    let (a, b) = (seg.start + 300.0 * k, seg.end - 200.0 * k);
    let ring_at = |seg: &Segment, s: f64| {
        let (c, h) = seg.band_at(s);
        Ring { s, y: c, r: (h - 40.0).min(230.0) }
    };
    match seg.kind {
        Kind::Open => {
            // A chain of rings, with coin trails threading between them.
            let n = 5;
            let from = lerp(a, b, r.range(0.05, 0.2));
            let gap = 560.0 * k;
            for i in 0..n {
                let s = from + gap * i as f64;
                if s < b {
                    rings.push(ring_at(seg, s));
                }
            }
            trail(seg, r, from + gap * n as f64, b, 9, &mut items, k);
            if seg.index > 0 {
                let s = r.range(a, b);
                let (c, h) = seg.band_at(s);
                let side = if r.chance(0.5) { 1.0 } else { -1.0 };
                items.push(Item { kind: ItemKind::Red, s, y: c + side * (h - R - 30.0) * 0.8 });
            }
            if seg.index % 8 == 7 {
                let s = lerp(a, b, 0.9);
                items.push(Item { kind: ItemKind::Heart, s, y: seg.band_at(s).0 });
            }
        }
        _ => {
            // Coins lead the way through the hazards; a ring or two marks the tightest spots.
            let n = 3 + (r.next() * 2.0) as usize;
            for i in 0..n {
                let s0 = lerp(a, b, i as f64 / n as f64);
                let s1 = lerp(a, b, (i as f64 + 0.6) / n as f64);
                trail(seg, r, s0, s1, 6, &mut items, k);
            }
            for h in seg.hazards.clone() {
                if matches!(h, Hazard::Tower { cannon: false, .. } | Hazard::Thwomp { .. }) && r.chance(0.6) {
                    let s = h.s();
                    if !rings.iter().any(|q: &Ring| (q.s - s).abs() < 400.0) {
                        rings.push(ring_at(seg, s));
                    }
                }
            }
            if seg.kind == Kind::Cave && r.chance(0.5) {
                let s = r.range(a, b);
                let (c, h) = seg.band_at(s);
                items.push(Item { kind: ItemKind::Red, s, y: c - (h - R - 30.0) * 0.8 });
            }
        }
    }
    rings.sort_by(|a, b| a.s.total_cmp(&b.s));
    seg.items = items;
    seg.rings = rings;
}

/// A trail of coins along the band from `s0` towards `s1`, weaving inside it.
fn trail(seg: &Segment, r: &mut Rng, s0: f64, s1: f64, n: usize, out: &mut Vec<Item>, k: f64) {
    let gap = 150.0 * k;
    let phase = r.range(0.0, 6.28);
    let amp = r.range(0.0, 0.5);
    for i in 0..n {
        let s = s0 + gap * i as f64;
        if s > s1 {
            break;
        }
        let (c, h) = seg.band_at(s);
        let off = (h - R - 40.0).max(0.0) * amp * (phase + i as f64 * 0.6).sin();
        out.push(Item { kind: ItemKind::Coin, s, y: c + off });
    }
}

/// The endless course: segments generated in order and kept (the view streams them in and out by distance).
#[derive(Clone, Debug)]
pub struct Course {
    pub seed: u64,
    pub segs: Vec<Segment>,
}

impl Course {
    pub fn new(seed: u64) -> Self {
        let first = generate(seed, 0, 0.0, BandPt { s: 0.0, c: START_Y, h: half_height(Kind::Open, 0.0), roof: 0.0 }, Zone::Battlefield);
        Self { seed, segs: vec![first] }
    }
    /// Make sure segments exist out to `s`.
    pub fn ensure(&mut self, s: f64) {
        while self.segs.last().is_some_and(|l| l.end < s) {
            let l = self.segs.last().unwrap();
            let next = generate(self.seed, l.index + 1, l.end, *l.band.last().unwrap(), l.zone);
            self.segs.push(next);
        }
    }
    /// Segment `i` (generated on demand).
    pub fn segment(&mut self, i: usize) -> &Segment {
        while self.segs.len() <= i {
            let end = self.segs.last().unwrap().end;
            self.ensure(end + 1.0);
        }
        &self.segs[i]
    }
    /// The segment under `s` (the last one past the end).
    pub fn at(&self, s: f64) -> &Segment {
        let i = self.segs.partition_point(|g| g.end < s);
        &self.segs[i.min(self.segs.len() - 1)]
    }
    pub fn band_at(&self, s: f64) -> (f64, f64) {
        self.at(s).band_at(s)
    }
    pub fn ground(&self, s: f64) -> f64 {
        self.at(s).ground_at(s)
    }
    /// The cave roof at `s`: inside a cave, and on the mountainside that funnels down to a cave mouth.
    pub fn ceil(&self, s: f64) -> Option<f64> {
        let g = self.at(s);
        if let Some(c) = g.ceil_at(s) {
            return Some(c);
        }
        let (_, hi) = g.lo_hi(s);
        self.around(s, s + FUNNEL).find_map(|m| {
            let f = m.cave_from?;
            let roof = m.ceil_at(f)? - m.lo_hi(f).1;
            (s < f && s >= f - FUNNEL).then(|| lerp(TOP + 600.0, hi + roof, smooth((s - (f - FUNNEL)) / FUNNEL)))
        })
    }
    /// The segments that overlap `[s0, s1]`.
    pub fn around(&self, s0: f64, s1: f64) -> impl Iterator<Item = &Segment> {
        self.segs.iter().filter(move |g| g.end >= s0 && g.start <= s1)
    }
    /// What a circle of radius `r` at (s, y) touches at this moment (the player at `s`): ground, ceiling or a hazard.
    pub fn contact(&self, s: f64, y: f64, r: f64) -> Option<(HitKind, usize, usize)> {
        let g = self.at(s);
        if y - r < g.ground_at(s) {
            return Some((HitKind::Ground, g.index, usize::MAX));
        }
        if self.ceil(s).is_some_and(|c| y + r > c) {
            return Some((HitKind::Ceiling, g.index, usize::MAX));
        }
        for seg in self.around(s - 3000.0, s + 3000.0) {
            for (i, h) in seg.hazards.iter().enumerate() {
                if (h.s() - s).abs() > 3500.0 && !matches!(h, Hazard::Bill { .. }) {
                    continue;
                }
                if h.shapes(s).iter().any(|sh| sh.touches(s, y, r)) {
                    return Some((h.hit_kind(), seg.index, i));
                }
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Ground,
    Ceiling,
    Wall,
    Thwomp,
    Bill,
    Bobomb,
    Chomp,
}

/// Ring chain length per multiplier step, and the top multiplier.
pub const CHAIN_STEP: u32 = 3;
pub const MAX_MULT: u32 = 5;
pub const COIN_POINTS: u32 = 10;
pub const RED_POINTS: u32 = 100;
pub const RING_POINTS: u32 = 25;

/// Points and the ring chain.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Score {
    pub coins: u32,
    pub reds: u32,
    pub rings: u32,
    pub chain: u32,
    pub best_chain: u32,
    pub points: u32,
    pub hits: u32,
}

impl Score {
    /// The score multiplier: one step per [`CHAIN_STEP`] rings in a row.
    pub fn mult(&self) -> u32 {
        (1 + self.chain / CHAIN_STEP).min(MAX_MULT)
    }
    /// Progress to the next step (1 at the top).
    pub fn frac(&self) -> f32 {
        if self.mult() >= MAX_MULT {
            1.0
        } else {
            (self.chain % CHAIN_STEP) as f32 / CHAIN_STEP as f32
        }
    }
    pub fn coin(&mut self) {
        self.coins += 1;
        self.points += COIN_POINTS * self.mult();
    }
    pub fn red(&mut self) {
        self.reds += 1;
        self.points += RED_POINTS * self.mult();
    }
    /// Through a ring: the chain grows. True when the multiplier went up.
    pub fn ring(&mut self) -> bool {
        let before = self.mult();
        self.rings += 1;
        self.chain += 1;
        self.best_chain = self.best_chain.max(self.chain);
        self.points += RING_POINTS * self.mult();
        self.mult() > before
    }
    /// A ring missed or a hit: the chain breaks. True when there was a multiplier to lose.
    pub fn break_chain(&mut self) -> bool {
        let lost = self.mult() > 1;
        self.chain = 0;
        lost
    }
    /// Whole metres plus points.
    pub fn total(&self, metres: f64) -> u32 {
        metres.max(0.0).floor() as u32 + self.points
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalKind {
    Distance,
    Coins,
    Chain,
    Reds,
    Clean,
    Score,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mission {
    pub kind: GoalKind,
    pub target: u32,
}

/// What a run has done (for the missions).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub metres: f64,
    pub coins: u32,
    pub best_chain: u32,
    pub reds: u32,
    pub clean_metres: f64,
    pub score: u32,
}

impl Mission {
    pub fn text(&self) -> String {
        match self.kind {
            GoalKind::Distance => format!("Fly {} m", self.target),
            GoalKind::Coins => format!("Collect {} coins in one flight", self.target),
            GoalKind::Chain => format!("Fly through {} rings in a row", self.target),
            GoalKind::Reds => format!("Grab {} red coins in one flight", self.target),
            GoalKind::Clean => format!("Fly {} m without a bump", self.target),
            GoalKind::Score => format!("Score {} points", self.target),
        }
    }
    pub fn met(&self, p: &Progress) -> bool {
        let v = match self.kind {
            GoalKind::Distance => p.metres as u32,
            GoalKind::Coins => p.coins,
            GoalKind::Chain => p.best_chain,
            GoalKind::Reds => p.reds,
            GoalKind::Clean => p.clean_metres as u32,
            GoalKind::Score => p.score,
        };
        v >= self.target
    }
}

/// The three missions of set `level`; each set asks a little more than the last.
pub fn missions_for(level: u32) -> [Mission; 3] {
    use GoalKind::*;
    let l = level.min(40);
    let sets: [[GoalKind; 3]; 4] = [[Distance, Coins, Chain], [Reds, Clean, Score], [Distance, Chain, Coins], [Score, Reds, Clean]];
    sets[(l % 4) as usize].map(|kind| Mission {
        kind,
        target: match kind {
            Distance => 400 + 300 * l,
            Coins => 30 + 20 * l,
            Chain => (5 + 2 * l).min(30),
            Reds => (2 + l).min(15),
            Clean => 250 + 200 * l,
            Score => 1500 + 1200 * l,
        },
    })
}

/// The saved mission state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MissionBook {
    pub level: u32,
    pub done: [bool; 3],
}

impl MissionBook {
    pub fn missions(&self) -> [Mission; 3] {
        missions_for(self.level)
    }
    /// Tick off what `p` meets; the indices newly done.
    pub fn check(&mut self, p: &Progress) -> Vec<usize> {
        let mut new = vec![];
        for (i, m) in self.missions().iter().enumerate() {
            if !self.done[i] && m.met(p) {
                self.done[i] = true;
                new.push(i);
            }
        }
        new
    }
    /// With all three done, the next set. True when it moved on.
    pub fn advance(&mut self) -> bool {
        if self.done.iter().all(|d| *d) {
            self.level += 1;
            self.done = [false; 3];
            true
        } else {
            false
        }
    }
    pub fn to_json(&self) -> Value {
        json!({ "level": self.level, "done": self.done })
    }
    pub fn from_json(v: Option<&Value>) -> Self {
        let Some(v) = v else { return Self::default() };
        let mut done = [false; 3];
        if let Some(a) = v.get("done").and_then(|d| d.as_array()) {
            for (i, d) in a.iter().take(3).enumerate() {
                done[i] = d.as_bool().unwrap_or(false);
            }
        }
        Self { level: v.get("level").and_then(|l| l.as_u64()).unwrap_or(0) as u32, done }
    }
}

/// Medal thresholds (score).
pub const MEDALS: [u32; 3] = [30000, 12000, 4000];

/// What happened during a tick (for sounds, particles and banners).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Pickup { seg: usize, item: usize, kind: ItemKind },
    Ring { seg: usize, ring: usize, mult_up: bool },
    RingMissed { seg: usize, ring: usize, lost: bool },
    Hit { kind: HitKind, seg: usize, hazard: usize },
    ThwompLanded { seg: usize, hazard: usize },
    BillFired { seg: usize, hazard: usize },
    Zone(Zone),
    Over,
}

/// One flight from take-off to the last heart.
#[derive(Clone, Debug)]
pub struct GlideRun {
    pub course: Course,
    pub flight: Flight,
    pub score: Score,
    pub hearts: u32,
    pub invuln: u32,
    pub ticks: u32,
    pub over: bool,
    pub zone: Zone,
    pub taken: HashSet<(usize, usize)>,
    pub rings_done: HashSet<(usize, usize)>,
    pub fired: HashSet<(usize, usize)>,
    pub landed: HashSet<(usize, usize)>,
    pub events: Vec<Event>,
    /// Distance where the current bump-free stretch began, and the longest one so far (metres).
    pub clean_from: f64,
    pub clean_best: f64,
    start: f64,
}

impl GlideRun {
    pub fn new(seed: u64) -> Self {
        Self::new_at(seed, START_S)
    }
    /// A run that starts further along (test hooks and screenshots), at the band's centre there.
    pub fn new_at(seed: u64, s: f64) -> Self {
        let mut course = Course::new(seed);
        course.ensure(s + 12000.0);
        let y = course.band_at(s).0;
        let zone = course.at(s).zone;
        Self {
            course,
            flight: Flight::new(s, y),
            score: Score::default(),
            hearts: HEARTS,
            invuln: 0,
            ticks: 0,
            over: false,
            zone,
            taken: HashSet::new(),
            rings_done: HashSet::new(),
            fired: HashSet::new(),
            landed: HashSet::new(),
            events: vec![],
            clean_from: 0.0,
            clean_best: 0.0,
            start: START_S,
        }
    }
    pub fn metres(&self) -> f64 {
        ((self.flight.s - self.start) / 100.0).max(0.0)
    }
    pub fn total(&self) -> u32 {
        self.score.total(self.metres())
    }
    pub fn progress(&self) -> Progress {
        let m = self.metres();
        Progress { metres: m, coins: self.score.coins, best_chain: self.score.best_chain, reds: self.score.reds, clean_metres: self.clean_best.max(m - self.clean_from), score: self.total() }
    }
    pub fn cruise(&self) -> f64 {
        cruise_at(self.flight.s)
    }
    /// One 30 Hz tick with the button held or not. Events land in `events` (the caller drains them).
    pub fn step(&mut self, hold: bool) {
        if self.over {
            return;
        }
        self.ticks += 1;
        let before = self.flight;
        self.flight.step(hold, self.cruise());
        self.course.ensure(self.flight.s + 12000.0);
        let (s0, s1) = (before.s, self.flight.s);
        let zone = self.course.at(s1).zone;
        if zone != self.zone {
            self.zone = zone;
            self.events.push(Event::Zone(zone));
        }
        self.invuln = self.invuln.saturating_sub(1);
        // Two checks a tick (the middle and the end), so nothing thin slips between ticks.
        for t in [0.5, 1.0] {
            let s = lerp(s0, s1, t);
            let y = lerp(before.y, self.flight.y, t);
            self.check_contact(s, y);
            if self.over {
                return;
            }
        }
        self.pickups(s0, s1, before.y);
        self.triggers(s0, s1);
    }

    fn check_contact(&mut self, s: f64, y: f64) {
        let Some((kind, seg, hazard)) = self.course.contact(s, y, R) else { return };
        // The ground and the cave roof always push back, hurt or not.
        match kind {
            HitKind::Ground => {
                self.flight.y = self.course.ground(s) + R + 4.0;
                self.flight.pitch = self.flight.pitch.max(0.32);
            }
            HitKind::Ceiling => {
                if let Some(c) = self.course.ceil(s) {
                    self.flight.y = c - R - 4.0;
                }
                self.flight.pitch = self.flight.pitch.min(-0.3);
            }
            _ => {}
        }
        if self.invuln > 0 {
            return;
        }
        self.hearts = self.hearts.saturating_sub(1);
        self.invuln = INVULN;
        self.score.hits += 1;
        self.score.break_chain();
        let m = self.metres();
        self.clean_best = self.clean_best.max(m - self.clean_from);
        self.clean_from = m;
        self.flight.speed = (self.flight.speed * 0.8).max(MIN_SPEED * self.cruise());
        if !matches!(kind, HitKind::Ground | HitKind::Ceiling) {
            // Knocked away from what it hit: back towards the band.
            let (c, _) = self.course.band_at(s);
            self.flight.pitch = if self.flight.y < c { 0.35 } else { -0.35 };
        }
        self.events.push(Event::Hit { kind, seg, hazard });
        if self.hearts == 0 {
            self.over = true;
            self.events.push(Event::Over);
        }
    }

    fn pickups(&mut self, s0: f64, s1: f64, y0: f64) {
        let y1 = self.flight.y;
        let mut got = vec![];
        let mut rings = vec![];
        for seg in self.course.around(s0 - 300.0, s1 + 300.0) {
            for (i, it) in seg.items.iter().enumerate() {
                if self.taken.contains(&(seg.index, i)) || it.s < s0 - 200.0 || it.s > s1 + 200.0 {
                    continue;
                }
                // Closest approach of the segment (s0, y0)-(s1, y1) to the item.
                let (ds, dy) = (s1 - s0, y1 - y0);
                let t = (((it.s - s0) * ds + (it.y - y0) * dy) / (ds * ds + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                let (ps, py) = (s0 + ds * t, y0 + dy * t);
                let reach = if it.kind == ItemKind::Heart { HEART_REACH } else { COIN_REACH };
                if (ps - it.s).hypot(py - it.y) < reach {
                    got.push((seg.index, i, it.kind));
                }
            }
            for (i, ring) in seg.rings.iter().enumerate() {
                if !self.rings_done.contains(&(seg.index, i)) && ring.s > s0 && ring.s <= s1 {
                    let t = (ring.s - s0) / (s1 - s0).max(1e-9);
                    let y = lerp(y0, y1, t);
                    rings.push((seg.index, i, (y - ring.y).abs() <= ring.r - 40.0));
                }
            }
        }
        for (seg, item, kind) in got {
            self.taken.insert((seg, item));
            match kind {
                ItemKind::Coin => self.score.coin(),
                ItemKind::Red => self.score.red(),
                ItemKind::Heart => self.hearts = (self.hearts + 1).min(HEARTS),
            }
            self.events.push(Event::Pickup { seg, item, kind });
        }
        for (seg, ring, through) in rings {
            self.rings_done.insert((seg, ring));
            if through {
                let up = self.score.ring();
                self.events.push(Event::Ring { seg, ring, mult_up: up });
            } else {
                let lost = self.score.break_chain();
                self.events.push(Event::RingMissed { seg, ring, lost });
            }
        }
    }

    fn triggers(&mut self, s0: f64, s1: f64) {
        let mut fired = vec![];
        let mut landed = vec![];
        for seg in self.course.around(s0 - 4000.0, s1 + 6000.0) {
            for (i, h) in seg.hazards.iter().enumerate() {
                match *h {
                    Hazard::Bill { trig, .. } if trig > s0 && trig <= s1 => fired.push((seg.index, i)),
                    Hazard::Thwomp { s, .. } if s - THWOMP_LAND > s0 && s - THWOMP_LAND <= s1 => landed.push((seg.index, i)),
                    _ => {}
                }
            }
        }
        for (seg, hazard) in fired {
            if self.fired.insert((seg, hazard)) {
                self.events.push(Event::BillFired { seg, hazard });
            }
        }
        for (seg, hazard) in landed {
            if self.landed.insert((seg, hazard)) {
                self.events.push(Event::ThwompLanded { seg, hazard });
            }
        }
    }
}

/// The autopilot: tries holding and letting go for a few ticks, then follows the band either way for a while, and picks
/// the choice that keeps the glider nearer the band's middle (missing the band costs much more than being off-centre).
pub fn bot_hold(run: &GlideRun) -> bool {
    let course = &run.course;
    let cost = |first: bool| {
        let mut f = run.flight;
        let mut total = 0.0;
        for i in 0..18 {
            let cruise = cruise_at(f.s);
            let hold = if i < 4 {
                first
            } else {
                let (c, h) = course.band_at(f.s + f.speed * 6.0);
                f.y + f.vy() * 4.0 < c - 0.05 * h
            };
            f.step(hold, cruise);
            let (c, h) = course.band_at(f.s);
            let off = (f.y - c).abs() / h.max(1.0);
            total += off * off + if off > 0.8 { 40.0 * (off - 0.8) } else { 0.0 };
        }
        total
    };
    cost(true) < cost(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn course(seed: u64, n: usize) -> Course {
        let mut c = Course::new(seed);
        c.segment(n);
        c
    }

    #[test]
    fn generation_is_seeded_and_deterministic() {
        let (a, b) = (course(7, 60), course(7, 60));
        assert_eq!(a.segs, b.segs, "same seed, same course");
        let c = course(8, 60);
        assert_ne!(a.segs[5..], c.segs[5..], "another seed, another course");
        // Streaming in a different order (ensure by distance vs by index) builds the same segments.
        let mut d = Course::new(7);
        d.ensure(a.segs[40].end - 10.0);
        assert_eq!(d.segs[..40], a.segs[..40]);
        // Every kind of segment turns up, and the zones cycle.
        let kinds: HashSet<String> = a.segs.iter().map(|s| format!("{:?}", s.kind)).collect();
        assert_eq!(kinds.len(), 8, "{kinds:?}");
        assert_eq!(a.segs[0].kind, Kind::Open);
        assert_eq!(a.segs[ZONE_LEN].zone, Zone::Fortress);
        assert!(a.segs.iter().any(|s| s.cave_from.is_some()), "caves have a roof");
        // Each hazard segment really gets its hazards (none are all skipped for want of room).
        for seed in [1u64, 7, 42, 20261209] {
            let c = course(seed, 60);
            for seg in &c.segs {
                let n = |f: fn(&Hazard) -> bool| seg.hazards.iter().filter(|h| f(h)).count();
                let want = match seg.kind {
                    Kind::Chomps => n(|h| matches!(h, Hazard::Chomp { .. })),
                    Kind::Thwomps => n(|h| matches!(h, Hazard::Thwomp { .. })),
                    Kind::Cannons => n(|h| matches!(h, Hazard::Bill { .. })),
                    Kind::Towers => n(|h| matches!(h, Hazard::Tower { .. })),
                    Kind::Islands => n(|h| matches!(h, Hazard::Island { .. })),
                    Kind::Balloons => n(|h| matches!(h, Hazard::Bobomb { .. })),
                    Kind::Open | Kind::Cave => continue,
                };
                assert!(want >= 2, "seed {seed} seg {} {:?}: only {want} of its hazards", seg.index, seg.kind);
            }
        }
    }

    /// The band is always a way through: anywhere inside it, at the moment the player is there, nothing is touched,
    /// it is never thinner than a safe height, and it never climbs or dives faster than the flight can follow.
    #[test]
    fn there_is_always_a_flyable_gap() {
        for seed in [1u64, 2, 3, 77, 20261209] {
            let c = course(seed, 90);
            for seg in &c.segs {
                for w in seg.band.windows(2) {
                    let ds = w[1].s - w[0].s;
                    let rise = (w[1].c - w[0].c) / ds;
                    assert!(rise <= RISE + 1e-9 && rise >= -FALL - 1e-9, "seed {seed} seg {} slope {rise}", seg.index);
                    let (top, bottom) = ((w[1].c + w[1].h - w[0].c - w[0].h) / ds, (w[1].c - w[1].h - w[0].c + w[0].h) / ds);
                    assert!(top <= RISE + 0.12 && bottom >= -FALL - 0.12, "seed {seed} seg {} edges {top} {bottom}", seg.index);
                }
                for p in &seg.band {
                    assert!(p.h >= 270.0, "seed {seed} seg {}: band only {} tall", seg.index, 2.0 * p.h);
                    assert!(p.c - p.h >= LO_MIN - 1e-6 && p.c + p.h <= HI_MAX + 1e-6);
                }
                let mut s = seg.start.max(START_S);
                while s < seg.end {
                    let (lo, hi) = seg.lo_hi(s);
                    for k in 0..=8 {
                        let y = lerp(lo, hi, k as f64 / 8.0);
                        if let Some(hit) = c.contact(s, y, R) {
                            panic!("seed {seed} seg {} ({:?} {:?}) at s {s:.0} y {y:.0} (band {lo:.0}..{hi:.0}): {hit:?}", seg.index, seg.zone, seg.kind);
                        }
                    }
                    s += 20.0;
                }
            }
        }
    }

    /// A bot that only holds or lets go flies a long way on several seeds without losing its last heart (and in fact
    /// with hardly a bump), through every zone.
    #[test]
    fn a_bot_survives_a_long_flight() {
        for seed in [1u64, 5, 42, 9001, 20261209] {
            let mut run = GlideRun::new(seed);
            let mut zones = HashSet::new();
            let mut holds = 0u32;
            while run.metres() < 6000.0 && !run.over {
                let hold = bot_hold(&run);
                holds += hold as u32;
                run.step(hold);
                zones.insert(run.zone);
                let m = run.metres();
                for e in run.events.drain(..) {
                    if let Event::Hit { kind, .. } = e {
                        eprintln!("seed {seed}: hit {kind:?} at {m:.0} m");
                    }
                }
                assert!(run.ticks < 30 * 60 * 20, "too slow");
            }
            eprintln!("seed {seed}: {:.0} m in {:.0} s, score {}, coins {}, rings {} (best chain {}), reds {}, hits {}", run.metres(), run.ticks as f64 / 30.0, run.total(), run.score.coins, run.score.rings, run.score.best_chain, run.score.reds, run.score.hits);
            assert!(!run.over, "seed {seed}: the bot crashed out at {:.0} m", run.metres());
            assert!(run.score.hits <= 1, "seed {seed}: {} bumps", run.score.hits);
            assert_eq!(zones.len(), 4, "every zone flown");
            assert!(holds > 100 && holds < run.ticks - 100, "the bot really steers with the one button");
            assert!(run.score.coins > 100 && run.score.rings > 20);
        }
    }

    /// Not touching the button dives into the ground and ends the run; holding forever is no safe strategy either.
    #[test]
    fn doing_nothing_ends_the_run() {
        let mut run = GlideRun::new(3);
        while !run.over && run.ticks < 30 * 60 {
            run.step(false);
        }
        assert!(run.over, "never holding crashes");
        assert!(run.ticks < 30 * 30, "and soon: {} ticks", run.ticks);
        let mut run = GlideRun::new(3);
        while !run.over && run.ticks < 30 * 60 * 10 {
            run.step(true);
        }
        assert!(run.over, "holding all the way ends on the fortress blocks or the cave mouth ({:.0} m)", run.metres());
    }

    #[test]
    fn diving_gains_speed_and_climbing_spends_it() {
        let cruise = cruise_at(START_S);
        let mut f = Flight::new(START_S, 2500.0);
        for _ in 0..40 {
            f.step(false, cruise);
        }
        assert!(f.speed > cruise * 1.3 && f.y < 2000.0, "a dive speeds up: {f:?}");
        let fast = f.speed;
        for _ in 0..30 {
            f.step(true, cruise);
        }
        assert!(f.speed < fast * 0.8 && f.pitch > 0.1, "a climb slows down: {f:?}");
        // A long climb tires: the pitch flattens as the speed bleeds away.
        let mut f = Flight::new(START_S, 600.0);
        let mut pitches = vec![];
        for _ in 0..150 {
            f.step(true, cruise);
            pitches.push(f.pitch);
        }
        assert!(pitches[20] > pitches[149] + 0.1, "{} then {}", pitches[20], pitches[149]);
        assert!(f.y > 600.0 + RISE * (f.s - START_S) * 0.9, "but it still out-climbs the band's steepest rise");
        // The sky has a lid.
        assert!(f.y <= TOP - R);
        // Speed rises over the run.
        assert!(cruise_at(START_S + 300000.0) > cruise_at(START_S) * 1.5);
    }

    #[test]
    fn scoring_counts_metres_coins_rings_and_the_chain() {
        let mut s = Score::default();
        s.coin();
        assert_eq!((s.points, s.mult()), (COIN_POINTS, 1));
        let mut ups = 0;
        for _ in 0..CHAIN_STEP {
            ups += s.ring() as u32;
        }
        assert_eq!((s.mult(), ups), (2, 1), "three rings in a row: x2");
        let before = s.points;
        s.coin();
        s.red();
        assert_eq!(s.points - before, 2 * COIN_POINTS + 2 * RED_POINTS, "coins and reds count double at x2");
        for _ in 0..30 {
            s.ring();
        }
        assert_eq!((s.mult(), s.frac()), (MAX_MULT, 1.0), "capped");
        assert_eq!(s.best_chain, 33);
        let banked = s.points;
        assert!(s.break_chain());
        assert_eq!((s.mult(), s.chain, s.points, s.best_chain), (1, 0, banked, 33));
        assert!(!s.break_chain(), "nothing to lose at x1");
        assert_eq!(s.total(412.9), 412 + banked);
        assert_eq!(s.total(-3.0), banked);
        // In a run: picking up and passing rings scores, a hit breaks the chain and costs a heart.
        let mut run = GlideRun::new(11);
        while run.score.rings < 2 && run.ticks < 3000 {
            let h = bot_hold(&run);
            run.step(h);
        }
        assert!(run.score.rings >= 2 && run.score.points > 0 && run.score.chain >= 1);
        let m = run.metres();
        assert_eq!(run.total(), m.floor() as u32 + run.score.points);
        let hearts = run.hearts;
        run.flight.y = run.course.ground(run.flight.s) + 10.0;
        run.step(false);
        assert_eq!((run.hearts, run.score.chain, run.score.hits), (hearts - 1, 0, 1));
        assert!(run.events.iter().any(|e| matches!(e, Event::Hit { kind: HitKind::Ground, .. })));
        // Bumped out of the ground, and safe for a moment.
        assert!(run.flight.y > run.course.ground(run.flight.s) + R - 1.0 && run.invuln > 0);
    }

    #[test]
    fn missions_are_met_saved_and_replaced() {
        let mut book = MissionBook::default();
        assert_eq!(book.missions().map(|m| m.kind), [GoalKind::Distance, GoalKind::Coins, GoalKind::Chain]);
        let p = Progress { metres: 450.0, coins: 10, best_chain: 2, reds: 0, clean_metres: 100.0, score: 900 };
        assert_eq!(book.check(&p), vec![0]);
        assert!(book.check(&p).is_empty());
        assert!(!book.advance());
        assert_eq!(MissionBook::from_json(Some(&book.to_json())), book);
        let good = Progress { metres: 2000.0, coins: 99, best_chain: 12, reds: 4, clean_metres: 900.0, score: 9000 };
        assert_eq!(book.check(&good), vec![1, 2]);
        assert!(book.advance());
        assert_eq!((book.level, book.done), (1, [false; 3]));
        for l in 0..20 {
            for m in missions_for(l) {
                assert!(!m.text().is_empty());
                for later in (l + 1..24).flat_map(missions_for).filter(|x| x.kind == m.kind) {
                    assert!(later.target >= m.target, "{m:?} then {later:?}");
                }
            }
        }
        assert_eq!(MissionBook::from_json(None), MissionBook::default());
    }

    #[test]
    fn moving_hazards_follow_the_players_distance() {
        // A thwomp waits, slams down before the player arrives, stays down while he passes, then rises.
        let (s, rest, land) = (10000.0, 2400.0, 600.0);
        assert_eq!(thwomp_bottom(s, rest, land, s - 3000.0), rest);
        assert!(thwomp_bottom(s, rest, land, s - 1000.0) < rest && thwomp_bottom(s, rest, land, s - 1000.0) > land);
        assert_eq!(thwomp_bottom(s, rest, land, s - THWOMP_LAND), land);
        assert_eq!(thwomp_bottom(s, rest, land, s + 100.0), land);
        assert_eq!(thwomp_bottom(s, rest, land, s + 5000.0), rest);
        // While it falls the player is too far away to touch it.
        assert!(THWOMP_LAND > THWOMP_HW + R + 100.0);
        // A bullet bill meets the player exactly at its meeting point, whatever his speed.
        let (cannon_s, meet) = (20000.0, 18000.0);
        let trig = meet - (cannon_s - MUZZLE - meet) / BILL_RATE;
        assert!(bill_s(cannon_s, trig, trig - 1.0).is_none());
        assert!((bill_s(cannon_s, trig, meet).unwrap() - meet).abs() < 1e-6);
        // The chomp lunges only near.
        assert_eq!(chomp_lift(5000.0, 400.0, 2000.0), 0.0);
        assert!(chomp_lift(5000.0, 400.0, 4700.0) > 390.0);
    }

    #[test]
    fn the_path_curves_gently() {
        let mut s = 0.0;
        while s < 200000.0 {
            assert!(path_slope(s).abs() < 0.3);
            assert!((path_z(s + 1.0) - path_z(s) - path_slope(s)).abs() < 1e-3);
            s += 997.0;
        }
    }
}
