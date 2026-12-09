//! Star Stack: Mario vs. God's building pieces with the god as the game master. A Power Star floats high over the
//! meadow, out of any jump's reach; blocks drop from the sky one after another and land as real collision, stacking
//! into a staircase up to it. Climb, grab the star (a point), and the stairs crumble while a new star appears somewhere
//! else and the god starts building again. Stray blocks also drop on the players: a red ring shows where. Punches knock
//! rivals off the steps. 35 seconds, most stars wins.
use super::*;

pub const SECS: f32 = 35.0;
/// Footprint of a block, the rise from one step to the next, and the steps in a staircase.
pub const BLOCK: f64 = 250.0;
pub const RISE: f64 = 125.0;
pub const STEPS: usize = 6;
/// Centre to centre between steps: a little under a block, so neighbouring steps overlap and leave no gap to fall in.
const SPACING: f64 = BLOCK * 0.9;
/// The star floats this far over the top step.
pub const STAR_ABOVE: f64 = 150.0;
/// Seconds between drops, and a block's fall from the sky.
const DROP_EVERY: f32 = 0.8;
const FALL: f32 = 0.75;
const FALL_FROM: f64 = 1800.0;
/// Seconds before a new staircase starts after a star is taken.
const RESET: f32 = 0.9;
/// A stray block drops on someone this often.
const STRAY_EVERY: f32 = 3.2;
const REACH: f64 = 150.0;
const POWER: f64 = 30.0;
const DAZE: f32 = 0.9;
/// Block colours (a toy-brick staircase).
pub const TINTS: [u32; 6] = [0xff5a4e, 0xffb02e, 0xffe14d, 0x5fd35f, 0x4fa8ff, 0xb47cff];

#[derive(Clone, Copy, Debug)]
pub struct Falling {
    pub block: Block,
    pub t: f32,
    /// Index in the staircase, or None for a stray.
    pub step: Option<usize>,
    pub tint: u32,
}

pub struct StarStack {
    r: Roster,
    rng: Rng,
    field: Arc<Field>,
    pub blocks: Vec<Block>,
    tints: Vec<u32>,
    /// Which staircase step each landed block is (None for strays).
    steps: Vec<Option<usize>>,
    rev: u32,
    pub falling: Vec<Falling>,
    /// The staircase being built: its blocks, and how many have been dropped.
    pub plan: Vec<Block>,
    dropped: usize,
    pub star: [f64; 3],
    /// Blocks sinking away after a star was taken (just for show; they are no longer solid).
    sinking: Vec<(Block, u32, f32)>,
    score: [f32; 4],
    /// Highest a Mario has stood (a tie-break).
    pub high: [f64; 4],
    t: f32,
    next_drop: f32,
    next_stray: f32,
    daze: [f32; 4],
    /// The step each bot last stood on (kept through a jump, so it keeps heading up rather than back).
    on: [Option<usize>; 4],
    pub stars: u32,
    evs: Vec<MiniEv>,
}

impl StarStack {
    pub fn new(seed: u64, active: [bool; 4], field: Arc<Field>) -> Self {
        let mut g = StarStack {
            r: Roster::new(active),
            rng: Rng::new(seed),
            field,
            blocks: vec![],
            tints: vec![],
            steps: vec![],
            rev: 0,
            falling: vec![],
            plan: vec![],
            dropped: 0,
            star: [0.0; 3],
            sinking: vec![],
            score: [0.0; 4],
            high: [0.0; 4],
            t: 0.0,
            next_drop: 0.6,
            next_stray: STRAY_EVERY,
            daze: [0.0; 4],
            on: [None; 4],
            stars: 0,
            evs: vec![],
        };
        g.new_stair();
        g
    }

    fn floor(&self, x: f64, z: f64) -> f64 {
        self.field.height(x, z).unwrap_or(self.field.center[1])
    }

    /// No tree trunk under a block at (x, z) (or close enough for a Mario on top to stand in its branches).
    fn clear_of_trees(&self, x: f64, z: f64) -> bool {
        self.field.solids.iter().all(|t| hdist([x, 0.0, z], t.pos) > t.r + BLOCK * 0.75 + BODY_R)
    }

    /// A block standing on the floor at (x, z) with its top `top` high.
    fn pillar(&self, x: f64, z: f64, top: f64) -> Block {
        let base = self.floor(x, z) - 60.0;
        Block { center: [x, (base + top) / 2.0, z], size: [BLOCK, top - base, BLOCK] }
    }

    /// Plan the next staircase: the star somewhere over the meadow, the steps curling up to it from a random side.
    fn new_stair(&mut self) {
        let c = self.field.center;
        let r = self.field.radius;
        let mut best: Option<(Vec<Block>, [f64; 3])> = None;
        for _ in 0..24 {
            let a = self.rng.range(0.0, std::f32::consts::TAU) as f64;
            let d = self.rng.range(0.0, 0.35) as f64 * r;
            let star_xz = [c[0] + a.cos() * d, c[2] + a.sin() * d];
            let heading = self.rng.range(0.0, std::f32::consts::TAU) as f64;
            let curl = if self.rng.chance(0.5) { 0.8 } else { -0.8 };
            let mut pts = vec![];
            // From the top step back down: each step one block-and-a-bit further out, turning a little.
            let (mut x, mut z, mut h) = (star_xz[0], star_xz[1], heading);
            for _ in 0..STEPS {
                pts.push([x, z]);
                x -= h.cos() * SPACING;
                z -= h.sin() * SPACING;
                h += curl;
            }
            pts.reverse();
            let ok = pts.iter().all(|p| self.field.on([p[0], self.floor(p[0], p[1]), p[1]]) && hdist([p[0], 0.0, p[1]], c) < r - BLOCK * 0.6 && self.clear_of_trees(p[0], p[1]));
            if !ok {
                continue;
            }
            let ground = pts.iter().map(|p| self.floor(p[0], p[1])).fold(f64::MIN, f64::max);
            let plan: Vec<Block> = pts.iter().enumerate().map(|(i, p)| self.pillar(p[0], p[1], ground + RISE * (i + 1) as f64)).collect();
            let top = plan.last().unwrap().top();
            best = Some((plan, [star_xz[0], top + STAR_ABOVE, star_xz[1]]));
            break;
        }
        let (plan, star) = best.unwrap_or_else(|| {
            let ground = self.floor(c[0], c[2]);
            let plan: Vec<Block> = (0..STEPS).map(|i| self.pillar(c[0] - (STEPS - 1 - i) as f64 * SPACING, c[2], ground + RISE * (i + 1) as f64)).collect();
            let top = plan.last().unwrap().top();
            (plan, [c[0], top + STAR_ABOVE, c[2]])
        });
        self.plan = plan;
        self.star = star;
        self.dropped = 0;
    }

    /// The staircase step a body stands on (0 = the lowest block), None on the ground.
    pub fn step_of(&self, b: &Body) -> Option<usize> {
        self.blocks.iter().zip(&self.steps).filter(|(bl, _)| bl.over(b.pos[0], b.pos[2], 10.0) && (b.pos[1] - bl.top()).abs() < 45.0).filter_map(|(_, s)| *s).max()
    }

    /// A stair step has landed.
    fn landed(&self, step: usize) -> bool {
        self.steps.contains(&Some(step))
    }

    fn land(&mut self, f: Falling, bodies: &[Body; 4]) {
        let bl = f.block;
        // A Mario under it is shoved out to the nearest side.
        for p in self.r.ids() {
            let b = bodies[p].pos;
            if bl.over(b[0], b[2], BODY_R) && b[1] < bl.top() - 20.0 && b[1] > bl.bottom() - 100.0 {
                let (dx, dz) = (b[0] - bl.center[0], b[2] - bl.center[2]);
                let out = BLOCK / 2.0 + BODY_R + 25.0;
                let q = if dx.abs() > dz.abs() { [bl.center[0] + out * dx.signum(), b[1], b[2]] } else { [b[0], b[1], bl.center[2] + out * if dz == 0.0 { 1.0 } else { dz.signum() }] };
                let q = [q[0], self.floor(q[0], q[2]), q[2]];
                self.evs.push(MiniEv::Place { p, pos: q });
                self.evs.push(MiniEv::Knock { p, from: bl.center, power: 18.0 });
                self.daze[p] = DAZE;
            }
        }
        self.blocks.push(bl);
        self.tints.push(f.tint);
        self.steps.push(f.step);
        self.rev += 1;
        self.evs.push(MiniEv::Cue { kind: "bonk", pos: [bl.center[0], bl.top(), bl.center[2]] });
    }

    fn take_star(&mut self, p: usize) {
        self.score[p] += 1.0;
        self.stars += 1;
        self.evs.push(MiniEv::Cue { kind: "star_sound", pos: self.star });
        // The staircase crumbles (no longer solid) while the next star appears.
        for (i, bl) in self.blocks.iter().enumerate() {
            self.sinking.push((*bl, self.tints[i], 0.0));
        }
        for f in &self.falling {
            self.sinking.push((f.block, f.tint, 0.0));
        }
        self.blocks.clear();
        self.tints.clear();
        self.steps.clear();
        self.falling.clear();
        self.on = [None; 4];
        self.rev += 1;
        self.new_stair();
        self.next_drop = self.t + RESET;
        self.next_stray = self.t + STRAY_EVERY;
    }
}

impl MiniGame for StarStack {
    fn start(&self, p: usize) -> [f64; 3] {
        self.field.start(p, 0.7)
    }

    fn step(&mut self, dt: f32, bodies: &[Body; 4], _drives: &[Drive; 4]) {
        if self.done() {
            return;
        }
        self.t += dt;
        for d in &mut self.daze {
            *d = (*d - dt).max(0.0);
        }
        for s in &mut self.sinking {
            s.2 += dt;
        }
        self.sinking.retain(|s| s.2 < 1.0);
        // The god drops the next step of the staircase...
        if self.t >= self.next_drop && self.dropped < self.plan.len() {
            let i = self.dropped;
            self.falling.push(Falling { block: self.plan[i], t: 0.0, step: Some(i), tint: TINTS[i % TINTS.len()] });
            self.dropped += 1;
            self.next_drop = self.t + DROP_EVERY;
        }
        // ...and now and then a stray block on someone's head.
        if self.t >= self.next_stray {
            self.next_stray = self.t + STRAY_EVERY * self.rng.range(0.8, 1.2);
            let ids: Vec<usize> = self.r.ids().collect();
            let p = ids[self.rng.below(ids.len())];
            let b = bodies[p].pos;
            let clear = self.plan.iter().chain(self.blocks.iter()).all(|bl| hdist(bl.center, b) > BLOCK * 1.1) && hdist(b, self.field.center) < self.field.radius - BLOCK * 0.6 && self.field.on(b) && self.clear_of_trees(b[0], b[2]);
            if clear {
                let top = self.floor(b[0], b[2]) + RISE * self.rng.range(1.0, 2.2).floor() as f64;
                let bl = self.pillar(b[0], b[2], top);
                self.falling.push(Falling { block: bl, t: 0.0, step: None, tint: 0xd8d8e0 });
            }
        }
        let mut landed = vec![];
        for f in &mut self.falling {
            f.t += dt;
            if f.t >= FALL {
                landed.push(*f);
            }
        }
        self.falling.retain(|f| f.t < FALL);
        for f in landed {
            self.land(f, bodies);
        }
        for p in self.r.ids() {
            let b = &bodies[p];
            if b.grounded {
                self.high[p] = self.high[p].max(b.pos[1] - self.field.center[1]);
            }
        }
        // Punches.
        for a in seat_order(self.t).into_iter().filter(|&a| self.r.active[a]) {
            if self.daze[a] > 0.0 {
                continue;
            }
            for v in self.r.ids() {
                if v != a && self.daze[v] <= 0.0 && hits(&bodies[a], &bodies[v], REACH) {
                    self.evs.push(MiniEv::Knock { p: v, from: bodies[a].pos, power: POWER });
                    self.evs.push(MiniEv::Cue { kind: "kick", pos: bodies[v].pos });
                    self.daze[v] = DAZE;
                }
            }
        }
        // The star.
        for p in seat_order(self.t).into_iter().filter(|&p| self.r.active[p]) {
            let b = bodies[p].pos;
            if hdist(b, self.star) < 120.0 && b[1] > self.star[1] - 190.0 && b[1] < self.star[1] + 80.0 {
                self.take_star(p);
                break;
            }
        }
    }

    fn bot(&mut self, p: usize, lvl: Level, bodies: &[Body; 4]) -> Drive {
        if self.daze[p] > 0.0 {
            return Drive::default();
        }
        let me = bodies[p];
        let skill = lvl.skill() as f64;
        // Never wait under a falling block.
        if let Some(f) = self.falling.iter().find(|f| f.block.over(me.pos[0], me.pos[2], BODY_R + 40.0) && f.t > FALL * (0.6 - 0.4 * skill as f32)) {
            let away = toward(f.block.center, me.pos).unwrap_or([1.0, 0.0]);
            return Drive { dir: Some(away), mag: 1.0, ..Default::default() };
        }
        if me.grounded {
            self.on[p] = self.step_of(&me);
        }
        let on = self.on[p];
        let next = on.map_or(0, |s| s + 1);
        let (target, top) = if next >= STEPS {
            (self.star, self.star[1] - STAR_ABOVE + 20.0)
        } else if self.landed(next) {
            let bl = self.plan[next];
            ([bl.center[0], bl.top(), bl.center[2]], bl.top())
        } else {
            // Wait at the foot of the staircase (or where we are, on it).
            match on {
                Some(_) => return Drive::default(),
                None => {
                    let bl = self.plan[0];
                    let foot = toward(self.plan.get(1).map_or(self.field.center, |b| b.center), bl.center).unwrap_or([1.0, 0.0]);
                    let spot = [bl.center[0] + foot[0] * (BLOCK * 0.5 + 90.0), me.pos[1], bl.center[2] + foot[1] * (BLOCK * 0.5 + 90.0)];
                    let mut d = run_to(me.pos, spot, 50.0);
                    d.mag = d.mag.max(0.5);
                    return d;
                }
            }
        };
        let mut d = run_to(me.pos, target, 0.0);
        d.mag = (0.8 + 0.2 * skill) * if hdist(me.pos, target) < 140.0 { 0.6 } else { 1.0 };
        let dist = hdist(me.pos, target);
        if me.grounded && top > me.pos[1] + 30.0 && dist < 120.0 + BLOCK * 0.5 + 40.0 * skill && self.rng.chance(0.4 + 0.5 * skill as f32) {
            d.jump = true;
            d.hold = true;
        }
        // A rival right in front on the same step: punch them off.
        if self.r.ids().any(|q| q != p && hdist(bodies[q].pos, me.pos) < REACH * 0.9 && (bodies[q].pos[1] - me.pos[1]).abs() < 80.0 && facing(&me, bodies[q].pos, 0.4)) && self.rng.chance(0.1 + 0.25 * skill as f32) {
            d.punch = true;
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

    /// Stars, plus a sliver for the highest anyone stood (the tie-break).
    fn scores(&self) -> [f32; 4] {
        let mut s = self.score;
        for p in 0..4 {
            s[p] += (self.high[p].max(0.0) / 100_000.0) as f32;
        }
        self.r.mask(s)
    }

    fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    fn blocks_rev(&self) -> u32 {
        self.rev
    }

    fn scene(&self, out: &mut Stage) {
        for (i, bl) in self.blocks.iter().enumerate() {
            out.blocks.push((bl.center, bl.size, self.tints[i]));
        }
        for f in &self.falling {
            let k = (f.t / FALL).clamp(0.0, 1.0) as f64;
            let drop = FALL_FROM * (1.0 - k * k);
            let bl = f.block;
            out.blocks.push(([bl.center[0], bl.center[1] + drop, bl.center[2]], bl.size, f.tint));
            // Where it lands: a ring growing as it comes down (red for a stray).
            let base = self.floor(bl.center[0], bl.center[2]);
            let r = (BLOCK / 100.0 * (0.45 + 0.35 * k)) as f32;
            let col = if f.step.is_none() { 0xff3b30 } else { 0xffffff };
            out.shape_w(Sh::Disc, [bl.center[0], base + 4.0, bl.center[2]], [r, 0.04, r], col);
        }
        for (bl, tint, t) in &self.sinking {
            let k = *t as f64;
            out.blocks.push(([bl.center[0], bl.center[1] - bl.size[1] * k * k, bl.center[2]], bl.size, *tint));
        }
        out.star_at = Some([self.star[0], self.star[1] + 12.0 * (self.t * 3.0).sin() as f64, self.star[2]]);
        out.star_scale = 1.2;
        // A thin beam of light under the star, so its column is easy to find.
        let base = self.floor(self.star[0], self.star[2]);
        out.shape_w(Sh::Disc, [self.star[0], base + 3.0, self.star[2]], [0.9, 0.04, 0.9], 0xfff2a0);
        for p in self.r.ids() {
            out.tags[p] = if self.daze[p] > 0.0 { "OUCH".into() } else { format!("{} star{}", self.score[p] as i32, if self.score[p] as i32 == 1 { "" } else { "s" }) };
        }
        if self.t < 1.2 {
            out.banner = "CLIMB TO THE STAR!".into();
        } else if self.time_left() < 5.0 {
            out.banner = format!("{}", self.time_left().ceil() as i32);
        }
    }
}
