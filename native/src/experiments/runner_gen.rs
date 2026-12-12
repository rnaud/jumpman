//! `runnerGen.ts`: the endless runner's pure, deterministic track generator.
//!
//! The track runs along +X as a chain of segments; each starts where the last ended, so the
//! course is continuous by construction. Every gap and step is clamped against Mario's measured
//! running jump.
use jumpman_sim::math::js_round;

/// Measured with MarioRuntime at full run speed (see the test below).
pub const RUNNING_JUMP_DISTANCE: f64 = 841.0;
pub const RUNNING_JUMP_HEIGHT: f64 = 335.0;
/// Longest gap, easy -> hard.
pub const GAP_LIMIT: [f64; 2] = [260.0, 460.0];
/// Highest step up onto the next floor.
pub const RISE_LIMIT: [f64; 2] = [90.0, 160.0];
/// Hurdles must clear with a plain jump.
pub const HURDLE_LIMIT: f64 = 110.0;
pub const LANES: [f64; 3] = [-300., 0., 300.];
pub const GATE_CLEARANCE: f64 = 118.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Floor,
    Hurdle,
    Gate,
    Pillar,
    Bridge,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub kind: BlockKind,
    pub x0: f64,
    pub x1: f64,
    /// Centre and width across Z.
    pub z: f64,
    pub width: f64,
    /// Top surface height and thickness below it.
    pub top: f64,
    pub height: f64,
    pub theme: usize,
}

/// A boulder that rolls back and forth across the track.
#[derive(Clone, Debug)]
pub struct Hazard {
    pub x: f64,
    pub top: f64,
    pub radius: f64,
    /// Half the sweep across Z, and the sweep period in ticks.
    pub sweep: f64,
    pub period: f64,
    pub phase: f64,
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub index: usize,
    pub kind: &'static str,
    pub difficulty: f64,
    pub theme: usize,
    /// The speed multiplier the runner has at the segment's start ([`speed_at`]).
    pub speed: f64,
    pub blocks: Vec<Block>,
    pub coins: Vec<[f64; 3]>,
    pub hazards: Vec<Hazard>,
    pub start: f64,
    pub end: f64,
    pub exit_top: f64,
}

/// The themed sections: name and the segment each starts at within a [`THEME_CYCLE`]-segment loop (the run goes back to
/// the grass after the sky, a little harder and faster each time round).
pub const THEMES: [(&str, usize); 3] = [("Grass Run", 0), ("Desert Fort", 12), ("Rainbow Sky", 26)];
pub const THEME_CYCLE: usize = 40;

/// The run speeds up with distance, quickly at first and then less and less (Canabalt): a multiplier on Mario's own
/// running speed, from 1 at the start towards [`SPEED_MAX`], never above it.
pub const SPEED_MAX: f64 = 1.55;
/// Metres over which the speed covers about 63% of its rise.
pub const SPEED_SCALE: f64 = 800.0;

pub fn speed_at(metres: f64) -> f64 {
    1.0 + (SPEED_MAX - 1.0) * (1.0 - (-metres.max(0.0) / SPEED_SCALE).exp())
}

/// The widest gap at difficulty `d` for a runner at speed multiplier `speed`: the extra speed carries a jump that much
/// further (the air time is SM64's own), so the limit grows with it and stays the same share of the jump.
pub fn max_gap_at(d: f64, speed: f64) -> f64 {
    max_gap(d) * speed.clamp(1.0, SPEED_MAX)
}

/// Mulberry32, exactly as in the TS (`Math.imul` = wrapping 32-bit multiply).
pub fn rng(seed: f64) -> impl FnMut() -> f64 {
    let s = (seed.rem_euclid(4294967296.0)) as u32;
    let mut state: u32 = if s == 0 { 0x2545f491 } else { s };
    move || {
        state = state.wrapping_add(0x6d2b79f5);
        let mut t = state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
}

/// About a minute and three quarters of running from gentle to hardest (a 55-segment ramp left the first two minutes flat:
/// a walk bot that only taps jump ran 200 m without a fall).
pub fn difficulty_at(index: usize) -> f64 {
    ((index as f64 - 2.0) / 40.0).clamp(0.0, 1.0)
}

pub fn theme_at(index: usize) -> usize {
    let index = index % THEME_CYCLE;
    let mut theme = 0;
    for (i, (_, from)) in THEMES.iter().enumerate() {
        if index >= *from {
            theme = i;
        }
    }
    theme
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
pub fn max_gap(d: f64) -> f64 {
    lerp(GAP_LIMIT[0], GAP_LIMIT[1], d)
}
pub fn max_rise(d: f64) -> f64 {
    lerp(RISE_LIMIT[0], RISE_LIMIT[1], d)
}

const WIDE: f64 = 1100.0;

pub struct RunnerTrack {
    segments: Vec<Segment>,
    pub seed: f64,
    pub origin_x: f64,
    pub origin_top: f64,
}

impl RunnerTrack {
    pub fn new(seed: f64, origin_x: f64, origin_top: f64) -> Self {
        Self { segments: vec![], seed, origin_x, origin_top }
    }

    pub fn segment(&mut self, index: usize) -> &Segment {
        while self.segments.len() <= index {
            let next = self.build(self.segments.len());
            self.segments.push(next);
        }
        &self.segments[index]
    }

    fn build(&self, index: usize) -> Segment {
        let mut random = rng(self.seed * 92821.0 + index as f64 * 68917.0);
        let previous = if index > 0 { self.segments.get(index - 1) } else { None };
        let start = previous.map_or(self.origin_x, |p| p.end);
        let top = previous.map_or(self.origin_top, |p| p.exit_top);
        let difficulty = difficulty_at(index);
        let theme = theme_at(index);
        // The speed the runner will have here: gaps widen with it (the jump carries further) and obstacle stretches lengthen
        // with it (the same time to react between them, whatever the speed).
        let speed = speed_at((start - self.origin_x) / 100.0);
        let mut seg = Segment { index, kind: "run", difficulty, theme, speed, blocks: vec![], coins: vec![], hazards: vec![], start, end: start, exit_top: top };

        macro_rules! range {
            ($a:expr, $b:expr) => {{
                let (a, b): (f64, f64) = ($a, $b);
                a + (b - a) * random()
            }};
        }
        let floor = |seg: &mut Segment, x0: f64, x1: f64, floor_top: f64, z: f64, width: f64, kind: BlockKind| {
            seg.blocks.push(Block { kind, x0, x1, z, width, top: floor_top, height: if kind == BlockKind::Bridge { 40.0 } else { 260.0 }, theme });
        };
        let coin_line = |seg: &mut Segment, x0: f64, x1: f64, y: f64, z: f64, count: usize| {
            for i in 0..count {
                seg.coins.push([x0 + (x1 - x0) * (i as f64 + 0.5) / count as f64, y + 90.0, z]);
            }
        };
        // Gap before the next floor, clamped to reach.
        let gap = |want: f64| (want * speed).min(max_gap_at(difficulty, speed));
        let rise = |want: f64| want.clamp(-260.0, max_rise(difficulty).max(-260.0)).min(want.max(-260.0));

        let mut x = start;
        let mut y = top;
        // Teach one decision at a time before mixing moves in the seeded course.
        let table = [
            ("run", 1.2 - difficulty * 0.8),
            ("gap", 2.0),
            ("hurdles", 1.25),
            ("gates", 1.25),
            ("switchback", 0.6 + difficulty),
            ("slalom", 1.2 + difficulty),
            ("narrow", 0.6 + difficulty * 1.4),
            ("stairs", 1.0),
            ("split", 0.4 + difficulty * 1.2),
            ("islands", 0.5 + difficulty * 1.5),
            ("boulders", if difficulty > 0.15 { 0.6 + difficulty * 1.6 } else { 0.0 }),
        ];
        let total: f64 = table.iter().map(|(_, w)| w).sum();
        let mut roll = random() * total;
        let mut kind = table[0].0;
        for (name, weight) in &table {
            roll -= weight;
            if roll < 0.0 {
                kind = name;
                break;
            }
        }
        seg.kind = match index {
            0 => "start",
            1 => "dodge",
            2 => "jump",
            3 => "slide",
            _ => kind,
        };

        match seg.kind {
            "start" => {
                floor(&mut seg, x - 1200.0, x + 1800.0, y, 0.0, WIDE, BlockKind::Floor);
                coin_line(&mut seg, x + 420.0, x + 1650.0, y, 0.0, 5);
                x += 1800.0;
            }
            "run" => {
                let length = range!(1600.0, 2400.0);
                floor(&mut seg, x, x + length, y, 0.0, WIDE, BlockKind::Floor);
                let lane = LANES[(random() * 3.) as usize];
                coin_line(&mut seg, x + 300.0, x + length - 300.0, y, lane, 6);
                x += length;
            }
            "gap" => {
                let g = gap(range!(220.0, 300.0 + difficulty * 260.0));
                let r = rise(range!(-120.0, 80.0 + difficulty * 80.0));
                // Coins arc over the gap to show the jump.
                for i in 0..4 {
                    let t = (i as f64 + 0.5) / 4.0;
                    seg.coins.push([x + g * t, y + r.max(0.0) * t + 120.0 + (t * std::f64::consts::PI).sin() * 180.0, 0.0]);
                }
                x += g;
                y += r;
                let length = range!(1000.0, 1450.0) * speed;
                floor(&mut seg, x, x + length, y, 0.0, WIDE, BlockKind::Floor);
                x += length;
            }
            "dodge" | "jump" | "slide" | "hurdles" | "gates" | "switchback" | "slalom" => {
                let lesson = index <= 3;
                let count = if lesson { 1 } else if seg.kind == "slalom" { 3 } else { 2 };
                let spacing = if lesson { 1900. } else { lerp(1590., 1150., difficulty) } * speed;
                let length = spacing * count as f64 + if lesson { 0. } else { 750. * speed };
                floor(&mut seg, x, x + length, y, 0., WIDE, BlockKind::Floor);
                let side = if random() < 0.5 { 0 } else { 2 };
                for i in 0..count {
                    let cx = x + spacing * (i as f64 + 0.5);
                    let obstacle = match seg.kind {
                        "dodge" | "slalom" => BlockKind::Pillar,
                        "slide" | "gates" => BlockKind::Gate,
                        "switchback" if i == 1 => BlockKind::Gate,
                        _ => BlockKind::Hurdle,
                    };
                    match obstacle {
                        BlockKind::Pillar => {
                            // First dodge has two exits. Later rows leave a single coin-marked lane.
                            let safe = [side, 1, 2 - side][i];
                            for (lane, &z) in LANES.iter().enumerate() {
                                if lane == safe || (lesson && lane != 1) { continue; }
                                seg.blocks.push(Block { kind: obstacle, x0: cx - 70., x1: cx + 70., z,
                                    width: 266., top: y + 396., height: 396., theme });
                            }
                            coin_line(&mut seg, cx - spacing * 0.33, cx + spacing * 0.33, y, LANES[safe], 5);
                        }
                        BlockKind::Gate | BlockKind::Hurdle => {
                            let gate = obstacle == BlockKind::Gate;
                            let height = if gate { 296. } else { HURDLE_LIMIT };
                            let bottom = if gate { GATE_CLEARANCE } else { 0. };
                            seg.blocks.push(Block { kind: obstacle, x0: cx - 40., x1: cx + 40., z: 0.,
                                width: WIDE, top: y + bottom + height, height, theme });
                            for z in LANES {
                                // Elevated coins trace a jump, low coins lead under the hanging beam.
                                for j in -1..=1 {
                                    let h = if gate { 58. } else if j == 0 { 368. } else { 286. };
                                    seg.coins.push([cx + j as f64 * 205. * speed, y + h, z]);
                                }
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                x += length;
            }
            "boulders" => {
                // Boulders sweep across the track; time your run (or jump) past each.
                let length = range!(2200.0, 3000.0) * speed;
                floor(&mut seg, x, x + length, y, 0.0, WIDE, BlockKind::Floor);
                let count = 1 + (random() * (1.0 + difficulty * 2.5)).floor() as usize;
                for i in 0..count {
                    let bx = x + 600.0 + (length - 1000.0) * (i as f64 + 0.5) / count as f64;
                    seg.hazards.push(Hazard { x: bx, top: y, radius: 150.0, sweep: WIDE / 2.0 - 160.0, period: js_round(lerp(110.0, 70.0, difficulty)), phase: random() });
                    seg.coins.push([bx, y + 380.0, 0.0]);
                }
                x += length;
            }
            "narrow" => {
                let length = range!(1400.0, 2200.0);
                // Give both outer lanes time to cross before the floor narrows.
                floor(&mut seg, x, x + 960. * speed, y, 0., WIDE, BlockKind::Floor);
                x += 960. * speed;
                let width = lerp(420.0, 300.0, difficulty);
                let z = LANES[(random() * 3.) as usize];
                floor(&mut seg, x, x + length, y, z, width, BlockKind::Bridge);
                coin_line(&mut seg, x + 200.0, x + length - 200.0, y, z, 7);
                x += length;
            }
            "stairs" => {
                let steps = 3 + (random() * 3.0).floor() as usize;
                let up = random() < 0.65;
                for i in 0..steps {
                    // Change height before each stair after the first, never after the last.
                    if i > 0 {
                        y += if up { rise(range!(70.0, 130.0)) } else { -range!(80.0, 160.0) };
                    }
                    let length = range!(960., 1180.) * speed;
                    floor(&mut seg, x, x + length, y, 0.0, WIDE, BlockKind::Floor);
                    if i % 2 == 1 {
                        seg.coins.push([x + length / 2.0, y + 90.0, 0.0]);
                    }
                    x += length;
                }
            }
            "split" => {
                // Two lanes over the void; pick one, then they merge again.
                let length = range!(1600.0, 2400.0);
                floor(&mut seg, x, x + 960. * speed, y, 0., WIDE, BlockKind::Floor);
                x += 960. * speed;
                let width = lerp(400.0, 320.0, difficulty);
                floor(&mut seg, x, x + length, y, LANES[0], width, BlockKind::Bridge);
                floor(&mut seg, x, x + length, y, LANES[2], width, BlockKind::Bridge);
                let lane = if random() < 0.5 { LANES[0] } else { LANES[2] };
                coin_line(&mut seg, x + 200.0, x + length - 200.0, y, lane, 6);
                x += length;
            }
            "islands" => {
                let count = 3 + (random() * 3.0).floor() as usize;
                for _ in 0..count {
                    let g = gap(range!(180.0, 260.0 + difficulty * 200.0));
                    let r = rise(range!(-90.0, 60.0 + difficulty * 60.0));
                    seg.coins.push([x + g / 2.0, y + r.max(0.0) + 260.0, 0.0]);
                    x += g;
                    y += r;
                    // A full tap jump must land and rearm before the next edge.
                    let length = range!(950., 1200.) * speed;
                    floor(&mut seg, x, x + length, y, 0., WIDE, BlockKind::Floor);
                    x += length;
                }
            }
            _ => {}
        }
        seg.end = x;
        seg.exit_top = y;
        seg
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hop {
    pub gap: f64,
    pub rise: f64,
    pub difficulty: f64,
    pub speed: f64,
}

/// Every floor-to-floor transition along the centre-most path, for reachability tests.
pub fn floor_hops(segments: &[Segment]) -> Vec<Hop> {
    let mut floors: Vec<(&Block, f64, f64)> =
        segments.iter().flat_map(|seg| seg.blocks.iter().filter(|b| matches!(b.kind, BlockKind::Floor | BlockKind::Bridge)).map(move |b| (b, seg.difficulty, seg.speed))).collect();
    // Stable sort, as Array.prototype.sort.
    floors.sort_by(|p, q| p.0.x0.partial_cmp(&q.0.x0).unwrap());
    // Parallel split lanes share x-ranges; keep one per x-range.
    let mut chain: Vec<(&Block, f64, f64)> = vec![];
    for entry in floors {
        if let Some(last) = chain.last() {
            if (last.0.x0 - entry.0.x0).abs() < 1.0 {
                continue;
            }
        }
        chain.push(entry);
    }
    (1..chain.len())
        .map(|i| Hop { gap: chain[i].0.x0 - chain[i - 1].0.x1, rise: chain[i].0.top - chain[i - 1].0.top, difficulty: chain[i].1.max(chain[i - 1].1), speed: chain[i].2.max(chain[i - 1].2) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jumpman_sim::collision::{CollisionWorld, SurfaceOptions};
    use jumpman_sim::mario_runtime::{MarioRuntime, SpawnPoint};
    use jumpman_sim::state::*;
    use std::sync::Arc;

    /// A running single jump measured through the real MarioRuntime.
    fn measure_running_jump() -> (f64, f64) {
        let mut world = CollisionWorld::default();
        world.add_quad([-8000., 0., -8000.], [-8000., 0., 8000.], [8000., 0., 8000.], [8000., 0., -8000.], &SurfaceOptions::default());
        world.finalize();
        let mut m = MarioRuntime::new(Arc::new(world), SpawnPoint { action: None, pos: [0., 0., -7000.], face_yaw: 0.0 }, -1600.0);
        let forward = ControllerSnapshot { stick_x: 0.0, stick_y: 64.0, stick_mag: 64.0, ..Default::default() };
        for _ in 0..60 {
            m.step(&forward, 0x8000 as f64, false, false);
        }
        let start = m.pos[2];
        let mut peak = 0.0f64;
        for i in 0..120 {
            let air = m.action & ACT_FLAG_AIR != 0;
            let mut c = forward.clone();
            c.button_down = A_BUTTON;
            c.button_pressed = if i == 0 { A_BUTTON } else { 0 };
            m.step(&c, 0x8000 as f64, false, false);
            peak = peak.max(m.pos[1]);
            if air && m.action & ACT_FLAG_AIR == 0 {
                break;
            }
        }
        (m.pos[2] - start, peak)
    }

    fn segments(seed: f64, count: usize) -> Vec<Segment> {
        let mut track = RunnerTrack::new(seed, 0.0, 1000.0);
        (0..count).map(|i| track.segment(i).clone()).collect()
    }

    #[test]
    fn limits_stay_well_inside_marios_measured_running_jump() {
        let (distance, height) = measure_running_jump();
        assert!(distance > RUNNING_JUMP_DISTANCE * 0.95, "distance {distance}");
        assert!(height > RUNNING_JUMP_HEIGHT * 0.95, "height {height}");
        assert!(GAP_LIMIT[1] < distance * 0.6);
        assert!(RISE_LIMIT[1] < height * 0.55);
        assert!(HURDLE_LIMIT < height * 0.4);
    }

    #[test]
    fn opening_teaches_each_move_and_bridges_line_up_with_coin_paths() {
        for seed in 1..=24 {
            let course = segments(seed as f64, 80);
            assert_eq!(course[..4].iter().map(|s| s.kind).collect::<Vec<_>>(), ["start","dodge","jump","slide"]);
            for s in &course {
                for b in &s.blocks {
                    if matches!(b.kind, BlockKind::Bridge | BlockKind::Pillar) {
                        assert!(LANES.contains(&b.z));
                    }
                    if b.kind == BlockKind::Pillar {
                        assert!(s.coins.iter().any(|c| c[0] >= b.x0 && c[0] <= b.x1 && c[2] != b.z));
                    }
                }
                assert!(s.coins.iter().all(|coin| LANES.contains(&coin[2])));
            }
        }
    }

    #[test]
    fn is_continuous_and_deterministic_per_seed() {
        let (a, b, c) = (segments(11.0, 30), segments(11.0, 30), segments(12.0, 30));
        let key = |v: &[Segment]| v.iter().map(|s| (s.kind, s.start.to_bits(), s.end.to_bits())).collect::<Vec<_>>();
        assert_eq!(key(&a), key(&b));
        assert_ne!(a.iter().map(|s| s.kind).collect::<Vec<_>>(), c.iter().map(|s| s.kind).collect::<Vec<_>>());
        for i in 1..a.len() {
            assert_eq!(a[i].start, a[i - 1].end);
        }
    }

    #[test]
    fn never_asks_for_a_gap_or_step_mario_cannot_make() {
        for seed in 1..=40 {
            for hop in floor_hops(&segments(seed as f64, 40)) {
                assert!(hop.gap <= max_gap_at(hop.difficulty, hop.speed) + 1e-6, "seed {seed}: gap {}", hop.gap);
                assert!(hop.rise <= max_rise(hop.difficulty) + 1e-6, "seed {seed}: rise {}", hop.rise);
            }
        }
    }

    /// The speed curve: starts at 1, only ever rises, rises less and less (each 100 m adds less than the last), never
    /// passes the cap; and the widest gap it allows stays the same share of the (equally faster) running jump.
    #[test]
    fn the_speed_ramps_up_with_diminishing_steps_and_a_cap() {
        assert_eq!(speed_at(0.0), 1.0);
        assert_eq!(speed_at(-50.0), 1.0);
        let mut last = (speed_at(0.0), f64::INFINITY);
        for m in (100..=20000).step_by(100) {
            let s = speed_at(m as f64);
            let step = s - last.0;
            assert!(step > 0.0 || s >= SPEED_MAX - 1e-9, "{m} m: the speed rises");
            assert!(step <= last.1 + 1e-12, "{m} m: each step is no bigger than the last");
            assert!(s <= SPEED_MAX, "{m} m: capped");
            last = (s, step);
        }
        assert!(speed_at(1000.0) > 1.2 && speed_at(1000.0) < 1.4, "a kilometre in, noticeably faster: {}", speed_at(1000.0));
        for k in 0..=10 {
            let s = 1.0 + (SPEED_MAX - 1.0) * k as f64 / 10.0;
            assert!(max_gap_at(1.0, s) < RUNNING_JUMP_DISTANCE * s * 0.6, "at x{s:.2} the widest gap is under 60% of the jump");
        }
        assert_eq!(max_gap_at(1.0, 9.0), max_gap(1.0) * SPEED_MAX, "the gap never grows past the speed cap");
    }

    /// Far into a run (a few kilometres) the obstacle stretches have grown with the speed: slalom pillars stay as far
    /// apart in time as at the start.
    #[test]
    fn obstacles_spread_out_as_the_speed_grows() {
        let mut track = RunnerTrack::new(3.0, 0.0, 1000.0);
        let segs: Vec<Segment> = (0..160).map(|i| track.segment(i).clone()).collect();
        let late: Vec<&Segment> = segs.iter().filter(|s| s.speed > 1.4).collect();
        assert!(!late.is_empty(), "a long track reaches high speed");
        for s in late.iter().filter(|s| s.kind == "slalom") {
            assert!(s.end - s.start >= 2200.0 * s.speed - 1e-6, "slalom stretched: {} at x{:.2}", s.end - s.start, s.speed);
        }
        assert!(segs.windows(2).all(|w| w[1].speed >= w[0].speed));
    }

    #[test]
    fn gets_harder_and_changes_theme_the_further_you_run() {
        let run = segments(5.0, 40);
        assert!(run[35].difficulty > run[3].difficulty);
        let themes: std::collections::HashSet<_> = run.iter().map(|s| s.theme).collect();
        assert_eq!(themes.len(), THEMES.len());
        let kinds: std::collections::HashSet<_> = run.iter().map(|s| s.kind).collect();
        assert!(kinds.len() >= 6, "{kinds:?}");
    }
}
