//! Gem Clash moves and round events taken from what made Power Stone and Smash fun:
//!
//! - **Dodge** (one button): a quick sidestep with a moment where blows pass through, the way out of a corner a beginner
//!   needs (Power Stone 2 has no block, only a timed dodge). In the power form the same button is the **finisher**: one
//!   big blast that spends what is left of the form (Power Stone's super that drains the whole bar).
//! - **Wall-jump**: jump while pressed against a wall in the air for a fresh climb away from it.
//! - **Poles**: grab a post (the grab button next to it) and swing round it, kicking whoever is in the way, then fly off.
//! - **The creeping edge**: 45 s into a round on a real-world arena a themed danger band (quicksand, a storm, a crumbling
//!   rim) grows in from the edge; standing in it hurts and slows. The round gets a middle act and the space shrinks.
//! - **The Power Star**: 30 s in, a star is announced and falls on a marked spot; whoever takes it gets the power form.
//!
//! A child module of `brawl_core` (it sees the core's private helpers), engine-free, seeded and deterministic.
use super::*;

/// Dodge: ticks it lasts, the ticks of it blows pass through, its burst speed (units a second) and the wait before the next.
pub const DODGE_TICKS: u16 = 12;
pub const DODGE_INV: u16 = 8;
pub const DODGE_SPEED: f32 = 1150.0;
pub const DODGE_CD: u16 = 22;
/// The finisher: wind-up ticks (the red warning), blast radius at normal size, damage and knockback.
pub const FINISH_WIND: u16 = 18;
pub const FINISH_RADIUS: f32 = 560.0;
pub const FINISH_DMG: f32 = 30.0;
pub const FINISH_KB: f32 = 1250.0;
/// A finisher needs at least this much of the form left.
pub const FINISH_MIN_POWER: f32 = 1.0;
/// Wall-jump: ticks after touching a wall it still counts, and the push off it.
pub const WALL_GRACE: u8 = 5;
pub const WALL_PUSH: f32 = 620.0;
/// Poles: radius, height, how close a fighter must be to grab one, swing speed (radians a second), ticks of a swing,
/// the kick (damage, knockback, lift) and the launch speed off it.
pub const POLE_R: f32 = 16.0;
pub const POLE_H: f32 = 250.0;
pub const POLE_REACH: f32 = 95.0;
pub const POLE_SPIN: f32 = 11.0;
pub const POLE_TICKS: u16 = 22;
pub const POLE_KICK: (f32, f32, f32) = (11.0, 760.0, 330.0);
pub const POLE_LAUNCH: f32 = 1050.0;
/// The creeping edge: when it starts (seconds into the round), how long it takes to grow, how deep it gets (a share of
/// the arena's half size) and what standing in it costs (hp a second, speed factor).
pub const EDGE_AT: f32 = 45.0;
pub const EDGE_GROW: f32 = 10.0;
pub const EDGE_DEPTH: f32 = 0.28;
pub const EDGE_DPS: f32 = 6.0;
pub const EDGE_SLOW: f32 = 0.7;
/// Seconds of warning before it starts (the banner).
pub const EDGE_WARN: f32 = 3.0;
/// The Power Star: when it is announced (seconds into the round), how long it falls (ticks), and the share of a full
/// power form it gives.
pub const STAR_AT: f32 = 30.0;
pub const STAR_FALL: u32 = 90;
pub const STAR_POWER: f32 = 0.7;

/// What the creeping edge looks like on each arena (`Brawl::edge_look`, by the arena's region key).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EdgeLook {
    #[default]
    Storm,
    Quicksand,
    Crumble,
    Snow,
}

impl EdgeLook {
    pub fn of_region(key: &str) -> Self {
        match key {
            "sand" | "sand2" | "island2" => Self::Quicksand,
            "whomp" | "whomp2" | "courtyard" | "graves" => Self::Crumble,
            "ccm" | "ccm2" => Self::Snow,
            _ => Self::Storm,
        }
    }
    pub fn banner(self) -> &'static str {
        match self {
            Self::Storm => "THE STORM CLOSES IN",
            Self::Quicksand => "QUICKSAND RISES",
            Self::Crumble => "THE EDGES CRUMBLE",
            Self::Snow => "THE BLIZZARD CLOSES IN",
        }
    }
    /// Its colour on the ground.
    pub fn color(self) -> [f32; 3] {
        match self {
            Self::Storm => [0.55, 0.35, 0.95],
            Self::Quicksand => [0.95, 0.6, 0.2],
            Self::Crumble => [0.95, 0.25, 0.12],
            Self::Snow => [0.7, 0.9, 1.0],
        }
    }
}

impl Brawl {
    /// Seconds since the round's bell.
    pub fn round_elapsed(&self) -> f32 {
        ROUND_SECS - self.round_t
    }

    /// The creeping edge's depth now (0 none .. 1 full).
    pub fn edge_k(&self) -> f32 {
        if !self.edge_on {
            return 0.0;
        }
        ((self.round_elapsed() - EDGE_AT) / EDGE_GROW).clamp(0.0, 1.0)
    }

    /// The safe rectangle's half size inside the creeping edge, or `None` when there is no edge.
    pub fn edge_safe(&self) -> Option<[f32; 2]> {
        let k = self.edge_k();
        if k <= 0.0 {
            return None;
        }
        let h = self.arena.half;
        let cut = EDGE_DEPTH * k;
        Some([h[0] * (1.0 - cut), h[1] * (1.0 - cut)])
    }

    /// Inside the creeping edge's band (arena-local x, z).
    pub fn in_edge(&self, p: V2) -> bool {
        self.edge_safe().is_some_and(|s| p[0].abs() > s[0] || p[1].abs() > s[1])
    }

    /// The round's poles for a real-world arena: two posts either side of the middle (or front and back on a narrow one),
    /// kept only where there is solid floor under them, away from the gem and spawn spots.
    pub(super) fn place_poles(&mut self) {
        self.poles.clear();
        if self.arena.ground.is_none() {
            return;
        }
        let h = self.arena.half;
        let along_x = h[0] >= h[1];
        for s in [-1.0f32, 1.0] {
            let mut p = if along_x { [s * h[0] * 0.42, h[1] * 0.18 * s] } else { [h[0] * 0.18 * s, s * h[1] * 0.42] };
            // Nudge off any gem spot or spawn it lands on.
            for spot in self.arena.gem_spots.iter().map(|g| [g[0], g[2]]).chain(self.arena.spawns.iter().copied()) {
                if dist2(p, spot) < 150.0 {
                    p[1] += 170.0;
                }
            }
            let Some((top, _)) = self.arena.support(p[0], p[1], 2000.0) else { continue };
            // Not on a ledge: the floor all round it is about as high.
            let level = [[60.0, 0.0], [-60.0, 0.0], [0.0, 60.0], [0.0, -60.0]].iter().all(|d| self.arena.support(p[0] + d[0], p[1] + d[1], top + STEP).is_some_and(|t| (t.0 - top).abs() < STEP));
            if level && self.arena.valid_spot([p[0], top, p[1]]) {
                self.poles.push([p[0], top, p[1]]);
            }
        }
    }

    /// The dodge button: a dodge, or in the power form the finisher. Returns true when it started something.
    pub(super) fn try_dodge(&mut self, i: usize, inp: &Input) -> bool {
        let f = self.f[i];
        if f.powered() {
            if f.power < FINISH_MIN_POWER {
                return false;
            }
            self.start_act(i, Act::Finisher);
            let f = &mut self.f[i];
            f.inv = f.inv.max(FINISH_WIND + 4);
            self.ev.push(Ev::FinisherWind(i));
            return true;
        }
        if f.dodge_cd > 0 || (!f.grounded && f.air_dodged) {
            return false;
        }
        // Where the stick points, or straight back when it is centred.
        let dir = if len2(inp.mv) > 0.2 { norm2(inp.mv, [0.0, 1.0]) } else { let d = dir_of(f.yaw); [-d[0], -d[1]] };
        self.start_act(i, Act::Dodge);
        let f = &mut self.f[i];
        f.vel[0] = dir[0] * DODGE_SPEED;
        f.vel[2] = dir[1] * DODGE_SPEED;
        if !f.grounded {
            f.vel[1] = f.vel[1].max(120.0);
            f.air_dodged = true;
        }
        f.inv = f.inv.max(DODGE_INV);
        f.dodge_cd = DODGE_TICKS + DODGE_CD;
        self.ev.push(Ev::Dodge(i));
        true
    }

    pub(super) fn step_dodge(&mut self, i: usize) {
        let f = &mut self.f[i];
        // The burst bleeds away over the dodge (on the ground; in the air it carries).
        let k = if f.grounded { 0.84 } else { 0.93 };
        f.vel[0] *= k;
        f.vel[2] *= k;
        if f.act_t >= DODGE_TICKS {
            self.end_act(i);
        }
    }

    pub(super) fn step_finisher(&mut self, i: usize) {
        let f = &mut self.f[i];
        f.vel[0] *= 0.6;
        f.vel[2] *= 0.6;
        if f.act_t == FINISH_WIND {
            let pos = f.pos;
            let r = self.finisher_radius(i);
            // The whole rest of the form goes into it: the stronger the longer it was kept.
            let left = (self.f[i].power / POWER_SECS).clamp(0.0, 1.0);
            let dmg = FINISH_DMG * (0.8 + 0.4 * left);
            self.ev.push(Ev::Finisher { pos, r, id: i });
            self.shockwave(i, r, dmg, FINISH_KB, 720.0);
            self.fling_items(pos, r, i);
            self.f[i].power = 0.0;
            self.ev.push(Ev::PowerEnd(i));
            self.power_ended();
        }
        if self.f[i].act_t >= FINISH_WIND + 10 {
            self.end_act(i);
        }
    }

    pub fn finisher_radius(&self, i: usize) -> f32 {
        let f = &self.f[i];
        FINISH_RADIUS * (f.size / POWER_SIZE.min(f.size).max(1.0)).max(1.0)
    }

    /// Jump pressed in the air against a wall: a fresh jump up and away from it (the double jump comes back too).
    pub(super) fn try_wall_jump(&mut self, i: usize) -> bool {
        let f = &mut self.f[i];
        if f.grounded || f.wall_t == 0 || f.vel[1] > 600.0 {
            return false;
        }
        f.vel[1] = JUMP_V * 0.95;
        f.vel[0] = f.wall_n[0] * WALL_PUSH;
        f.vel[2] = f.wall_n[1] * WALL_PUSH;
        f.yaw = yaw_of(f.wall_n);
        f.jumps = 1;
        f.wall_t = 0;
        f.air_dodged = false;
        self.ev.push(Ev::WallJump(i));
        true
    }

    /// The nearest pole within reach of fighter `i`.
    pub fn pole_near(&self, i: usize) -> Option<usize> {
        let f = &self.f[i];
        self.poles
            .iter()
            .enumerate()
            .filter(|(_, p)| f.pos[1] < p[1] + POLE_H && f.pos[1] > p[1] - 40.0)
            .map(|(k, p)| (k, dist2(pos_of(f), [p[0], p[2]])))
            .filter(|(_, d)| *d < POLE_REACH + f.radius())
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    pub(super) fn grab_pole(&mut self, i: usize, k: usize) {
        let p = self.poles[k];
        let f = &mut self.f[i];
        let off = [f.pos[0] - p[0], f.pos[2] - p[2]];
        f.pole = k as i8;
        f.pole_a = off[1].atan2(off[0]);
        // Swing the way the fighter was moving round the post.
        let tangent = [-off[1], off[0]];
        f.pole_dir = if f.vel[0] * tangent[0] + f.vel[2] * tangent[1] >= 0.0 { 1.0 } else { -1.0 };
        f.held_y = f.pos[1].max(p[1] + 40.0).min(p[1] + POLE_H - 60.0);
        f.hit_mask = 0;
        self.start_act(i, Act::Pole);
        self.ev.push(Ev::PoleGrab(i));
    }

    /// Swinging round a pole: the body circles the post, kicking whoever it sweeps through; jump (or the end of the
    /// swing) lets go and flies off along the swing.
    pub(super) fn step_pole(&mut self, i: usize, inp: &Input) -> bool {
        let k = self.f[i].pole;
        let Some(p) = (k >= 0).then(|| self.poles.get(k as usize).copied()).flatten() else {
            self.end_act(i);
            return false;
        };
        let r = POLE_R + self.f[i].radius() + 14.0;
        {
            let f = &mut self.f[i];
            f.pole_a += f.pole_dir * POLE_SPIN * DT;
            f.pos = [p[0] + f.pole_a.cos() * r, f.held_y, p[2] + f.pole_a.sin() * r];
            let t = [-f.pole_a.sin() * f.pole_dir, f.pole_a.cos() * f.pole_dir];
            f.vel = [t[0] * POLE_SPIN * r, 0.0, t[1] * POLE_SPIN * r];
            f.yaw = yaw_of(t);
            f.grounded = false;
        }
        // The kick: whoever is within a body's reach of the swinging fighter, once a swing.
        let me = self.f[i];
        for j in 0..self.n {
            if j == i || !self.f[j].alive || me.hit_mask & (1 << j) != 0 {
                continue;
            }
            let o = &self.f[j];
            if dist2(pos_of(&me), pos_of(o)) < me.radius() + o.radius() + 30.0 && (o.pos[1] - me.pos[1]).abs() < 130.0 {
                let dir = norm2([me.vel[0], me.vel[2]], [1.0, 0.0]);
                self.f[i].hit_mask |= 1 << j;
                self.ev.push(Ev::Punch { id: i, step: 2 });
                self.hit(j, i as i8, POLE_KICK.0, dir, POLE_KICK.1, POLE_KICK.2);
            }
        }
        if (inp.jump && self.f[i].act_t > 3) || self.f[i].act_t >= POLE_TICKS {
            let f = &mut self.f[i];
            let t = norm2([f.vel[0], f.vel[2]], dir_of(f.yaw));
            f.vel = [t[0] * POLE_LAUNCH, 620.0, t[1] * POLE_LAUNCH];
            f.pole = -1;
            f.jumps = 1;
            f.act = Act::Air;
            f.act_t = 0;
            f.cd_grab = 10;
            return true;
        }
        false
    }

    /// The round's timed events: the Power Star (announced, then falling on a marked spot) and the creeping edge.
    pub(super) fn step_round_events(&mut self) {
        let t = self.round_elapsed();
        let field = self.arena.ground.is_some();
        // The Power Star.
        if field && !self.star_done && t >= STAR_AT {
            self.star_done = true;
            let spot = self.star_spot();
            self.star_t = STAR_FALL;
            self.star_pos = spot;
            self.ev.push(Ev::StarWarn(spot));
        }
        if self.star_t > 0 {
            self.star_t -= 1;
            if self.star_t == 0 {
                let p = self.star_pos;
                self.spawn_item(ItemKind::Star, [p[0], p[1] + 30.0, p[2]], false);
                self.ev.push(Ev::StarLand(p));
            }
        }
        // The creeping edge.
        if field && !self.edge_on && t >= EDGE_AT - EDGE_WARN {
            self.edge_on = true;
            self.ev.push(Ev::EdgeWarn);
        }
        if self.edge_k() > 0.0 {
            for i in 0..self.n {
                let f = self.f[i];
                if !f.alive || !f.grounded || !self.in_edge(pos_of(&f)) {
                    continue;
                }
                let f = &mut self.f[i];
                f.hp -= EDGE_DPS * DT;
                f.edge_t = f.edge_t.saturating_add(1);
                if f.edge_t % 15 == 1 {
                    self.ev.push(Ev::EdgeHurt(i));
                }
                if self.f[i].hp <= 0.0 {
                    let by = self.f[i].last_hit_by;
                    self.ko(i, by);
                }
            }
        }
    }

    /// Where the star falls: the open middle if it is solid floor, else the gem spot nearest the middle.
    fn star_spot(&self) -> [f32; 3] {
        if let Some((top, _)) = self.arena.support(0.0, 0.0, 2000.0) {
            if self.arena.valid_spot([0.0, top, 0.0]) {
                return [0.0, top, 0.0];
            }
        }
        self.arena.gem_spots.iter().copied().min_by(|a, b| len2([a[0], a[2]]).total_cmp(&len2([b[0], b[2]]))).unwrap_or([0.0; 3])
    }

    /// The star is taken: most of a power form at once (gems carried are kept).
    pub(super) fn take_star(&mut self, i: usize) {
        let f = &mut self.f[i];
        f.power = f.power.max(POWER_SECS * STAR_POWER);
        f.transforms += 1;
        f.inv = f.inv.max(20);
        f.cd_s1 = 8;
        f.cd_s2 = 8;
        let pos = f.pos;
        self.ev.push(Ev::Transform { id: i, pos });
        self.ev.push(Ev::Nova { pos, r: 420.0 });
        self.shockwave(i, 420.0, 8.0, 700.0, 460.0);
    }
}
