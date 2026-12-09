//! Flat Out: Across Dimensions' side-scrolling view as a party game. The world goes flat: the four Marios are held to one
//! side-on lane across the high meadow's hill (the full physics, steered left and right) and seen from the side with the
//! near half of the world cut away. Coins float along the lane, some out of reach of a plain jump; landing on a rival's
//! head bounces you up and knocks three of their coins loose for anyone to grab. 30 seconds, most coins wins.
use super::*;

pub const SECS: f32 = 30.0;
/// Half the lane's length.
pub const HALF: f64 = 1250.0;
const ON_LANE: usize = 7;
/// Pick-up reach along the lane.
const REACH: f64 = 85.0;
/// Seconds a stomped Mario is dazed (cannot be stomped again or score).
const DAZE: f32 = 1.2;

#[derive(Clone, Debug)]
pub struct Coin {
    /// Distance along the lane and height (centre of the coin).
    pub s: f64,
    pub y: f64,
    pub gold: bool,
    pub age: f32,
    /// Knocked loose from a stomped Mario: it pops up and falls to its rest height.
    pub vy: f64,
    pub rest: f64,
}

pub struct FlatOut {
    r: Roster,
    rng: Rng,
    field: Arc<Field>,
    pub lane: Lane,
    pub coins: Vec<Coin>,
    score: [f32; 4],
    t: f32,
    daze: [f32; 4],
    pub stomps: [u32; 4],
    think: [f32; 4],
    goal: [Option<usize>; 4],
    evs: Vec<MiniEv>,
}

/// The lane of a field: the site's two ends, or straight through a stand-in along +x.
pub fn lane_of(field: &Field) -> Lane {
    match field.route.as_slice() {
        [a, b, ..] => {
            let d = toward(*a, *b).unwrap_or([1.0, 0.0]);
            Lane { origin: [(a[0] + b[0]) / 2.0, field.center[1], (a[2] + b[2]) / 2.0], dir: d }
        }
        _ => Lane { origin: field.center, dir: [1.0, 0.0] },
    }
}

impl FlatOut {
    pub fn new(seed: u64, active: [bool; 4], field: Arc<Field>) -> Self {
        let lane = lane_of(&field);
        let mut g = FlatOut { r: Roster::new(active), rng: Rng::new(seed), field, lane, coins: vec![], score: [0.0; 4], t: 0.0, daze: [0.0; 4], stomps: [0; 4], think: [0.0; 4], goal: [None; 4], evs: vec![] };
        for _ in 0..ON_LANE {
            let c = g.fresh_coin();
            g.coins.push(Coin { age: 1.0, ..c });
        }
        g
    }

    /// The lane's floor height at `s` (the arena's own floor, or the lane's height off it).
    fn floor(&self, s: f64) -> f64 {
        let p = self.lane.at(s, 0.0);
        self.field.height(p[0], p[2]).unwrap_or(self.lane.origin[1])
    }

    fn fresh_coin(&mut self) -> Coin {
        let mut s = self.rng.range(-0.9, 0.9) as f64 * HALF;
        for _ in 0..6 {
            if self.coins.iter().all(|c| (c.s - s).abs() > 180.0) {
                break;
            }
            s = self.rng.range(-0.9, 0.9) as f64 * HALF;
        }
        // A third float high: a plain jump does not reach them, a double jump or a stomp-bounce does.
        let lift = if self.rng.chance(0.35) { self.rng.range(230.0, 330.0) as f64 } else if self.rng.chance(0.5) { self.rng.range(110.0, 170.0) as f64 } else { 60.0 };
        let y = self.floor(s) + lift;
        Coin { s, y, gold: self.rng.chance(0.2), age: 0.0, vy: 0.0, rest: y }
    }

    fn value(c: &Coin) -> f32 {
        if c.gold {
            3.0
        } else {
            1.0
        }
    }
}

impl MiniGame for FlatOut {
    fn start(&self, p: usize) -> [f64; 3] {
        let s = (p as f64 - 1.5) * 260.0;
        let q = self.lane.at(s, 0.0);
        [q[0], self.floor(s), q[2]]
    }

    fn step(&mut self, dt: f32, bodies: &[Body; 4], _drives: &[Drive; 4]) {
        if self.done() {
            return;
        }
        self.t += dt;
        for d in &mut self.daze {
            *d = (*d - dt).max(0.0);
        }
        for c in &mut self.coins {
            c.age += dt;
            if c.vy != 0.0 || c.y > c.rest + 1.0 {
                c.vy -= 2.5;
                c.y += c.vy;
                if c.y <= c.rest && c.vy < 0.0 {
                    c.y = c.rest;
                    c.vy = 0.0;
                }
            }
        }
        let order = seat_order(self.t);
        // Stomps: falling onto a rival's head.
        for &a in order.iter().filter(|&&a| self.r.active[a]) {
            let ba = bodies[a];
            if ba.grounded || ba.vy > 0.0 || self.daze[a] > 0.0 {
                continue;
            }
            for v in self.r.ids() {
                let bv = bodies[v];
                if v == a || self.daze[v] > 0.0 {
                    continue;
                }
                let (da, dv) = (self.lane.along(ba.pos), self.lane.along(bv.pos));
                let dy = ba.pos[1] - bv.pos[1];
                if (da - dv).abs() < 75.0 && dy > 50.0 && dy < 210.0 {
                    self.daze[v] = DAZE;
                    self.stomps[a] += 1;
                    self.evs.push(MiniEv::Bounce { p: a });
                    self.evs.push(MiniEv::Knock { p: v, from: ba.pos, power: 10.0 });
                    self.evs.push(MiniEv::Cue { kind: "kick", pos: bv.pos });
                    let lost = (self.score[v] as usize).min(3);
                    self.score[v] -= lost as f32;
                    for k in 0..lost {
                        let s = (dv + (k as f64 - 1.0) * 120.0 + if da < dv { 60.0 } else { -60.0 }).clamp(-HALF * 0.95, HALF * 0.95);
                        let rest = self.floor(s) + 60.0;
                        self.coins.push(Coin { s, y: bv.pos[1] + 140.0, gold: false, age: 0.0, vy: 14.0 + k as f64 * 3.0, rest });
                    }
                    break;
                }
            }
        }
        // Coins (ties go round the seats).
        for p in order {
            if !self.r.active[p] || self.daze[p] > 0.0 {
                continue;
            }
            let b = bodies[p].pos;
            let s = self.lane.along(b);
            if let Some(i) = self.coins.iter().position(|c| c.age > 0.3 && (c.s - s).abs() < REACH && b[1] > c.y - 175.0 && b[1] < c.y + 70.0) {
                let c = self.coins.remove(i);
                self.score[p] += Self::value(&c);
                self.evs.push(MiniEv::Cue { kind: if c.gold { "red_coin" } else { "coin" }, pos: self.lane.at(c.s, c.y) });
                if self.coins.len() < ON_LANE {
                    let n = self.fresh_coin();
                    self.coins.push(n);
                }
            }
        }
        while self.coins.len() < ON_LANE {
            let n = self.fresh_coin();
            self.coins.push(n);
        }
    }

    fn bot(&mut self, p: usize, lvl: Level, bodies: &[Body; 4]) -> Drive {
        if self.daze[p] > 0.0 {
            return Drive::default();
        }
        let me = bodies[p];
        let s = self.lane.along(me.pos);
        let skill = lvl.skill() as f64;
        self.think[p] -= DT;
        let gone = self.goal[p].is_none_or(|i| i >= self.coins.len());
        if self.think[p] <= 0.0 || gone {
            self.think[p] = lvl.react() + self.rng.f() * 0.25;
            let mut best = (f64::MIN, None);
            for (i, c) in self.coins.iter().enumerate() {
                let high = c.y - self.floor(c.s) > 200.0;
                let d = (c.s - s).abs() + if high { 260.0 * (1.2 - skill) } else { 0.0 };
                let mut v = Self::value(c) as f64 / (d + 200.0);
                v *= 1.0 + (self.rng.f() as f64 - 0.5) * (1.0 - skill) * 1.4;
                if v > best.0 {
                    best = (v, Some(i));
                }
            }
            self.goal[p] = best.1;
        }
        // A rival with coins right next to us: go for their head.
        let mark = self.r.ids().filter(|&q| q != p && self.daze[q] <= 0.0 && self.score[q] >= 2.0).map(|q| (q, self.lane.along(bodies[q].pos))).filter(|(_, qs)| (qs - s).abs() < 230.0).min_by(|a, b| (a.1 - s).abs().partial_cmp(&(b.1 - s).abs()).unwrap());
        if let Some((q, qs)) = mark.filter(|_| self.rng.chance(((skill as f32 - 0.4) * 1.2).max(0.05))) {
            let mut d = run_to(me.pos, self.lane.at(qs, me.pos[1]), 0.0);
            d.mag = 0.6 + 0.4 * skill;
            if me.grounded && (qs - s).abs() < 170.0 && (bodies[q].pos[1] - me.pos[1]).abs() < 80.0 {
                d.jump = true;
                d.hold = true;
            }
            return d;
        }
        let Some(c) = self.goal[p].and_then(|i| self.coins.get(i)).cloned() else { return Drive::default() };
        let mut d = run_to(me.pos, self.lane.at(c.s, me.pos[1]), 0.0);
        d.mag = d.mag.max(0.6) * (0.45 + 0.55 * skill);
        let up = c.y - me.pos[1];
        if me.grounded && up > 110.0 && (c.s - s).abs() < 140.0 + 0.5 * up {
            d.jump = true;
            d.hold = true;
        }
        d
    }

    fn events(&mut self) -> Vec<MiniEv> {
        std::mem::take(&mut self.evs)
    }

    fn done(&self) -> bool {
        self.t >= SECS
    }

    fn time_left(&self) -> f32 {
        (SECS - self.t).max(0.0)
    }

    fn scores(&self) -> [f32; 4] {
        self.r.mask(self.score)
    }

    fn view(&self) -> View {
        View::Side(self.lane)
    }

    fn scene(&self, out: &mut Stage) {
        for c in &self.coins {
            let pop = (c.age / 0.3).min(1.0);
            let bob = 8.0 * (self.t * 4.0 + c.s as f32 * 0.01).sin() as f64;
            let spin = self.t * 5.0 + c.s as f32 * 0.01;
            let p = self.lane.at(c.s, c.y + bob);
            if c.gold {
                out.coin(p, 0.5 * pop, spin, 0xff9a1f);
            } else {
                out.coin(p, 0.38 * pop, spin, 0xffd21f);
            }
        }
        // The lane's two ends: a flag post at each.
        for end in [-HALF, HALF] {
            let base = self.lane.at(end, self.floor(end));
            out.shape_w(Sh::Disc, [base[0], base[1] + 150.0, base[2]], [0.06, 3.0, 0.06], 0xf2f2f2);
            out.shape_w(Sh::Ball, [base[0], base[1] + 305.0, base[2]], [0.16, 0.16, 0.16], 0xffd21f);
        }
        for p in self.r.ids() {
            out.tags[p] = if self.daze[p] > 0.0 { "OUCH".into() } else { format!("{}", self.score[p] as i32) };
        }
        if self.t < 1.2 {
            out.banner = "THE WORLD GOES FLAT!".into();
        } else if self.time_left() < 5.0 {
            out.banner = format!("{}", self.time_left().ceil() as i32);
        }
    }
}
