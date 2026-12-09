//! What the two races (Pint-Size Peak, Crowd Rush) share: the route as a rail, each runner's progress along it, the
//! finish, being carried back onto the course after a fall (and a bot carried past a spot it cannot get by), the bots
//! that run it, and the scores.
use super::*;
use crate::experiments::rail_path::RailPath;

/// A finish scores this minus the finish time (so the faster is higher); a runner who did not finish scores the share of
/// the course they ran, 0 to 100.
pub const FINISH_BASE: f32 = 1000.0;

pub fn finish_score(secs: f32) -> f32 {
    FINISH_BASE - secs
}

/// A race score as the results card shows it: the finish time, or how far up the course they got.
pub fn score_text(s: f32) -> String {
    if !s.is_finite() {
        "-".into()
    } else if s > FINISH_BASE / 2.0 {
        format!("{:.1}s", FINISH_BASE - s)
    } else {
        format!("{:.0}%", s.clamp(0.0, 99.0))
    }
}

/// "1st", "2nd"...
pub fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// Seconds a fallen runner waits before being put back on the course.
const CARRY: f32 = 1.0;
/// Seconds a bot may make no headway before it is carried a little further up the course.
const STALL: f32 = 4.5;

pub struct Race {
    pub rail: RailPath,
    pub r: Roster,
    pub secs: f32,
    pub t: f32,
    /// How far up the course each runner has got (distance along the rail).
    pub best: [f64; 4],
    hint: [Option<usize>; 4],
    pub finish: [Option<f32>; 4],
    /// Finishers, first first.
    pub order: Vec<usize>,
    stall: [f32; 4],
    mark: [f64; 4],
    fallen: [Option<f32>; 4],
    pub evs: Vec<MiniEv>,
    /// Lengths that scale with the course (Pint-Size Peak's battlefield is bigger).
    pub k: f64,
}

/// The route of a race on `field`: the site's, or a line across a stand-in disc.
pub fn route_of(field: &Field) -> Vec<[f64; 3]> {
    if field.route.len() >= 2 {
        return field.route.clone();
    }
    let (c, r) = (field.center, field.radius);
    [[-0.85, 0.0], [-0.3, 0.3], [0.25, -0.3], [0.85, 0.0]].iter().map(|[x, z]| {
        let (px, pz) = (c[0] + x * r, c[2] + z * r);
        [px, field.height(px, pz).unwrap_or(c[1]), pz]
    }).collect()
}

impl Race {
    pub fn new(active: [bool; 4], field: &Field, secs: f32, k: f64) -> Self {
        let rail = RailPath::new(&route_of(field));
        Race { rail, r: Roster::new(active), secs, t: 0.0, best: [0.0; 4], hint: [None; 4], finish: [None; 4], order: vec![], stall: [0.0; 4], mark: [0.0; 4], fallen: [None; 4], evs: vec![], k }
    }

    pub fn total(&self) -> f64 {
        self.rail.total
    }

    /// Where seat `p` lines up: across the course at its start, a body and a half apart.
    pub fn start(&self, p: usize) -> [f64; 3] {
        self.grid_spot(p as f64 - 1.5, 0.0)
    }

    /// A spot `lat` places across and `back` units behind (negative: ahead of) the start line.
    pub fn grid_spot(&self, lat: f64, back: f64) -> [f64; 3] {
        let h = self.rail.at((60.0 - back).max(0.0));
        let [tx, tz] = h.tangent;
        [h.point[0] - tz * lat * 110.0, h.point[1] + 40.0, h.point[2] + tx * lat * 110.0]
    }

    pub fn done(&self) -> bool {
        self.t >= self.secs || self.r.ids().all(|p| self.finish[p].is_some())
    }

    pub fn finished(&self, p: usize) -> bool {
        self.finish[p].is_some()
    }

    /// Progress share 0..1.
    pub fn share(&self, p: usize) -> f64 {
        (self.best[p] / self.rail.total.max(1.0)).clamp(0.0, 1.0)
    }

    /// One step: progress, falls and stalls, finishes. `bots[p]` says whether the seat is a CPU (only they are carried
    /// past a stall).
    pub fn step(&mut self, dt: f32, bodies: &[Body; 4], field: &Field, bots: [bool; 4]) {
        if self.done() {
            return;
        }
        self.t += dt;
        for p in self.r.ids().collect::<Vec<_>>() {
            if self.finish[p].is_some() {
                continue;
            }
            let pos = bodies[p].pos;
            if let Some(t0) = self.fallen[p] {
                if self.t - t0 > CARRY {
                    self.fallen[p] = None;
                    self.put_back(p, self.best[p] - 120.0 * self.k.sqrt());
                }
                continue;
            }
            let hit = self.rail.nearest(&pos, self.hint[p], 40);
            self.hint[p] = Some(hit.index);
            let off = hdist(pos, hit.point);
            // Fell off the course (well below the route, or below the arena).
            if field.fallen(pos) || pos[1] < hit.point[1] - 900.0 * self.k.sqrt() {
                self.fallen[p] = Some(self.t);
                self.evs.push(MiniEv::Cue { kind: "bonk", pos });
                continue;
            }
            // Progress counts near the route, and never jumps far ahead in one step (a loop of the path under a ledge).
            if off < 700.0 * self.k.sqrt() && hit.s > self.best[p] && hit.s < self.best[p] + 500.0 * self.k {
                self.best[p] = hit.s;
            }
            // Headway: the best moved on since the stall clock last started.
            if self.best[p] > self.mark[p] + 80.0 {
                self.mark[p] = self.best[p];
                self.stall[p] = 0.0;
            } else {
                self.stall[p] += dt;
            }
            if bots[p] && self.stall[p] > STALL {
                self.stall[p] = 0.0;
                self.put_back(p, self.best[p] + 260.0 * self.k.sqrt());
            }
            let end = self.rail.at(self.rail.total).point;
            if self.best[p] >= self.rail.total - 160.0 * self.k.sqrt() || hdist(pos, end) < 160.0 && (pos[1] - end[1]).abs() < 260.0 {
                self.best[p] = self.rail.total;
                self.finish[p] = Some(self.t);
                self.order.push(p);
                self.evs.push(MiniEv::Cue { kind: if self.order.len() == 1 { "star_sound" } else { "coin" }, pos });
            }
        }
    }

    /// Put runner `p` back on the course at distance `s`.
    fn put_back(&mut self, p: usize, s: f64) {
        let s = s.clamp(0.0, self.rail.total - 1.0);
        let h = self.rail.at(s);
        self.best[p] = self.best[p].max(s.min(self.best[p] + 400.0 * self.k));
        self.hint[p] = Some(h.index);
        self.evs.push(MiniEv::Place { p, pos: [h.point[0], h.point[1] + 120.0, h.point[2]] });
        self.evs.push(MiniEv::Cue { kind: "teleport", pos: h.point });
    }

    /// Race scores: [`finish_score`] for finishers, progress percent otherwise.
    pub fn scores(&self) -> [f32; 4] {
        let mut s = [0.0f32; 4];
        for p in 0..4 {
            s[p] = match self.finish[p] {
                Some(t) => finish_score(t),
                None => (self.share(p) * 100.0) as f32,
            };
        }
        self.r.mask(s)
    }

    /// The bot policy: run up the rail a little ahead of where it is, jumping at rises, ledges and gaps (read from the
    /// collision when the arena has it).
    pub fn bot(&mut self, p: usize, lvl: Level, me: &Body, field: &Field, rng: &mut Rng) -> Drive {
        if self.finish[p].is_some() || self.fallen[p].is_some() {
            return Drive::default();
        }
        let skill = lvl.skill() as f64;
        let hit = self.rail.nearest(&me.pos, self.hint[p], 40);
        let look = (240.0 + 160.0 * skill) * self.k.sqrt().min(1.6);
        let target = self.rail.at(hit.s.max(self.best[p] - 200.0) + look).point;
        let mut d = run_to(me.pos, target, 0.0);
        d.mag = 0.8 + 0.2 * skill;
        if !me.grounded {
            return d;
        }
        let rise = target[1] > me.pos[1] + 70.0 && hdist(me.pos, target) < 520.0;
        let ledge = match (&field.world, d.dir) {
            (Some(w), Some(dir)) => {
                let (px, pz) = (me.pos[0] + dir[0] * 110.0, me.pos[2] + dir[1] * 110.0);
                let f = w.0.find_floor(px, me.pos[1] + 700.0, pz);
                f.surface.is_none() || f.height > me.pos[1] + 55.0 || f.height < me.pos[1] - 120.0
            }
            _ => false,
        };
        if rise || ledge || rng.chance(0.004 * (1.0 - skill as f32)) {
            d.jump = true;
            d.hold = true;
        }
        d
    }

    /// The course's way at `pos` (for the chase camera).
    pub fn heading(&self, pos: [f64; 3]) -> [f64; 2] {
        let h = self.rail.nearest(&pos, None, 40);
        let a = self.rail.at(h.s + 500.0 * self.k.sqrt()).point;
        toward(h.point, a).unwrap_or(h.tangent)
    }

    /// The runner furthest up the course (finishers first).
    pub fn leader(&self) -> usize {
        self.r.ids().max_by(|&a, &b| {
            let key = |p: usize| (self.finish[p].map_or(0.0, |t| (FINISH_BASE - t) as f64), self.best[p]);
            key(a).partial_cmp(&key(b)).unwrap().then(b.cmp(&a))
        }).unwrap_or(0)
    }

    /// A line of studs along the course every `gap` units (the way to go), from just behind `from` to the finish.
    pub fn studs(&self, out: &mut Stage, from: f64, gap: f64, t: f32, col: u32) {
        let mut s = ((from - gap) / gap).floor().max(1.0) * gap;
        let mut n = 0;
        while s < self.rail.total - gap * 0.5 && n < 40 {
            let h = self.rail.at(s);
            let pulse = 1.0 + 0.2 * ((t * 4.0) as f64 - s / gap * 0.7).sin();
            let r = (0.28 * self.k.sqrt().min(2.0) * pulse) as f32;
            out.shape_w(Sh::Disc, [h.point[0], h.point[1] + 6.0, h.point[2]], [r, 0.05, r], col);
            s += gap;
            n += 1;
        }
    }

    /// Chips: the place for a finisher, the share of the course otherwise.
    pub fn tags(&self, out: &mut Stage) {
        for p in self.r.ids() {
            out.tags[p] = match self.order.iter().position(|&q| q == p) {
                Some(i) => format!("{}!", ordinal(i + 1)),
                None if self.fallen[p].is_some() => "FELL".into(),
                None => format!("{:.0}%", self.share(p) * 100.0),
            };
        }
    }
}
