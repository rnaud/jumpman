//! Kart Courier rules, engine-free: the road map of a course (where a kart can drive both ways, found by flooding the
//! course's own collision from the spawn), the passengers' stops, the run clock, tips, the delivery chain, the
//! difficulty ramp and the auto driver used by the test hook and the tests.
//!
//! Distances are path distances over the road map (world units), so a destination across a ravine is as far as the
//! drive around it, and a passenger's time limit is fair wherever the stops fall.
use jumpman_sim::collision::{CollisionWorld, WallData};
use jumpman_sim::surfaces::*;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, VecDeque};

pub type V3 = [f64; 3];

/// Simulation ticks per second.
pub const HZ: f64 = 30.0;
/// The run's clock at the start (seconds).
pub const START_CLOCK: f64 = 60.0;
/// The clock never banks more than this.
pub const MAX_CLOCK: f64 = 99.0;
/// Driving within this far of a waiting passenger picks them up; within this far of the drop-off delivers.
pub const PICK_RADIUS: f64 = 260.0;
pub const DROP_RADIUS: f64 = 300.0;
/// Ticks in the air that count as a big air (half a second).
pub const BIG_AIR: u32 = 15;
/// The speed a passenger's time limit is reckoned at (world units a second; a kart tops out near 2160).
pub const REF_SPEED: f64 = 1000.0;

// ---------------------------------------------------------------------------------------------
// Road map
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Node {
    /// Floor point (world units).
    pub pos: V3,
    /// Flat, dry and surrounded by road: a passenger can wait here.
    pub stop: bool,
}

/// The drivable floor of a course as a graph of grid points `cell` apart. Every edge can be driven both ways.
#[derive(Clone, Debug, Default)]
pub struct RoadMap {
    pub cell: f64,
    pub nodes: Vec<Node>,
    pub edges: Vec<Vec<(u32, f32)>>,
    columns: HashMap<(i32, i32), Vec<u32>>,
}

/// Floors a kart must not wait or drive on (the kart drives every other floor like road, slippery or not).
fn bad_floor(kind: i32) -> bool {
    matches!(kind, SURFACE_BURNING | SURFACE_DEATH_PLANE | SURFACE_DEEP_QUICKSAND | SURFACE_INSTANT_QUICKSAND | SURFACE_INSTANT_MOVING_QUICKSAND | SURFACE_QUICKSAND | SURFACE_SHALLOW_QUICKSAND | SURFACE_MOVING_QUICKSAND | SURFACE_DEEP_MOVING_QUICKSAND | SURFACE_SHALLOW_MOVING_QUICKSAND)
}

/// A drivable floor point under `(x, z)` at most `above` over `y`: (height, normal y, kind).
fn floor_at(world: &CollisionWorld, x: f64, y: f64, z: f64) -> Option<(f64, f64, i32)> {
    let hit = world.find_floor(x, y, z);
    let s = hit.surface?;
    if bad_floor(s.kind) || s.normal[1] < 0.8 {
        return None;
    }
    // Deep water drowns the kart; a puddle is fine.
    if world.water_level(x, z) > hit.height + 40.0 {
        return None;
    }
    Some((hit.height, s.normal[1], s.kind))
}

/// A wall across the way from `a` to `b` (both floor points)? Walls the kart climbs (a riser lower than a step) and
/// walls facing along the way do not count.
fn blocked(world: &CollisionWorld, a: V3, b: V3) -> bool {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let len = dx.hypot(dz).max(1.0);
    let (ux, uz) = (dx / len, dz / len);
    for k in [0.25, 0.5, 0.75, 1.0] {
        let p = [a[0] + dx * k, a[1] + (b[1] - a[1]) * k, a[2] + dz * k];
        let mut data = WallData { x: p[0], y: p[1], z: p[2], offset_y: 60.0, radius: 50.0, walls: vec![] };
        if world.find_wall_collisions(&mut data, false) == 0 {
            continue;
        }
        for w in &data.walls {
            let top = w.v1[1].max(w.v2[1]).max(w.v3[1]);
            if top < p[1] + 70.0 {
                continue;
            }
            if w.normal[0] * ux + w.normal[2] * uz < -0.35 {
                return true;
            }
        }
    }
    false
}

/// Walls on opposite sides of `p` closer than `room` (a slot too narrow for a kart: between two houses, or a
/// house and a lamp post).
fn cramped(world: &CollisionWorld, p: V3, room: f64) -> bool {
    let mut data = WallData { x: p[0], y: p[1], z: p[2], offset_y: 60.0, radius: room, walls: vec![] };
    if world.find_wall_collisions(&mut data, false) < 2 {
        return false;
    }
    let tall: Vec<[f64; 2]> = data.walls.iter().filter(|w| w.v1[1].max(w.v2[1]).max(w.v3[1]) > p[1] + 70.0).map(|w| [w.normal[0] as f64, w.normal[2] as f64]).collect();
    tall.iter().enumerate().any(|(i, a)| tall[i + 1..].iter().any(|b| a[0] * b[0] + a[1] * b[1] < -0.5))
}

impl RoadMap {
    /// Flood the course's floor from `start` on a grid `cell` apart, keeping at most `max_nodes` points. A step
    /// between neighbours is road when the floor goes on between them (no gap), it is no steeper than a ramp and no
    /// wall stands across it, both ways.
    pub fn build(world: &CollisionWorld, start: V3, cell: f64, max_nodes: usize) -> RoadMap {
        Self::build_with(world, start, cell, max_nodes, 0.0, &|_| false)
    }

    /// As `build`, leaving out points squeezed between walls less than `room` away on either side, any under water,
    /// and any `inside` says are shut in (in a building).
    pub fn build_with(world: &CollisionWorld, start: V3, cell: f64, max_nodes: usize, room: f64, inside: &dyn Fn(V3) -> bool) -> RoadMap {
        let mut map = RoadMap { cell, ..Default::default() };
        let rise = cell * 0.62;
        let col = |x: f64, z: f64| ((x / cell).round() as i32, (z / cell).round() as i32);
        let (ix, iz) = col(start[0], start[2]);
        let Some((h, _, _)) = floor_at(world, ix as f64 * cell, start[1] + 100.0, iz as f64 * cell) else { return map };
        map.add(ix, iz, [ix as f64 * cell, h, iz as f64 * cell]);
        let mut queue = VecDeque::from([0u32]);
        let bound = world.horizontal_boundary - cell;
        const STEPS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
        while let Some(i) = queue.pop_front() {
            let p = map.nodes[i as usize].pos;
            let (cx, cz) = col(p[0], p[2]);
            for (sx, sz) in STEPS {
                let (nx, nz) = (cx + sx, cz + sz);
                let (x, z) = (nx as f64 * cell, nz as f64 * cell);
                if x.abs() > bound || z.abs() > bound {
                    continue;
                }
                let Some((h, _, _)) = floor_at(world, x, p[1] + rise + 10.0, z) else { continue };
                // With room asked for (the town), keep out of the sea altogether: a kart that strays a little off a
                // line through the shallows ends up in deep water.
                if room > 0.0 && world.water_level(x, z) > h - 5.0 {
                    continue;
                }
                if (h - p[1]).abs() > rise * if sx != 0 && sz != 0 { 1.41 } else { 1.0 } {
                    continue;
                }
                let q = [x, h, z];
                // The way back finds this same floor (not one under a bridge or over a ledge).
                match floor_at(world, p[0], h + rise + 10.0, p[2]) {
                    Some((back, _, _)) if (back - p[1]).abs() < 30.0 => {}
                    _ => continue,
                }
                // The floor goes on halfway (no gap or pit between the two).
                let mid = floor_at(world, (p[0] + x) / 2.0, p[1].max(h) + 40.0, (p[2] + z) / 2.0);
                if !mid.is_some_and(|(m, _, _)| m > p[1].min(h) - 40.0) {
                    continue;
                }
                if blocked(world, p, q) || blocked(world, q, p) {
                    continue;
                }
                if map.find(nx, nz, h).is_none() && (inside(q) || room > 0.0 && cramped(world, q, room)) {
                    continue;
                }
                // Nor squeeze between two corners on the way.
                if room > 0.0 && cramped(world, [(p[0] + x) / 2.0, p[1].max(h), (p[2] + z) / 2.0], room * 0.75) {
                    continue;
                }
                let j = match map.find(nx, nz, h) {
                    Some(j) => j,
                    None => {
                        if map.nodes.len() >= max_nodes {
                            continue;
                        }
                        let j = map.add(nx, nz, q);
                        queue.push_back(j);
                        j
                    }
                };
                if j != i && !map.edges[i as usize].iter().any(|e| e.0 == j) {
                    let d = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2)).sqrt() as f32;
                    map.edges[i as usize].push((j, d));
                    map.edges[j as usize].push((i, d));
                }
            }
        }
        // Stops: flat, with road all around (not on a rim or a narrow bridge).
        for i in 0..map.nodes.len() {
            let p = map.nodes[i].pos;
            let flat = floor_at(world, p[0], p[1] + 20.0, p[2]).is_some_and(|(_, ny, _)| ny > 0.93);
            let dry = world.water_level(p[0], p[2]) < p[1] - 5.0;
            map.nodes[i].stop = flat && dry && map.edges[i].len() == 8;
        }
        map
    }

    fn add(&mut self, ix: i32, iz: i32, pos: V3) -> u32 {
        let i = self.nodes.len() as u32;
        self.nodes.push(Node { pos, stop: false });
        self.edges.push(vec![]);
        self.columns.entry((ix, iz)).or_default().push(i);
        i
    }

    fn find(&self, ix: i32, iz: i32, h: f64) -> Option<u32> {
        self.columns.get(&(ix, iz))?.iter().copied().find(|&j| (self.nodes[j as usize].pos[1] - h).abs() < 40.0)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn pos(&self, i: u32) -> V3 {
        self.nodes[i as usize].pos
    }

    /// The road point nearest `p`, preferring ones at its height (a kart on a bridge is on the bridge).
    pub fn nearest(&self, p: V3) -> Option<u32> {
        let (cx, cz) = ((p[0] / self.cell).round() as i32, (p[2] / self.cell).round() as i32);
        let score = |j: u32| {
            let q = self.nodes[j as usize].pos;
            (q[0] - p[0]).hypot(q[2] - p[2]) + (q[1] - p[1]).abs() * 2.5
        };
        let mut best: Option<(f64, u32)> = None;
        for r in 0i32..4 {
            for dx in -r..=r {
                for dz in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    for &j in self.columns.get(&(cx + dx, cz + dz)).into_iter().flatten() {
                        let s = score(j);
                        if best.is_none_or(|(b, _)| s < b) {
                            best = Some((s, j));
                        }
                    }
                }
            }
            if best.is_some_and(|(b, _)| b < self.cell * (r as f64 + 1.0)) {
                break;
            }
        }
        best.map(|(_, j)| j).or_else(|| (0..self.nodes.len() as u32).min_by(|a, b| score(*a).total_cmp(&score(*b))))
    }

    /// Path distance from `from` to every road point (`f32::INFINITY` where it cannot be reached).
    pub fn distances(&self, from: u32) -> Vec<f32> {
        #[derive(PartialEq)]
        struct Item(f32, u32);
        impl Eq for Item {}
        impl PartialOrd for Item {
            fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
                Some(self.cmp(o))
            }
        }
        impl Ord for Item {
            fn cmp(&self, o: &Self) -> Ordering {
                o.0.total_cmp(&self.0)
            }
        }
        let mut dist = vec![f32::INFINITY; self.nodes.len()];
        if (from as usize) >= dist.len() {
            return dist;
        }
        dist[from as usize] = 0.0;
        let mut heap = BinaryHeap::from([Item(0.0, from)]);
        while let Some(Item(d, i)) = heap.pop() {
            if d > dist[i as usize] {
                continue;
            }
            for &(j, w) in &self.edges[i as usize] {
                let nd = d + w;
                if nd < dist[j as usize] {
                    dist[j as usize] = nd;
                    heap.push(Item(nd, j));
                }
            }
        }
        dist
    }

    /// `steps` points along the shortest way down a distance field (toward its source).
    pub fn ahead(&self, field: &[f32], from: u32, steps: usize) -> u32 {
        let mut at = from;
        for _ in 0..steps {
            let next = self.edges[at as usize].iter().map(|e| e.0).min_by(|a, b| field[*a as usize].total_cmp(&field[*b as usize]));
            match next {
                Some(n) if field[n as usize] < field[at as usize] => at = n,
                _ => break,
            }
        }
        at
    }
}

// ---------------------------------------------------------------------------------------------
// Rules
// ---------------------------------------------------------------------------------------------

/// Path distance band (world units) for the next waiting passenger, from where the kart is.
pub fn pickup_band(level: u32) -> (f64, f64) {
    (700.0, 2400.0 + 150.0 * level.min(20) as f64)
}

/// Path distance band for a passenger's destination: later passengers go farther.
pub fn drop_band(level: u32) -> (f64, f64) {
    let lo = (2600.0 + 650.0 * level as f64).min(9500.0);
    (lo, lo + 3000.0)
}

/// Seconds a passenger gives you for a trip of `dist`: generous at first, tighter with every delivery.
pub fn passenger_time(dist: f64, level: u32) -> f64 {
    let slack = (2.1 - 0.08 * level as f64).max(1.3);
    (dist / REF_SPEED * slack + 4.0).round()
}

/// The tip multiplier for a delivery made with `chain` deliveries already in a row.
pub fn chain_mult(chain: u32) -> f64 {
    1.0 + 0.25 * chain.min(8) as f64
}

/// The tip for a delivery: pay for the distance, a speed bonus for the time to spare, the style earned on the way,
/// all multiplied by the chain.
pub fn tip(dist: f64, time_left: f64, limit: f64, chain: u32, style: u32) -> u32 {
    let base = 40.0 + dist / 50.0;
    let speed = base * (time_left / limit.max(1.0)).clamp(0.0, 1.0);
    ((base + speed + style as f64) * chain_mult(chain)).round() as u32
}

/// Seconds a delivery adds to the run clock: a little more than an early trip takes, then less than a late one does
/// (trips grow longer as the bonus shrinks), so the shift ends; a third of the passenger's spare time on top.
pub fn clock_bonus(level: u32, time_left: f64) -> f64 {
    (9.0 - 0.5 * level as f64).max(3.0) + 0.3 * time_left.clamp(0.0, 10.0)
}

/// Coins a big air adds to the trip's style pot.
pub fn air_style(ticks: u32) -> u32 {
    5 + ticks / 3
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A new passenger waits at a stop.
    Waiting { passenger: usize },
    /// `dest`: the landmark (index into [`Run::dests`]) the passenger asked for, on a route that has them.
    PickedUp { passenger: usize, limit: f64, dest: Option<usize> },
    Delivered { passenger: usize, tip: u32, chain: u32, bonus: f64, time_left: f64 },
    /// The passenger's time ran out: they got out, the chain is gone.
    Lost { passenger: usize },
    /// Style while carrying: big air (ticks in the air) or a boost.
    Air { ticks: u32, coins: u32 },
    Boost { coins: u32 },
    /// A whole second of the run clock ticked away in the last ten.
    Tick { left: u32 },
    TimeUp,
}

#[derive(Clone, Debug)]
pub struct Job {
    pub passenger: usize,
    pub pickup: u32,
    pub drop: u32,
    /// Path distance of the trip once picked up.
    pub dist: f64,
    pub limit: f64,
    pub left: f64,
    pub carrying: bool,
    pub style: u32,
    pub delighted: bool,
    /// The landmark asked for (index into [`Run::dests`]).
    pub dest: Option<usize>,
}

/// Small deterministic random numbers (seeded per run).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// End-of-run figures for the results card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub deliveries: u32,
    pub lost: u32,
    pub best_chain: u32,
    pub best_tip: u32,
    /// Longest single air, seconds.
    pub best_air: f64,
    pub airs: u32,
    pub boosts: u32,
    pub best_combo: u32,
    /// Quickest delivery, seconds from pick-up.
    pub fastest: Option<f64>,
    pub seconds: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Fare {
    pub passenger: usize,
    pub pickup: u32,
    pub drop: u32,
    pub dest: Option<usize>,
    pub dist: f64,
    pub limit: f64,
}

impl Fare {
    pub fn base_pay(&self, chain: u32) -> u32 {
        tip(self.dist, 0., self.limit, chain, 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick { Air, Drift, Pass, Cut }

/// Same order as the five riders. The last rider prefers a fast arrival.
pub fn favorite(passenger: usize) -> Option<Trick> {
    [Some(Trick::Drift), Some(Trick::Pass), Some(Trick::Cut), Some(Trick::Air), None][passenger % 5]
}

#[derive(Clone, Debug, Default)]
pub struct Combo {
    pub count: u32,
    pub left: u32,
    pub last: Option<Trick>,
    pub earned: u32,
}

impl Combo {
    pub fn tick(&mut self) {
        self.left = self.left.saturating_sub(1);
        if self.left == 0 { self.count = 0; self.last = None; }
    }

    // Different tricks within four seconds build the multiplier. Repeating the
    // same trick still pays its base, but cannot extend or farm a chain.
    fn add(&mut self, trick: Trick, base: u32) -> u32 {
        if self.last == Some(trick) { return base; }
        self.left = 120;
        self.count = (self.count + 1).min(5);
        self.last = Some(trick);
        self.earned = base * self.count;
        self.earned
    }
}

#[derive(Clone, Debug)]
pub struct Run {
    /// While empty, the kart can collect any of these. The job guides the automated driver.
    pub waiting: Vec<Fare>,
    pub clock: f64,
    pub score: u32,
    /// Deliveries in a row without losing a passenger.
    pub chain: u32,
    pub job: Option<Job>,
    pub over: bool,
    pub stats: Stats,
    pub combo: Combo,
    /// Distance field toward the current target (pick-up or drop-off) over the map.
    pub field: Vec<f32>,
    /// Named destinations (road points of the route's landmarks): when there are any, passengers ask for one of them.
    pub dests: Vec<u32>,
    /// Distance scale of the route: trip bands and clock bonuses grow with it (1 on the SM64 courses).
    pub scale: f64,
    passengers: usize,
    rng: Rng,
    air: u32,
    was_turbo: bool,
}

impl Run {
    pub fn new(seed: u64, passengers: usize) -> Run {
        Run { waiting: vec![], clock: START_CLOCK, score: 0, chain: 0, job: None, over: false, stats: Stats::default(), combo: Combo::default(), field: vec![], dests: vec![], scale: 1.0, passengers: passengers.max(1), rng: Rng::new(seed), air: 0, was_turbo: false }
    }

    pub fn level(&self) -> u32 {
        self.stats.deliveries
    }

    pub fn target(&self) -> Option<u32> {
        self.job.as_ref().map(|j| if j.carrying { j.drop } else { j.pickup })
    }

    /// Pick a stop whose path distance from the field's source falls in `band` (else the closest to it), never `avoid`.
    fn pick_stop(&mut self, map: &RoadMap, field: &[f32], band: (f64, f64), avoid: Option<u32>) -> Option<u32> {
        let stops: Vec<u32> = (0..map.len() as u32).filter(|&i| map.nodes[i as usize].stop && field[i as usize].is_finite() && Some(i) != avoid).collect();
        let inside: Vec<u32> = stops.iter().copied().filter(|&i| (band.0..=band.1).contains(&(field[i as usize] as f64))).collect();
        if !inside.is_empty() {
            return Some(inside[self.rng.below(inside.len())]);
        }
        let mid = (band.0 + band.1) / 2.0;
        stops.into_iter().min_by(|a, b| (field[*a as usize] as f64 - mid).abs().total_cmp(&(field[*b as usize] as f64 - mid).abs()))
    }

    fn scaled(&self, band: (f64, f64)) -> (f64, f64) {
        (band.0 * self.scale, band.1 * self.scale)
    }

    /// A named destination whose path distance from the pick-up falls in `band` (else the one closest to it), never
    /// one right beside the pick-up.
    fn pick_dest(&mut self, from: &[f32], band: (f64, f64)) -> Option<usize> {
        let ok: Vec<usize> = (0..self.dests.len()).filter(|&k| from.get(self.dests[k] as usize).is_some_and(|d| d.is_finite() && *d as f64 > 1500.0)).collect();
        let inside: Vec<usize> = ok.iter().copied().filter(|&k| (band.0..=band.1).contains(&(from[self.dests[k] as usize] as f64))).collect();
        if !inside.is_empty() {
            return Some(inside[self.rng.below(inside.len())]);
        }
        let mid = (band.0 + band.1) / 2.0;
        ok.into_iter().min_by(|a, b| (from[self.dests[*a] as usize] as f64 - mid).abs().total_cmp(&(from[self.dests[*b] as usize] as f64 - mid).abs()))
    }

    /// Keep a reachable suggestion for navigation, with other fares spread around the kart.
    /// Use a separate shuffle so the number of offers doesn't change the trip RNG.
    pub fn new_passenger(&mut self, map: &RoadMap, kart: V3) -> Option<Event> {
        let at = map.nearest(kart)?;
        let field = map.distances(at);
        let pickup = self.pick_stop(map, &field, self.scaled(pickup_band(self.level())), Some(at))?;
        let passenger = self.rng.below(self.passengers);
        self.waiting.clear();
        self.combo = Combo::default();
        let mut stops = vec![(passenger, pickup)];
        let range = self.scaled(pickup_band(self.level())).1;
        let mut candidates: Vec<_> = map.nodes.iter().enumerate()
            .filter(|(i, node)| node.stop && (700.0..=range).contains(&(field[*i] as f64)))
            .map(|(i, _)| i as u32).collect();
        let mut shuffle = self.rng.clone();
        // Try nearby stops first, then spread the remaining choices across the route.
        let mut local: Vec<_> = candidates.iter().copied().filter(|&i| field[i as usize] <= 2000.0).collect();
        while stops.len() < self.passengers && !candidates.is_empty() {
            let pool = if stops.len() == 1 && !local.is_empty() { &mut local } else { &mut candidates };
            let i = pool.swap_remove(shuffle.below(pool.len()));
            let p = map.pos(i);
            if (p[0] - kart[0]).hypot(p[2] - kart[2]) < 600.0 || stops.iter().any(|&(_, stop)| {
                let q = map.pos(stop);
                (p[0] - q[0]).hypot(p[2] - q[2]) < 1000.0
            }) {
                continue;
            }
            let id = (passenger + stops.len()) % self.passengers;
            stops.push((id, i));
        }
        // Resolve the offers once. The trip shown on the card is the trip that boards.
        let band = self.scaled(drop_band(self.level()));
        for (passenger, pickup) in stops {
            let from = map.distances(pickup);
            let dest = self.pick_dest(&from, band);
            let Some(drop) = dest.map(|k| self.dests[k]).or_else(|| self.pick_stop(map, &from, band, Some(pickup))) else { continue };
            let dist = from[drop as usize] as f64;
            if self.waiting.is_empty() {
                self.field = from;
                // Additional offers use the independent shuffle stream.
                std::mem::swap(&mut self.rng, &mut shuffle);
            }
            self.waiting.push(Fare { passenger, pickup, drop, dest, dist, limit: passenger_time(dist, self.level()) });
        }
        let &Fare { passenger, pickup, .. } = self.waiting.first()?;
        self.rng = shuffle;
        self.job = Some(Job { passenger, pickup, drop: pickup, dist: 0.0, limit: 0.0, left: 0.0, carrying: false, style: 0, delighted:false, dest: None });
        Some(Event::Waiting { passenger })
    }

    pub fn style(&mut self, trick: Trick, base: u32) -> u32 {
        let Some(job) = self.job.as_mut().filter(|j| j.carrying) else { return 0 };
        let coins = self.combo.add(trick, base);
        self.stats.best_combo = self.stats.best_combo.max(self.combo.count);
        if !job.delighted && favorite(job.passenger) == Some(trick) {
            job.delighted = true;
            job.style += 15;
        }
        job.style += coins;
        coins
    }

    /// One 30 Hz tick of the run with the kart at `kart`. `grounded` / `turbo` drive the style bonuses.
    pub fn tick(&mut self, map: &RoadMap, kart: V3, grounded: bool, turbo: bool) -> Vec<Event> {
        let mut out = vec![];
        if self.over {
            return out;
        }
        let dt = 1.0 / HZ;
        let before = self.clock;
        self.clock = (self.clock - dt).max(0.0);
        self.stats.seconds += dt;
        if self.clock < 10.0 && before.ceil() != self.clock.ceil() && self.clock > 0.0 {
            out.push(Event::Tick { left: self.clock.ceil() as u32 });
        }
        // Style: big airs and boosts count while a passenger rides.
        self.combo.tick();
        if grounded {
            if self.air >= BIG_AIR {
                self.stats.airs += 1;
                self.stats.best_air = self.stats.best_air.max(self.air as f64 / HZ);
                let coins = self.style(Trick::Air, air_style(self.air));
                out.push(Event::Air { ticks: self.air, coins });
            }
            self.air = 0;
        } else {
            self.air += 1;
        }
        if turbo && !self.was_turbo {
            self.stats.boosts += 1;
            let coins = self.style(Trick::Drift, 5);
            out.push(Event::Boost { coins });
        }
        self.was_turbo = turbo;

        if self.job.is_none() {
            out.extend(self.new_passenger(map, kart));
        }
        let level = self.level();
        let Some(job) = self.job.as_mut() else {
            return out;
        };
        let near = |i: u32, r: f64| {
            let p = map.pos(i);
            (p[0] - kart[0]).hypot(p[2] - kart[2]) < r && (p[1] - kart[1]).abs() < 260.0
        };
        if !job.carrying {
            if let Some(&Fare { passenger, pickup, drop, dist, limit, dest }) = self.waiting.iter().find(|f| near(f.pickup, PICK_RADIUS)) {
                self.job = Some(Job { passenger, pickup, drop, dist, limit, left: limit, carrying: true, style: 0, delighted:false, dest });
                self.combo = Combo::default();
                self.waiting.clear();
                self.field = map.distances(drop);
                out.push(Event::PickedUp { passenger, limit, dest });
            }
        } else {
            job.left -= dt;
            if near(job.drop, DROP_RADIUS) {
                let (passenger, left, limit) = (job.passenger, job.left.max(0.0), job.limit);
                let fast = favorite(passenger).is_none() && left >= limit * 0.5;
                let pay = tip(job.dist, left, limit, self.chain, job.style + if fast {15} else {0});
                // A long route's trips take longer: the clock gives back more, though not in full proportion.
                let bonus = clock_bonus(level, left) * (1.0 + self.scale) / 2.0;
                self.chain += 1;
                self.score += pay;
                self.clock = (self.clock + bonus).min(MAX_CLOCK);
                let s = &mut self.stats;
                s.deliveries += 1;
                s.best_chain = s.best_chain.max(self.chain);
                s.best_tip = s.best_tip.max(pay);
                let took = limit - left;
                s.fastest = Some(s.fastest.map_or(took, |f: f64| f.min(took)));
                out.push(Event::Delivered { passenger, tip: pay, chain: self.chain, bonus, time_left: left });
                self.job = None;
                out.extend(self.new_passenger(map, kart));
            } else if job.left <= 0.0 {
                let passenger = job.passenger;
                self.chain = 0;
                self.stats.lost += 1;
                out.push(Event::Lost { passenger });
                self.job = None;
                out.extend(self.new_passenger(map, kart));
            }
        }
        if self.clock <= 0.0 {
            self.over = true;
            out.push(Event::TimeUp);
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Auto driver
// ---------------------------------------------------------------------------------------------

/// The test hook's driver: follows the road map toward the current target. Returns (stick x, stick y, hop held), in
/// SM64 stick units (-64..64); stick up is the throttle.
#[derive(Clone, Debug, Default)]
pub struct AutoDriver {
    stuck: u32,
    reverse: u32,
    /// Where the kart was when it last made headway, and the ticks since (grinding along a wall is no headway).
    anchor: V3,
    still: u32,
}

impl AutoDriver {
    /// `yaw` is the kart's SM64 heading (radians; forward is (sin, cos)), `speed` world units a tick.
    pub fn steer(&mut self, map: &RoadMap, field: &[f32], kart: V3, yaw: f64, speed: f64) -> (f64, f64, bool) {
        let Some(at) = map.nearest(kart) else { return (0.0, 0.0, false) };
        if field.len() != map.len() {
            return (0.0, 0.0, false);
        }
        let goal = if field[at as usize] < (map.cell * 3.0) as f32 { at } else { map.ahead(field, at, 3) };
        let mut g = map.pos(goal);
        if goal == at {
            // At the target's doorstep: aim at the source itself.
            let src = (0..map.len()).min_by(|a, b| field[*a].total_cmp(&field[*b])).unwrap_or(0);
            g = map.nodes[src].pos;
        }
        let want = (g[0] - kart[0]).atan2(g[2] - kart[2]);
        let mut diff = want - yaw;
        diff = (diff + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        if self.reverse > 0 {
            self.reverse -= 1;
            return ((diff.signum() * 50.0).clamp(-64.0, 64.0), -60.0, false);
        }
        if (kart[0] - self.anchor[0]).hypot(kart[2] - self.anchor[2]) > 250.0 {
            self.anchor = kart;
            self.still = 0;
        } else {
            self.still += 1;
            if self.still > 75 {
                self.still = 0;
                self.reverse = 25;
            }
        }
        if speed.abs() < 6.0 {
            self.stuck += 1;
            if self.stuck > 45 {
                self.stuck = 0;
                self.reverse = 20;
            }
        } else {
            self.stuck = 0;
        }
        // Stick right turns the kart right, which lowers the SM64 heading.
        let x = (-diff * 90.0).clamp(-64.0, 64.0);
        // Ease off for sharp turns (more so close to the target, where circling it wastes the most time).
        let close = (g[0] - kart[0]).hypot(g[2] - kart[2]) < 900.0;
        let y = if diff.abs() > 1.6 && speed > 20.0 {
            -30.0
        } else if goal == at && diff.abs() > 0.5 && speed > 12.0 {
            // At the doorstep with the stop off to the side: slow right down and turn in (rather than orbit it).
            -40.0
        } else if diff.abs() > if close { 0.7 } else { 1.2 } && speed > 30.0 {
            0.0
        } else {
            64.0
        };
        (x, y, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jumpman_sim::collision::SurfaceOptions;

    fn flat(half: f64) -> CollisionWorld {
        let mut world = CollisionWorld::new(1024.0, 100000.0);
        let o = SurfaceOptions::default();
        world.add_triangle([-half, 0., -half], [-half, 0., half], [half, 0., half], &o);
        world.add_triangle([-half, 0., -half], [half, 0., half], [half, 0., -half], &o);
        world
    }

    #[test]
    fn the_road_map_covers_a_flat_field_and_measures_path_distance() {
        let world = flat(4000.0);
        let map = RoadMap::build(&world, [0.0, 0.0, 0.0], 200.0, 10_000);
        // 41 x 41 grid points minus the outermost ring the floor query misses at the very edge.
        assert!(map.len() > 1300, "{} nodes", map.len());
        let a = map.nearest([0.0, 0.0, 0.0]).unwrap();
        let b = map.nearest([3000.0, 0.0, 0.0]).unwrap();
        let d = map.distances(a)[b as usize];
        assert!((d - 3000.0).abs() < 1.0, "straight path {d}");
        let c = map.nearest([2000.0, 0.0, 2000.0]).unwrap();
        let d = map.distances(a)[c as usize] as f64;
        assert!((d - 2000.0 * 2f64.sqrt()).abs() < 5.0, "diagonal path {d}");
        assert!(map.nodes.iter().filter(|n| n.stop).count() > 1000);
        // Following the field from anywhere arrives at its source.
        let field = map.distances(b);
        assert_eq!(map.ahead(&field, a, 100), b);
    }

    #[test]
    fn a_wall_and_a_ledge_cut_the_road() {
        let mut world = flat(4000.0);
        let o = SurfaceOptions::default();
        // A wall along x = 1000 from z = -4000 to 3000, facing both ways: the way round is by its north end.
        for (a, b) in [([1000., -100., -4000.], [1000., -100., 3000.]), ([1000., -100., 3000.], [1000., -100., -4000.])] {
            let (top_a, top_b) = ([a[0], 800., a[2]], [b[0], 800., b[2]]);
            world.add_triangle(a, b, top_b, &o);
            world.add_triangle(a, top_b, top_a, &o);
        }
        let map = RoadMap::build(&world, [0.0, 0.0, 0.0], 200.0, 10_000);
        let a = map.nearest([600.0, 0.0, 0.0]).unwrap();
        let b = map.nearest([1400.0, 0.0, 0.0]).unwrap();
        let d = map.distances(a)[b as usize];
        assert!(d > 5000.0, "the road goes round the wall: {d}");
        // A plateau 300 up with sheer sides is not road from the field.
        let mut world = flat(4000.0);
        world.add_triangle([2000., 300., 2000.], [2000., 300., 3000.], [3000., 300., 3000.], &o);
        world.add_triangle([2000., 300., 2000.], [3000., 300., 3000.], [3000., 300., 2000.], &o);
        let map = RoadMap::build(&world, [0.0, 0.0, 0.0], 200.0, 10_000);
        assert!(map.nodes.iter().all(|n| n.pos[1] < 1.0), "the plateau was reached");
    }

    #[test]
    fn later_passengers_go_farther_with_tighter_limits() {
        for level in 0..20 {
            let (lo, hi) = drop_band(level);
            let (lo2, hi2) = drop_band(level + 1);
            assert!(lo2 >= lo && hi2 >= hi && hi > lo);
            let slack = |l: u32| passenger_time(6000.0, l) / (6000.0 / REF_SPEED);
            assert!(slack(level + 1) <= slack(level), "the limit tightens");
        }
        assert!(passenger_time(drop_band(0).0, 0) >= 8.0, "the first passenger is easy");
        assert!(passenger_time(9000.0, 30) > 9000.0 / 2160.0 + 3.0, "even late passengers can be made at top speed");
        assert!(clock_bonus(0, 10.0) > clock_bonus(20, 10.0));
        assert!(clock_bonus(40, 0.0) >= 3.0);
        assert!(clock_bonus(12, 10.0) < passenger_time(drop_band(12).0, 12), "late trips cost more clock than they give back");
    }

    #[test]
    fn tips_grow_with_speed_distance_style_and_chain() {
        let slow = tip(4000.0, 0.0, 10.0, 0, 0);
        let fast = tip(4000.0, 8.0, 10.0, 0, 0);
        assert!(fast > slow);
        assert_eq!(slow, 120);
        assert!(tip(8000.0, 0.0, 10.0, 0, 0) > slow);
        assert_eq!(tip(4000.0, 0.0, 10.0, 0, 30), 150);
        assert_eq!(tip(4000.0, 0.0, 10.0, 4, 0), 240, "chain of four doubles the tip");
        assert_eq!(chain_mult(100), 3.0, "the chain multiplier caps at 3x");
        assert_eq!(air_style(15), 10);
    }

    fn setup() -> (RoadMap, Run) {
        let world = flat(6000.0);
        let map = RoadMap::build(&world, [0.0, 0.0, 0.0], 200.0, 20_000);
        (map, Run::new(7, 4))
    }

    /// Ticks with the kart parked at `at` until something happens.
    fn park(run: &mut Run, map: &RoadMap, at: V3, ticks: usize) -> Vec<Event> {
        let mut out = vec![];
        for _ in 0..ticks {
            out.extend(run.tick(map, at, true, false));
            if !out.is_empty() {
                break;
            }
        }
        out
    }

    #[test]
    fn any_marked_passenger_can_board_and_only_one_at_a_time() {
        let (map, mut run) = setup();
        run.new_passenger(&map, [0.0; 3]);
        assert_eq!(run.waiting.len(), 4);
        for (k, fare) in run.waiting.iter().enumerate() {
            let p = map.pos(fare.pickup);
            for other in &run.waiting[..k] {
                let q = map.pos(other.pickup);
                assert_ne!(other.passenger, fare.passenger);
                assert!((p[0] - q[0]).hypot(p[2] - q[2]) > 2.0 * PICK_RADIUS);
            }
            let mut trip = run.clone();
            assert!(trip.tick(&map, [p[0], p[1] + 400.0, p[2]], true, false).is_empty());
            let ev = trip.tick(&map, p, true, false);
            assert!(matches!(ev[..], [Event::PickedUp { passenger, .. }] if passenger == fare.passenger));
            assert!(trip.waiting.is_empty());
            let job = trip.job.clone().unwrap();
            assert_eq!((job.pickup, job.drop, job.dest, job.limit), (fare.pickup, fare.drop, fare.dest, fare.limit));
            assert_eq!(fare.base_pay(0), tip(job.dist, 0., job.limit, 0, 0));
            assert_eq!(job.dist, map.distances(fare.pickup)[job.drop as usize] as f64);
            trip.tick(&map, map.pos(job.drop), true, false);
            assert_eq!(trip.waiting.len(), 4);
        }
    }

    #[test]
    fn mixed_style_expires_and_only_banks_on_delivery() {
        let (map, mut run) = setup();
        run.new_passenger(&map, [0.; 3]);
        let f = run.waiting[1];
        assert_eq!(run.style(Trick::Pass, 5), 0);
        run.tick(&map, map.pos(f.pickup), true, false);
        for (trick, expected) in [(Trick::Drift,5),(Trick::Drift,5),(Trick::Air,10),(Trick::Pass,15),(Trick::Cut,20),(Trick::Air,25),(Trick::Pass,25)] {
            assert_eq!(run.style(trick, 5), expected);
        }
        assert_eq!(run.score, 0);
        assert_eq!(run.job.as_ref().unwrap().style,120);
        assert!(run.job.as_ref().unwrap().delighted);
        for _ in 0..120 { run.combo.tick(); }
        assert_eq!(run.style(Trick::Pass, 5), 5);
        assert_eq!(run.combo.count, 1);
        run.tick(&map, map.pos(f.drop), true, false);
        assert!(run.score >= f.base_pay(0) + 110);
        assert_eq!(run.combo.count, 0);
        assert_eq!(run.stats.best_combo, 5);
    }

    #[test]
    fn a_delivery_pays_adds_time_and_chains() {
        let (map, mut run) = setup();
        let ev = run.tick(&map, [0.0, 0.0, 0.0], true, false);
        assert!(matches!(ev[..], [Event::Waiting { .. }]), "{ev:?}");
        let job = run.job.clone().unwrap();
        let d = map.distances(map.nearest([0.0; 3]).unwrap())[job.pickup as usize] as f64;
        assert!((pickup_band(0).0..=pickup_band(0).1).contains(&d), "pick-up {d} away");
        // Drive to the pick-up: picked up, a destination in the band.
        let ev = park(&mut run, &map, map.pos(job.pickup), 2);
        let Event::PickedUp { limit, .. } = ev[0] else { panic!("{ev:?}") };
        let job = run.job.clone().unwrap();
        assert!(job.carrying && job.limit == limit);
        assert!((drop_band(0).0..=drop_band(0).1).contains(&job.dist), "trip {}", job.dist);
        // Some big air on the way.
        for _ in 0..20 {
            run.tick(&map, map.pos(job.pickup), false, false);
        }
        let ev = run.tick(&map, map.pos(job.pickup), true, false);
        assert_eq!(ev, vec![Event::Air { ticks: 20, coins: air_style(20) }]);
        let clock = run.clock;
        let ev = run.tick(&map, map.pos(job.drop), true, false);
        let Event::Delivered { tip: pay, chain, bonus, .. } = ev[0] else { panic!("{ev:?}") };
        assert_eq!(chain, 1);
        assert!(pay > tip(job.dist, 0.0, job.limit, 0, 0), "speed and style pay");
        assert!((run.clock - (clock - 1.0 / HZ + bonus)).abs() < 1e-6);
        assert_eq!(run.score, pay);
        assert!(matches!(ev[1], Event::Waiting { .. }), "the next passenger waits");
        // A second delivery is multiplied by the chain.
        let job = run.job.clone().unwrap();
        park(&mut run, &map, map.pos(job.pickup), 2);
        let job = run.job.clone().unwrap();
        let ev = run.tick(&map, map.pos(job.drop), true, false);
        let Event::Delivered { chain, .. } = ev[0] else { panic!("{ev:?}") };
        assert_eq!(chain, 2);
        assert_eq!(run.stats.deliveries, 2);
        assert_eq!(run.stats.best_chain, 2);
    }

    #[test]
    fn a_late_passenger_breaks_the_chain_and_the_clock_ends_the_run() {
        let (map, mut run) = setup();
        run.tick(&map, [0.0; 3], true, false);
        let job = run.job.clone().unwrap();
        park(&mut run, &map, map.pos(job.pickup), 2);
        let job = run.job.clone().unwrap();
        run.tick(&map, map.pos(job.drop), true, false);
        assert_eq!(run.chain, 1);
        let job = run.job.clone().unwrap();
        park(&mut run, &map, map.pos(job.pickup), 2);
        let limit = run.job.as_ref().unwrap().limit;
        // Sit still at the pick-up until the passenger gives up.
        let mut lost = false;
        for _ in 0..(limit * HZ) as usize + 2 {
            if run.tick(&map, map.pos(job.pickup), true, false).iter().any(|e| matches!(e, Event::Lost { .. })) {
                lost = true;
                break;
            }
        }
        assert!(lost);
        assert_eq!(run.chain, 0);
        assert_eq!(run.stats.lost, 1);
        assert!(run.job.as_ref().is_some_and(|j| !j.carrying), "a new passenger waits");
        // Idle until the clock runs out.
        let mut ticks = vec![];
        let mut up = false;
        for _ in 0..(MAX_CLOCK * HZ) as usize {
            for e in run.tick(&map, [5000.0, 0.0, -5000.0], true, false) {
                match e {
                    Event::Tick { left } => ticks.push(left),
                    Event::TimeUp => up = true,
                    _ => {}
                }
            }
            if up {
                break;
            }
        }
        assert!(up && run.over);
        assert_eq!(ticks, (1..=10).rev().collect::<Vec<_>>(), "a tick each second of the last ten");
        assert!(run.tick(&map, [0.0; 3], true, false).is_empty(), "nothing after the end");
    }

    #[test]
    fn the_clock_banks_at_most_its_cap() {
        let (map, mut run) = setup();
        run.clock = MAX_CLOCK - 1.0;
        run.tick(&map, [0.0; 3], true, false);
        let job = run.job.clone().unwrap();
        park(&mut run, &map, map.pos(job.pickup), 2);
        let job = run.job.clone().unwrap();
        run.tick(&map, map.pos(job.drop), true, false);
        assert_eq!(run.clock, MAX_CLOCK);
    }

    #[test]
    fn the_auto_driver_turns_toward_the_road_ahead() {
        let world = flat(4000.0);
        let map = RoadMap::build(&world, [0.0, 0.0, 0.0], 200.0, 10_000);
        let target = map.nearest([-2000.0, 0.0, 0.0]).unwrap();
        let field = map.distances(target);
        let mut bot = AutoDriver::default();
        // Facing +z with the target at -x: that is to the kart's right in SM64 (right of +z is -x).
        let (x, y, _) = bot.steer(&map, &field, [0.0; 3], 0.0, 15.0);
        assert!(x > 30.0, "steers right: {x}");
        assert!(y > 0.0, "slow enough to turn on the throttle");
        // Too fast for that turn: it lifts off first.
        let (_, y, _) = bot.steer(&map, &field, [0.0; 3], 0.0, 50.0);
        assert!(y <= 0.0);
        // Facing it: straight on, full throttle.
        let (x, y, _) = bot.steer(&map, &field, [0.0; 3], -std::f64::consts::FRAC_PI_2, 40.0);
        assert!(x.abs() < 5.0 && y == 64.0, "{x} {y}");
    }
}
