//! Crowd Rush: A Hundred Marios' racing crowd let loose on the mountain path. The four players line up in the middle of
//! a pack of full-physics crowd racers (the same `MarioCrowd` racers, with their ledge jumps and their shoving) and run
//! the path up the mountain; every crowd Mario who reaches the top after you (or not at all) is a point. 40 seconds at
//! most; it ends once all four players are up.
use super::race::*;
use super::*;
use crate::experiments::crowd::CrowdLook;
use crate::experiments::mario_crowd::{CrowdMix, MarioCrowd, MarioCrowdOptions, Personality};
use jumpman_sim::collision::{CollisionWorld, SurfaceOptions};

pub const SECS: f32 = 40.0;
/// Crowd racers on the real course (and on a stand-in, where the tests run it many times).
pub const CROWD: usize = 26;
pub const CROWD_STAND_IN: usize = 8;

/// The crowd's caps and overalls: bright colours that are none of the four players'.
pub const CROWD_LOOKS: [CrowdLook; 6] = [
    CrowdLook { cap: 0xff6fb5, overalls: Some(0x5a2a7a) },
    CrowdLook { cap: 0x8c3fd9, overalls: Some(0x22222e) },
    CrowdLook { cap: 0x17b3a6, overalls: Some(0x1d3557) },
    CrowdLook { cap: 0xf2f2f2, overalls: Some(0x3b3b46) },
    CrowdLook { cap: 0xff8a1f, overalls: Some(0x4a2a12) },
    CrowdLook { cap: 0x9bdc3c, overalls: Some(0x2b4a1a) },
];

pub struct CrowdRush {
    pub race: Race,
    rng: Rng,
    field: Arc<Field>,
    bots: [bool; 4],
    pub crowd: MarioCrowd,
    /// When each crowd Mario reached the top, and how far up each one is.
    pub crowd_finish: Vec<Option<f32>>,
    pub crowd_best: Vec<f64>,
    hint: Vec<Option<usize>>,
}

/// A level collision floor for a stand-in disc (the crowd runs on real collision).
fn flat_world(field: &Field) -> Arc<CollisionWorld> {
    let (c, r) = (field.center, field.radius + 600.0);
    let mut w = CollisionWorld::default();
    w.add_quad([c[0] - r, c[1], c[2] - r], [c[0] - r, c[1], c[2] + r], [c[0] + r, c[1], c[2] + r], [c[0] + r, c[1], c[2] - r], &SurfaceOptions::default());
    w.finalize();
    Arc::new(w)
}

impl CrowdRush {
    pub fn new(seed: u64, active: [bool; 4], field: Arc<Field>) -> Self {
        let race = Race::new(active, &field, SECS, 1.0);
        let real = field.world.is_some() && field.route.len() >= 2;
        let world = field.world.as_ref().map_or_else(|| flat_world(&field), |w| w.0.clone());
        let route: Vec<[f64; 3]> = race.rail.points.iter().step_by(6).copied().chain(std::iter::once(*race.rail.points.last().unwrap())).collect();
        let opts = MarioCrowdOptions { world, route: Some(route), has_leader: false, coin_count: 0, center: race.rail.points[0], radius: 600.0, seed: seed as u32 | 1, single_lap: true };
        let mut crowd = MarioCrowd::new(opts, None, None);
        crowd.mix = CrowdMix::Race;
        // The pack: rows across the path ahead of the players, who start at its back and have to work their way through.
        let n = if real { CROWD } else { CROWD_STAND_IN };
        let spots: Vec<[f64; 3]> = (0..n)
            .map(|i| {
                let row = i / 5;
                let lat = (i % 5) as f64 - 2.0 + if row % 2 == 1 { 0.5 } else { 0.0 };
                // A stand-in's short track leaves no room to overtake a whole pack: there it starts level with the players.
                let back = if real { -130.0 * (row as f64 + 1.0) } else { 130.0 * (row as f64 - 0.5) };
                race.grid_spot(lat * 1.15, back)
            })
            .collect();
        let start = race.rail.at(0.0).tangent;
        let yaw = jumpman_sim::math::atan2s(start[1], start[0]) as f64;
        crowd.populate_at(&spots, Personality::Racer, yaw, None);
        CrowdRush { race, rng: Rng::new(seed), field, bots: [false; 4], crowd, crowd_finish: vec![None; n], crowd_best: vec![0.0; n], hint: vec![None; n] }
    }

    /// Crowd Marios each player has beaten so far (or for good, once they are up).
    pub fn beaten(&self, p: usize) -> usize {
        let mine = match self.race.finish[p] {
            Some(t) => (2.0, -(t as f64)),
            None => (0.0, self.race.best[p]),
        };
        (0..self.crowd_best.len())
            .filter(|&i| {
                let theirs = match self.crowd_finish[i] {
                    Some(t) => (2.0, -(t as f64)),
                    None => (0.0, self.crowd_best[i]),
                };
                theirs < mine
            })
            .count()
    }
}

impl MiniGame for CrowdRush {
    fn start(&self, p: usize) -> [f64; 3] {
        self.race.start(p)
    }

    fn step(&mut self, dt: f32, bodies: &[Body; 4], _drives: &[Drive; 4]) {
        if self.race.done() {
            return;
        }
        self.race.step(dt, bodies, &self.field, self.bots);
        self.crowd.update(None);
        let end = self.race.rail.at(self.race.total()).point;
        let total = self.race.total();
        for (i, a) in self.crowd.agents.iter_mut().enumerate() {
            let pos = a.body.runtime.pos;
            // The players are the heavier bodies: a crowd Mario standing in one is shoved aside.
            for p in self.race.r.ids() {
                let b = bodies[p].pos;
                let d = hdist(pos, b);
                if d < 2.0 * BODY_R && (pos[1] - b[1]).abs() < 100.0 {
                    let dir = toward(b, pos).unwrap_or([1.0, 0.0]);
                    let push = 2.0 * BODY_R - d;
                    let m = &mut a.body.runtime;
                    let q = [m.pos[0] + dir[0] * push, m.pos[1], m.pos[2] + dir[1] * push];
                    if m.world.find_floor(q[0], q[1] + 100.0, q[2]).surface.is_some() {
                        m.pos[0] = q[0];
                        m.pos[2] = q[2];
                    }
                }
            }
            if self.crowd_finish[i].is_some() {
                continue;
            }
            let hit = self.race.rail.nearest(&pos, self.hint[i], 40);
            self.hint[i] = Some(hit.index);
            if hdist(pos, hit.point) < 700.0 && hit.s > self.crowd_best[i] && hit.s < self.crowd_best[i] + 500.0 {
                self.crowd_best[i] = hit.s;
            }
            let route_done = self.crowd.route.as_ref().is_some_and(|r| a.waypoint >= r.len());
            if route_done || self.crowd_best[i] >= total - 160.0 || hdist(pos, end) < 160.0 && (pos[1] - end[1]).abs() < 260.0 {
                self.crowd_best[i] = total;
                self.crowd_finish[i] = Some(self.race.t);
            }
        }
    }

    fn bot(&mut self, p: usize, lvl: Level, bodies: &[Body; 4]) -> Drive {
        self.bots[p] = true;
        self.race.bot(p, lvl, &bodies[p], &self.field, &mut self.rng)
    }

    fn events(&mut self) -> Vec<MiniEv> {
        let mut evs = std::mem::take(&mut self.race.evs);
        for (kind, pos) in self.crowd.take_fx() {
            if kind == "bonk" || kind == "punch" {
                evs.push(MiniEv::Cue { kind, pos });
            }
        }
        evs
    }

    fn done(&self) -> bool {
        self.race.done()
    }

    fn time_left(&self) -> f32 {
        (self.race.secs - self.race.t).max(0.0)
    }

    /// Crowd Marios beaten, plus a share of a point for how far up the course (the tie-break between players).
    fn scores(&self) -> [f32; 4] {
        let mut s = [0.0f32; 4];
        for p in 0..4 {
            s[p] = self.beaten(p) as f32 + if self.race.finished(p) { 0.99 - self.race.finish[p].unwrap_or(0.0) / 1000.0 } else { self.race.share(p) as f32 * 0.9 };
        }
        self.race.r.mask(s)
    }

    fn view(&self) -> View {
        View::Chase
    }

    fn chase(&self, pos: [f64; 3]) -> Option<(usize, [f64; 2])> {
        Some((self.race.leader(), self.race.heading(pos)))
    }

    fn crowd_mut(&mut self) -> Option<&mut MarioCrowd> {
        Some(&mut self.crowd)
    }

    fn scene(&self, out: &mut Stage) {
        let end = self.race.rail.at(self.race.total()).point;
        out.star_at = Some([end[0], end[1] + 170.0 + 15.0 * (self.race.t * 3.0).sin() as f64, end[2]]);
        out.star_scale = 1.6;
        out.shape_w(Sh::Disc, [end[0], end[1] + 2.0, end[2]], [2.4, 0.06, 2.4], 0xffffff);
        out.shape_w(Sh::Disc, [end[0], end[1] + 5.0, end[2]], [2.0, 0.06, 2.0], 0xffd21f);
        let from = self.race.r.ids().filter(|&p| !self.race.finished(p)).map(|p| self.race.best[p]).fold(f64::MAX, f64::min);
        self.race.studs(out, if from == f64::MAX { self.race.total() } else { from }, 420.0, self.race.t, 0xffd21f);
        for p in self.race.r.ids() {
            out.tags[p] = format!("{} beaten", self.beaten(p));
        }
        if self.race.t < 1.2 {
            out.banner = "BEAT THE CROWD!".into();
        } else if self.time_left() < 5.0 {
            out.banner = format!("{}", self.time_left().ceil() as i32);
        }
    }
}
