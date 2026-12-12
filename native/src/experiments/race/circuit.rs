//! Event progression and the two elevated courses. All distances are in simulation units.
use super::super::geometry::add_face;
use super::*;
use jumpman_sim::collision::SurfaceOptions;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Stage {
    #[default]
    Climb,
    Descent,
    Roofs,
    Gauntlet,
}
impl Stage {
    pub const ALL: [Self; 4] = [Self::Climb, Self::Descent, Self::Roofs, Self::Gauntlet];
    pub fn title(self) -> &'static str {
        match self {
            Self::Climb => "Summit Climb",
            Self::Descent => "Boulder Rush",
            Self::Roofs => "Rooftop Rally",
            Self::Gauntlet => "Skyline Gauntlet",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            Self::Climb => "Beat seven rivals up the mountain. Win to unlock a faster class.",
            Self::Descent => "Race downhill. Dodge the rolling rocks and cut inside the pack.",
            Self::Roofs => "Follow gold around the rooftops or jump the gaps on the purple route.",
            Self::Gauntlet => "Time the swinging gates. Purple bridges move or drop away.",
        }
    }
    pub fn sky(self) -> bool {
        matches!(self, Self::Roofs | Self::Gauntlet)
    }
    pub fn key(self, key: &str) -> String {
        if self == Self::Climb {
            key.into()
        } else {
            format!("{key}.track{}", self as usize)
        }
    }
}
pub(super) const POINTS: [u8; 8] = [15, 12, 10, 8, 6, 4, 2, 1];
#[derive(Default, Clone, Debug)]
pub(super) struct Cup {
    pub points: [u8; 8],
    pub wins: [u8; 8],
    pub rounds: usize,
}

impl Cup {
    // Photo finish for a tied cup: most wins, then the order in the most recent race.
    pub fn score(&mut self, order: &[usize]) -> Vec<usize> {
        self.rounds += 1;
        for (&i, p) in order.iter().zip(POINTS) {
            self.points[i] += p;
        }
        self.wins[order[0]] += 1;
        let mut ranked = order.to_vec();
        ranked.sort_by_key(|&i| std::cmp::Reverse((self.points[i], self.wins[i])));
        ranked
    }
}

pub(super) const Y: f64 = 5600.;
#[derive(Clone, Copy, Debug)]
pub(super) struct Slab {
    pub x: f64,
    pub z: f64,
    pub length: f64,
    pub width: f64,
}
impl Slab {
    fn floor(self, world: &mut CollisionWorld, y: f64) {
        let (a, b, c, d) = (
            self.x - self.length / 2.,
            self.x + self.length / 2.,
            self.z - self.width / 2.,
            self.z + self.width / 2.,
        );
        add_face(
            world,
            &[[a, y, c], [a, y, d], [b, y, d], [b, y, c]],
            [0., 1., 0.],
            &mut vec![],
            &SurfaceOptions::default(),
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Crossing {
    Jump,
    Shuttle,
    Trap,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Fork {
    pub x: f64,
    pub side: f64,
    pub kind: Crossing,
    pub begin: f64,
    pub end: f64,
}

impl Fork {
    pub fn gap(self) -> f64 {
        match self.kind {
            Crossing::Jump => 400.,
            Crossing::Shuttle => 1480.,
            Crossing::Trap => 1740.,
        }
    }
    pub fn platform(self, tick: f64) -> Option<(Slab, f64)> {
        let (z, y) = match self.kind {
            Crossing::Jump => return None,
            Crossing::Shuttle => (470. * (tick * 0.046).sin(), Y),
            Crossing::Trap => {
                let phase = tick % 146.;
                let drop = ((phase - 87.) / 12.).clamp(0., 1.).min(((146. - phase) / 14.).clamp(0., 1.));
                (0., Y - 1150. * drop)
            }
        };
        Some((
            Slab {
                x: self.x,
                z,
                length: self.gap() + 4.,
                width: 510.,
            },
            y,
        ))
    }
    pub fn inside(self, p: V3) -> bool {
        (p[0] - self.x).abs() < 1800. && p[2] * self.side < 480.
    }
    pub fn project(self, p: V3) -> RailHit {
        let t = ((p[0] - self.x + 1800.) / 3600.).clamp(0., 1.);
        RailHit {
            s: self.begin + (self.end - self.begin) * t,
            point: [p[0], Y, 0.],
            tangent: [1., 0.],
            index: 0,
        }
    }
}
#[derive(Default)]
pub(super) struct Skyline {
    pub roofs: Vec<Slab>,
    pub forks: Vec<Fork>,
    pub base: CollisionWorld,
}
impl Skyline {
    pub fn build(stage: Stage) -> (Self, RaceCourse) {
        let mut sky = Self {
            base: CollisionWorld::new(1024., 1e8),
            ..Default::default()
        };
        let mut route = vec![[0., Y, 0.]];
        let mut start = -700.;
        let (length, layout): (f64, &[(f64, f64, Crossing)]) = if stage == Stage::Roofs {
            (24500., &[(5800., 1., Crossing::Jump), (15900., -1., Crossing::Jump)])
        } else {
            (
                28800.,
                &[(5500., -1., Crossing::Shuttle), (14400., 1., Crossing::Trap), (23200., -1., Crossing::Jump)],
            )
        };
        for &(x, side, kind) in layout {
            let fork = Fork {
                x,
                side,
                kind,
                begin: 0.,
                end: 0.,
            };
            let z = side * 2250.;
            // A generous, continuous outside path. The narrow inside cut saves two corners.
            let a = x - 1800.;
            let b = x + 1800.;
            sky.roofs.push(Slab {
                x: (start + a) / 2.,
                z: 0.,
                length: a - start + 100.,
                width: 1460.,
            });
            for sx in [a, b] {
                sky.roofs.push(Slab {
                    x: sx,
                    z: z / 2.,
                    length: 1230.,
                    width: 2250. + 1220.,
                });
            }
            sky.roofs.push(Slab {
                x,
                z,
                length: 2400.,
                width: 1220.,
            });
            let ledge = 1800. - fork.gap() / 2.;
            for sign in [-1., 1.] {
                sky.roofs.push(Slab {
                    x: x + sign * (1800. - ledge / 2.),
                    z: 0.,
                    length: ledge,
                    width: 660.,
                });
            }
            route.extend([
                [a - 520., Y, 0.],
                [a, Y, side * 380.],
                [a, Y, z - side * 420.],
                [a + 420., Y, z],
                [b - 420., Y, z],
                [b, Y, z - side * 420.],
                [b, Y, side * 380.],
                [b + 520., Y, 0.],
            ]);
            start = b;
            sky.forks.push(fork);
        }
        sky.roofs.push(Slab {
            x: (start + length + 800.) / 2.,
            z: 0.,
            length: length + 900. - start,
            width: 1460.,
        });
        route.push([length, Y, 0.]);
        let route = densify(&route, 160.);
        let rail = RailPath::new(&route);
        for f in &mut sky.forks {
            f.begin = rail.nearest(&[f.x - 1800., Y, 0.], None, 0).s;
            f.end = rail.nearest(&[f.x + 1800., Y, 0.], None, 0).s;
        }
        for &s in &sky.roofs {
            s.floor(&mut sky.base, Y);
        }
        // The movement engine expects a floor below a jump, even over a void.
        Slab {
            x: length / 2.,
            z: 0.,
            length: length + 10000.,
            width: 15000.,
        }
        .floor(&mut sky.base, Y - 1800.);
        (sky, RaceCourse { route, lifts: vec![] })
    }
    pub fn world(&self, tick: u32) -> Arc<CollisionWorld> {
        let mut w = self.base.clone();
        for f in &self.forks {
            if let Some((s, y)) = f.platform(tick as f64) {
                s.floor(&mut w, y);
            }
        }
        Arc::new(w)
    }
    pub fn cut(&self, p: V3) -> Option<Fork> {
        self.forks.iter().copied().find(|f| f.inside(p))
    }
    pub fn hint(&self, p: V3, tick: u32) -> Option<String> {
        let f = self.forks.iter().find(|f| (0.0..3100.).contains(&(f.x - p[0])) && (p[2] * f.side) < 550.)?;
        let text = match f.kind {
            Crossing::Jump if f.x - p[0] > 1700. => "PURPLE   /   Jump shortcut",
            Crossing::Jump if f.x - p[0] < 990. => "JUMP THE GAP",
            Crossing::Jump => return None,
            Crossing::Trap if tick % 146 >= 87 => "BRIDGE DOWN",
            Crossing::Trap if tick % 146 >= 47 => "BRIDGE DROPPING!",
            Crossing::Trap => "RED BRIDGE   /   Cross now",
            Crossing::Shuttle => "MOVING BRIDGE   /   Time your jump",
        };
        Some(text.into())
    }

    pub fn move_bridges(&self, m: &mut jumpman_sim::mario_runtime::MarioRuntime, tick: u32) {
        if tick == 0 || m.action & jumpman_sim::state::ACT_FLAG_AIR != 0 || (m.pos[1] - Y).abs() > 3. {
            return;
        }
        for f in self.forks.iter().filter(|f| f.kind == Crossing::Shuttle) {
            let (old, _) = f.platform((tick - 1) as f64).unwrap();
            if (m.pos[0] - old.x).abs() < old.length / 2. - 2. && (m.pos[2] - old.z).abs() <= old.width / 2. {
                m.pos[2] += f.platform(tick as f64).unwrap().0.z - old.z;
            }
        }
    }
    pub fn hit(&self, rail: &RailPath, p: V3) -> RailHit {
        if let Some(f) = self.cut(p) {
            let mut h = f.project(p);
            h.index = rail.at(h.s).index;
            h
        } else {
            rail.nearest(&p, None, 0)
        }
    }
}

impl SummitRaceExperiment {
    pub(super) fn load_stage(&mut self, host: &mut Host) {
        if let Some(mut crowd) = self.crowd.take() {
            crowd.dispose(host);
        }
        self.track.clear(host);
        self.sky = None;
        host.restore_mario_world();
        let course = if self.stage.sky() {
            let (sky, course) = Skyline::build(self.stage);
            let spawn = jumpman_sim::mario_runtime::SpawnPoint {
                action: None,
                pos: course.route[0],
                face_yaw: 16384.,
            };
            host.set_mario_world(sky.world(0), spawn, -1600.);
            self.sky = Some(sky);
            course
        } else {
            let mut c = race_course(&host.course_world());
            if self.stage == Stage::Descent {
                c.route.reverse();
                c.lifts = c.lifts.into_iter().rev().map(|(a, b)| (b, a)).collect();
            }
            c
        };
        self.records = load_records(self.stage);
        self.best = store::get_f64(&self.stage.key(BEST_KEY)).filter(|b| *b > 0.).unwrap_or(f64::INFINITY);
        let rail = RailPath::new(&course.route);
        self.lifts = lift_spans(&rail, &course.lifts);
        self.track.spawn(host, self.stage, &rail, self.sky.as_ref(), &self.lifts);
        let opts = MarioCrowdOptions {
            world: host.sim.mario.world.clone(),
            route: None,
            has_leader: true,
            coin_count: 0,
            center: [0.; 3],
            radius: 6000.,
            seed: 0x5eed,
            single_lap: true,
        };
        let meta = self.clips.clone();
        let mut crowd = MarioCrowd::new(opts, meta, Some(host));
        crowd.route = Some(course.route);
        self.rail = Some(rail);
        self.crowd = Some(crowd);
        self.intro = true;
        self.intro_t = 0.;
        self.restart(host);
    }

    pub(super) fn select_event(&mut self, host: &mut Host) {
        if self.state == RaceState::Finished || self.cup.as_ref().is_some_and(|c| c.rounds > 0) {
            self.cup = Some(Cup::default());
            self.stage = Stage::Climb;
        } else if self.cup.is_some() {
            self.cup = None;
            self.stage = Stage::Climb;
        } else if (self.stage as usize) + 1 < self.unlocked {
            self.stage = Stage::ALL[self.stage as usize + 1];
        } else {
            self.stage = Stage::Climb;
            self.cup = Some(Cup::default());
        }
        self.load_stage(host);
    }

    pub(super) fn advance(&mut self, host: &mut Host) {
        if let Some(cup) = &mut self.cup {
            if cup.rounds == Stage::ALL.len() {
                *cup = Cup::default();
            }
            self.stage = Stage::ALL[cup.rounds];
            self.load_stage(host);
        } else {
            self.restart(host);
        }
    }

    pub(super) fn course_effects(&mut self, host: &mut Host) {
        let rail = self.rail.as_ref().unwrap();
        let mut feedback = None;
        for (i, r) in self.runners.iter_mut().enumerate() {
            if r.finish_ticks.is_some() || r.ride.is_some_and(|ride| ride.carrying()) {
                continue;
            }
            let rival = if i > 0 {
                Some(&mut self.crowd.as_mut().unwrap().agents[i - 1].body)
            } else {
                None
            };
            let m = match rival {
                Some(ref a) => &a.runtime,
                None => &host.sim.mario,
            };
            let h = self
                .sky
                .as_ref()
                .map_or_else(|| rail.nearest(&m.pos, r.hit.map(|h| h.index), 60), |s| s.hit(rail, m.pos));
            if let Some(at) = r.pace.rescue(rail, self.sky.as_ref(), m.pos, h) {
                let yaw = atan2s(at.tangent[1], at.tangent[0]) as f64;
                r.hit = Some(at);
                r.brain.lifted(rail, at.s);
                let mut pos = at.point;
                pos[1] += 120.;
                if let Some(a) = rival {
                    a.teleport(pos, Some(yaw));
                } else {
                    host.place_mario(pos, Some(yaw));
                    if let Some(b) = &mut self.auto {
                        b.lifted(rail, at.s);
                    }
                    self.chase.reset();
                    feedback = Some("BACK ON TRACK");
                }
            } else {
                let m = match rival {
                    Some(a) => &mut a.runtime,
                    None => &mut host.sim.mario,
                };
                let call = r.pace.update(m, h, &self.track.marks, self.race_ticks);
                if i == 0 {
                    feedback = call;
                }
            }
        }
        if let Some(call) = feedback {
            host.fx(if self.runners[0].pace.boosting() { "coin" } else { "bonk" }, host.sim.mario.pos);
            self.show_sub(host, call, 1.05);
        }
    }
}

pub(super) fn rival_style(class: RaceClass, i: usize) -> RivalSkill {
    let mut s = class.skill(i);
    match i {
        1 | 4 => s.long_jump *= 1.45,
        2 | 5 => {
            s.rough = match class {
                RaceClass::Rookie => 0.,
                RaceClass::Pro => 0.025,
                RaceClass::Champion => 0.055,
            }
        }
        0 | 6 => {
            s.long_jump *= 0.55;
            s.rough = 0.;
        }
        _ => {}
    }
    s
}

/// Shortcuts are an explicit decision before the fork. A miss sends the racer around the safe side.
pub(super) fn shortcut(sky: &Skyline, view: &RacerView, brain: &mut RivalBrain, pace: &Pace, mag: f64) -> Option<Steer> {
    let p = view.pos;
    let f = sky
        .forks
        .iter()
        .find(|f| p[0] >= f.x - 2600. && p[0] < f.x + 2140. && pace.missed != Some(f.x) && f.kind == Crossing::Jump)?;
    let dx = f.x - p[0];
    let mut input = DriveInput {
        yaw: Some(atan2s(-p[2], 310.) as f64),
        mag: Some(if dx < 840. { 64. } else { mag }),
        ..Default::default()
    };
    input.jump = view.grounded && dx < 325. && dx > 180.;
    input.hold_a = input.jump || !view.grounded;
    let s = f.project(p).s;
    brain.s = s;
    brain.best_s = s;
    brain.hint = None;
    brain.stall = 0;
    brain.crouched = false;
    Some(Steer { input, respawn: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn points_follow_rival_identity_and_ties_use_wins_then_last_finish() {
        let mut c = Cup::default();
        let a = [0, 1, 2, 3, 4, 5, 6, 7];
        let b = [1, 0, 2, 3, 4, 5, 6, 7];
        assert_eq!(c.score(&a), a);
        assert_eq!(c.score(&b), b);
        c.score(&a);
        c.score(&a);
        assert_eq!(c.rounds, 4);
        assert_eq!(c.points, [57, 51, 40, 32, 24, 16, 8, 4]);
        assert_eq!(c.wins, [3, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(Stage::Climb.key(CLASS_KEY), CLASS_KEY);
        assert_ne!(Stage::Gauntlet.key(CLASS_KEY), Stage::Roofs.key(CLASS_KEY));
    }

    #[test]
    fn moving_bridges_match_their_collision_and_the_outer_line_is_always_open() {
        for stage in [Stage::Roofs, Stage::Gauntlet] {
            let (s, c) = Skyline::build(stage);
            let rail = RailPath::new(&c.route);
            for p in &rail.points {
                assert_eq!(s.base.find_floor(p[0], Y + 100., p[2]).height, Y, "hole at {p:?}");
            }
            for f in &s.forks {
                assert!(f.end - f.begin > 5700.);
                for tick in 0..146 {
                    let w = s.world(tick);
                    let (z, y) = f.platform(tick as f64).map_or((0., Y - 1800.), |(slab, y)| (slab.z, y));
                    assert!((w.find_floor(f.x, Y + 100., z).height - y).abs() < 1.1);
                }
            }
        }
    }

    fn race_time(stage: Stage, fast: bool) -> u32 {
        let (s, c) = Skyline::build(stage);
        let rail = RailPath::new(&c.route);
        let mut brain = RivalBrain::default();
        let mut rng = BrainRng::new(44);
        let mut body = CrowdMario::new(
            s.world(0),
            jumpman_sim::mario_runtime::SpawnPoint {
                action: None,
                pos: [32., Y, 0.],
                face_yaw: 16384.,
            },
            None,
        );
        let pace = Pace::default();
        for t in 0..2000 {
            let m = &body.runtime;
            let v = RacerView {
                pos: m.pos,
                grounded: m.action & jumpman_sim::state::ACT_FLAG_AIR == 0,
                forward_vel: m.forward_vel,
                against_wall: false,
                stunned: false,
            };
            let cut = if fast { shortcut(&s, &v, &mut brain, &pace, 64.) } else { None };
            let steer = cut.unwrap_or_else(|| {
                brain.steer(
                    &v,
                    &rail,
                    RivalSkill {
                        mag: 64.,
                        long_jump: 0.,
                        rough: 0.,
                    },
                    &[],
                    brain.s,
                    &mut rng,
                )
            });
            assert!(steer.respawn.is_none(), "stall at {:?}", v.pos);
            body.drive(&steer.input);
            let p = body.pos();
            assert!(p[1] >= Y - 30., "fell at {p:?} tick {t}");
            if at_finish(rail.total, &s.hit(&rail, p), &p) {
                return t;
            }
        }
        panic!("never finished");
    }
    #[test]
    fn both_paths_finish_and_a_clean_jump_saves_two_seconds() {
        for stage in [Stage::Roofs, Stage::Gauntlet] {
            let safe = race_time(stage, false);
            let fast = race_time(stage, true);
            eprintln!("{stage:?}: outside {safe} ticks, shortcut {fast} ticks");
            assert!(safe >= fast + 60);
        }
    }

    #[test]
    fn missing_a_gap_returns_you_before_the_fork_once() {
        let (s, c) = Skyline::build(Stage::Roofs);
        let rail = RailPath::new(&c.route);
        let f = s.forks[0];
        let mut pace = Pace::default();
        let p = [f.x, Y - 500., 0.];
        let h = s.hit(&rail, p);
        assert!(pace.rescue(&rail, Some(&s), p, h).unwrap().s < f.begin);
        assert!(pace.rescue(&rail, Some(&s), p, h).is_none());
        assert_eq!(pace.missed, Some(f.x));
    }
}
