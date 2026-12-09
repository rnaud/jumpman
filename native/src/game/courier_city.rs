//! Breezeport: Kart Courier's own seaside hill town, built in code from one fixed layout (no game data needed).
//!
//! A street grid on a hill that climbs north away from the sea: two boulevards (Seaview Boulevard east-west on the
//! flat, Grand Avenue north-south over the hill), steep hill streets that level off at each crossing (and launch a kart
//! going fast), a waterfront promenade with a pier and a lighthouse on a causeway, a park to cut through, alleys, two
//! jump ramps and two banked corners at the top of the town. Blocks are raised a curb's height above the road (the
//! kart mounts them); buildings are solid walls. Eleven landmarks are the destinations passengers ask for.
//!
//! This module is engine-free: the layout ([`City`]), its terrain, its collision world in the simulation's format,
//! the course the shell loads ([`load`]), and the ambient traffic that drives the streets ([`Traffic`]). How it looks is
//! `experiments::courier_city_view`. Everything is deterministic: the same city every run, so the road map, the
//! landmarks and the tests are stable.
use super::world::{CourseRequest, CourseVisual, LoadedCourse, Prop};
use jumpman_sim::collision::{CollisionWorld, SurfaceOptions, WaterBox};
use jumpman_sim::mario_runtime::SpawnPoint;
use jumpman_sim::object_manager::ObjectManager;
use std::sync::{Arc, OnceLock};

pub type V3 = [f64; 3];

/// The course id the shell loads the town by (not listed with the game's courses: only Kart Courier drives it).
pub const COURSE_ID: &str = "courier_city";
pub const NAME: &str = "BREEZEPORT";
/// Terrain grid spacing (world units). Every street and block edge lies on it.
pub const G: f64 = 200.0;
/// The terrain's extent (the drivable town sits inside its walls, well within).
pub const X0: f64 = -17000.0;
pub const X1: f64 = 17000.0;
pub const Z0: f64 = -17000.0;
pub const Z1: f64 = 18000.0;
/// The world's horizontal boundary.
pub const BOUNDARY: f64 = 18000.0;
pub const SEA_LEVEL: f64 = -80.0;
/// Blocks stand this far above the road.
pub const CURB: f64 = 25.0;
/// Sidewalk depth round a block of buildings.
pub const WALK: f64 = 400.0;
/// The town walls (inner faces) and where the shore begins.
pub const WALL_W: f64 = -14200.0;
pub const WALL_E: f64 = 13600.0;
pub const WALL_N: f64 = -13600.0;
pub const SHORE: f64 = 10400.0;
/// The pier deck height.
pub const PIER_Y: f64 = 60.0;

/// North-south avenues (centre x, width).
pub const AVENUES: [(f64, f64); 7] = [(-13600.0, 1200.0), (-9200.0, 1200.0), (-4800.0, 1600.0), (-200.0, 1200.0), (4200.0, 1200.0), (8600.0, 1200.0), (13000.0, 1200.0)];
/// East-west streets (centre z, width). Index 4 is Seaview Boulevard, 6 the waterfront promenade.
pub const STREETS: [(f64, f64); 7] = [(-13000.0, 1200.0), (-9000.0, 1200.0), (-5200.0, 1200.0), (-1600.0, 1200.0), (2200.0, 1600.0), (5800.0, 1200.0), (9200.0, 1600.0)];
pub const AVENUE_NAMES: [&str; 7] = ["Cliff Road", "Pine Street", "Grand Avenue", "Market Street", "Keep Street", "Station Street", "Harbor Road"];
pub const STREET_NAMES: [&str; 7] = ["Summit Road", "Mill Lane", "Station Row", "Keep Row", "Seaview Boulevard", "Shell Street", "the Promenade"];

/// The hill: (z, height) knots from the flat waterfront north to the summit. Each steep stretch levels off at a
/// crossing street, which is where a fast kart takes off.
const HILL: [(f64, f64); 10] = [(1400.0, 0.0), (-1000.0, 600.0), (-2200.0, 600.0), (-4600.0, 1200.0), (-5800.0, 1200.0), (-8400.0, 1700.0), (-9600.0, 1700.0), (-12400.0, 2000.0), (-13800.0, 2000.0), (-17000.0, 3400.0)];

/// The lighthouse island: centre and flat radius.
pub const ISLAND: [f64; 2] = [-12000.0, 13500.0];
pub const ISLAND_R: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub z0: f64,
    pub x1: f64,
    pub z1: f64,
}

impl Rect {
    pub const fn new(x0: f64, z0: f64, x1: f64, z1: f64) -> Rect {
        Rect { x0, z0, x1, z1 }
    }
    pub fn contains(&self, x: f64, z: f64) -> bool {
        x >= self.x0 && x <= self.x1 && z >= self.z0 && z <= self.z1
    }
    pub fn inside(&self, x: f64, z: f64) -> bool {
        x > self.x0 && x < self.x1 && z > self.z0 && z < self.z1
    }
    pub fn w(&self) -> f64 {
        self.x1 - self.x0
    }
    pub fn d(&self) -> f64 {
        self.z1 - self.z0
    }
    pub fn center(&self) -> [f64; 2] {
        [(self.x0 + self.x1) / 2.0, (self.z0 + self.z1) / 2.0]
    }
    pub fn inset(&self, by: f64) -> Rect {
        Rect::new(self.x0 + by, self.z0 + by, self.x1 - by, self.z1 - by)
    }
    pub fn ring(&self) -> Vec<[f64; 2]> {
        vec![[self.x0, self.z0], [self.x1, self.z0], [self.x1, self.z1], [self.x0, self.z1]]
    }
}

/// What a raised block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Buildings round a sidewalk.
    Buildings,
    /// Grass with paths and trees (drivable).
    Park,
    /// Paved square round a landmark.
    Plaza,
    /// The windmill's meadow.
    Field,
    /// Pine woods with a track through.
    Woods,
    /// The promenade's sea-side walk.
    Strip,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub rect: Rect,
    pub kind: Use,
    pub landmark: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    /// Flat with a parapet.
    Flat,
    /// A pitched roof whose ridge runs along x (`true`) or z.
    Gable(bool),
}

#[derive(Clone, Debug)]
pub struct Building {
    pub rect: Rect,
    /// Bottom (below the lowest ground under it) and the top of the walls.
    pub base: f64,
    pub top: f64,
    /// Facade style (0 windowed brick, 1 red brick, 2 white brick, 3 sandstone).
    pub style: u8,
    pub tint: [f32; 3],
    pub roof: Roof,
    /// Faces a street on this side with a shop awning: 0 north (-z), 1 east, 2 south, 3 west.
    pub awning: Option<u8>,
    pub awning_color: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Lighthouse,
    Clocktower,
    Market,
    Observatory,
    Station,
    Stadium,
    Fountain,
    Pier,
    Windmill,
    Chomp,
    Keep,
}

/// A destination: its name, where its structure stands, and the drop-off point in front of it.
#[derive(Clone, Debug)]
pub struct Landmark {
    pub name: &'static str,
    /// Said with "the" ("the Lighthouse").
    pub the: bool,
    pub kind: Kind,
    pub at: [f64; 2],
    pub stop: [f64; 2],
    /// The colour of its card and sign.
    pub color: [f32; 3],
}

impl Landmark {
    /// "the Lighthouse" / "Harbor Market".
    pub fn spoken(&self) -> String {
        if self.the {
            format!("the {}", self.name)
        } else {
            self.name.to_string()
        }
    }
}

/// A solid prism (walls and a top) standing on the ground: buildings, landmark structures, tree trunks, walls.
#[derive(Clone, Debug)]
pub struct Solid {
    /// Convex footprint, counter-clockwise or clockwise.
    pub ring: Vec<[f64; 2]>,
    pub y0: f64,
    pub y1: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tree {
    Bubbly,
    Palm,
    Pine,
}

/// A wedge rising toward its far end along `dir` (unit x/z), centred at `at` on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub at: [f64; 2],
    pub dir: [f64; 2],
    pub width: f64,
    pub length: f64,
    pub height: f64,
    pub base: f64,
}

/// A town wall segment (centre line from `a` to `b`, thickness 200).
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub y0: f64,
    pub y1: f64,
}

/// A decoration from the player's own import, placed by the course (`Prop`), with the procedural stand-in's size.
#[derive(Clone, Debug)]
pub struct Decor {
    pub model: &'static str,
    pub pos: V3,
    pub yaw: f64,
    pub scale: f64,
    pub billboard: bool,
}

pub struct City {
    pub terrain: Terrain,
    pub blocks: Vec<Block>,
    pub buildings: Vec<Building>,
    pub landmarks: Vec<Landmark>,
    pub solids: Vec<Solid>,
    pub trees: Vec<([f64; 3], Tree)>,
    pub lamps: Vec<[f64; 3]>,
    pub ramps: Vec<Ramp>,
    pub walls: Vec<Wall>,
    pub decor: Vec<Decor>,
    /// Pier deck rectangles (at [`PIER_Y`]) and its railings.
    pub pier: Vec<Rect>,
    pub rails: Vec<Wall>,
    /// Market stalls (footprint, top).
    pub stalls: Vec<(Rect, f64)>,
    /// Closed loops ambient cars drive (road centre lines; lanes are offset to the right).
    pub loops: Vec<Vec<[f64; 2]>>,
    /// Closed sidewalk loops pedestrians stroll.
    pub walks: Vec<Vec<[f64; 2]>>,
    pub spawn: V3,
    /// SM64 face angle at the spawn.
    pub spawn_yaw: f64,
}

/// The town, built once.
pub fn city() -> &'static City {
    static CITY: OnceLock<City> = OnceLock::new();
    CITY.get_or_init(City::build)
}

// ---------------------------------------------------------------------------------------------
// Terrain
// ---------------------------------------------------------------------------------------------

fn lerp_knots(knots: &[(f64, f64)], z: f64) -> f64 {
    if z >= knots[0].0 {
        return knots[0].1;
    }
    for w in knots.windows(2) {
        let ((za, ha), (zb, hb)) = (w[0], w[1]);
        if z <= za && z >= zb {
            return ha + (hb - ha) * (za - z) / (za - zb);
        }
    }
    knots[knots.len() - 1].1
}

fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The ground height the terrain grid samples.
pub fn raw_height(x: f64, z: f64) -> f64 {
    if z >= SHORE {
        // Beach, then the sea floor; the causeway and the lighthouse island stand out of it.
        let beach = if z < 11200.0 { SEA_LEVEL * (z - SHORE) / 800.0 } else { SEA_LEVEL - 420.0 * smooth(11200.0, 12800.0, z) };
        let dx = (x - ISLAND[0]).abs();
        let causeway = if z < ISLAND[1] { 40.0 - 540.0 * smooth(420.0, 760.0, dx) } else { -1e9 };
        let r = (x - ISLAND[0]).hypot(z - ISLAND[1]);
        let island = 60.0 - 560.0 * smooth(ISLAND_R, ISLAND_R + 500.0, r);
        return beach.max(causeway).max(island);
    }
    let mut h = lerp_knots(&HILL, z);
    // The hill rolls a little east to west.
    let w = smooth(1400.0, -1000.0, z);
    h += w * 90.0 * (x / 2600.0).sin();
    // The two banked corners at the top of the town: the road bowls up toward the corner walls.
    for (ix, sx) in [(-13000.0, -1.0), (12400.0, 1.0)] {
        let (u, v) = ((x - ix) * sx / 1200.0, (-12400.0 - z) / 1200.0);
        if u > 0.0 && v > 0.0 {
            h += 240.0 * u.min(1.4) * v.min(1.4);
        }
    }
    // Outside the walls the land climbs away (backdrop only).
    let out = (WALL_W - 200.0 - x).max(x - WALL_E - 200.0).max(WALL_N - 200.0 - z).max(0.0);
    if out > 0.0 {
        h += (out * 0.55).min(2600.0) * smooth(SHORE, SHORE - 2400.0, z).max(if z < 0.0 { 1.0 } else { 0.0 });
    }
    h
}

/// The terrain as the collision has it: heights on a [`G`] grid, two triangles a square.
pub struct Terrain {
    pub nx: usize,
    pub nz: usize,
    pub h: Vec<f64>,
}

impl Terrain {
    pub fn build() -> Terrain {
        let nx = ((X1 - X0) / G) as usize + 1;
        let nz = ((Z1 - Z0) / G) as usize + 1;
        let mut h = Vec::with_capacity(nx * nz);
        for j in 0..nz {
            for i in 0..nx {
                h.push(raw_height(X0 + i as f64 * G, Z0 + j as f64 * G));
            }
        }
        Terrain { nx, nz, h }
    }
    pub fn grid(&self, i: usize, j: usize) -> f64 {
        self.h[i.min(self.nx - 1) + j.min(self.nz - 1) * self.nx]
    }
    /// The ground under `(x, z)` exactly as the collision triangles have it.
    pub fn at(&self, x: f64, z: f64) -> f64 {
        let fx = ((x - X0) / G).clamp(0.0, (self.nx - 2) as f64 + 0.999_999);
        let fz = ((z - Z0) / G).clamp(0.0, (self.nz - 2) as f64 + 0.999_999);
        let (i, j) = (fx.floor() as usize, fz.floor() as usize);
        let (tx, tz) = (fx - i as f64, fz - j as f64);
        let (a, b, c, d) = (self.grid(i, j), self.grid(i + 1, j), self.grid(i + 1, j + 1), self.grid(i, j + 1));
        if tx >= tz {
            a + (b - a) * tx + (c - b) * tz
        } else {
            a + (c - d) * tx + (d - a) * tz
        }
    }
    /// Lowest and highest ground over a rectangle (grid points inside and its corners).
    pub fn range(&self, r: &Rect) -> (f64, f64) {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut z = r.z0;
        while z <= r.z1 + 1.0 {
            let mut x = r.x0;
            while x <= r.x1 + 1.0 {
                let h = self.at(x.min(r.x1), z.min(r.z1));
                lo = lo.min(h);
                hi = hi.max(h);
                x += G;
            }
            z += G;
        }
        (lo, hi)
    }
}

// ---------------------------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------------------------

/// Small deterministic random numbers.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[(self.next() % xs.len() as u64) as usize]
    }
}

/// The block rectangles between the avenues (columns) and the streets (rows).
pub fn cell(col: usize, row: usize) -> Rect {
    let (ax, aw) = AVENUES[col];
    let (bx, bw) = AVENUES[col + 1];
    let (sz, sw) = STREETS[row];
    let (tz, tw) = STREETS[row + 1];
    Rect::new(ax + aw / 2.0, sz + sw / 2.0, bx - bw / 2.0, tz - tw / 2.0)
}

const TINTS: [[f32; 3]; 9] = [[1.0, 0.86, 0.7], [0.74, 0.88, 1.0], [1.0, 0.74, 0.72], [0.82, 1.0, 0.78], [1.0, 0.95, 0.68], [0.9, 0.8, 1.0], [1.0, 1.0, 1.0], [0.7, 0.95, 0.92], [1.0, 0.82, 0.92]];
const AWNINGS: [[f32; 3]; 6] = [[0.9, 0.2, 0.2], [0.2, 0.55, 0.95], [0.15, 0.7, 0.3], [0.95, 0.75, 0.15], [0.85, 0.35, 0.75], [0.95, 0.5, 0.15]];

fn octagon(c: [f64; 2], r: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n).map(|k| {
        let a = (k as f64 + 0.5) * std::f64::consts::TAU / n as f64;
        [c[0] + r * a.cos(), c[1] + r * a.sin()]
    }).collect()
}

impl City {
    pub fn build() -> City {
        let terrain = Terrain::build();
        let mut rng = Rng(0x00b2_ee2e_9012_7777);
        let mut c = City {
            terrain,
            blocks: vec![],
            buildings: vec![],
            landmarks: vec![],
            solids: vec![],
            trees: vec![],
            lamps: vec![],
            ramps: vec![],
            walls: vec![],
            decor: vec![],
            pier: vec![],
            rails: vec![],
            stalls: vec![],
            loops: vec![],
            walks: vec![],
            spawn: [-2400.0, 10.0, 2200.0],
            spawn_yaw: 16384.0,
        };
        c.landmarks = landmarks();
        // Which cell holds what.
        let special = |col: usize, row: usize| -> Option<(Use, Option<usize>)> {
            let lm = |k: Kind| landmarks().iter().position(|l| l.kind == k);
            Some(match (col, row) {
                (1, 0) => (Use::Plaza, lm(Kind::Observatory)),
                (5, 0) => (Use::Field, lm(Kind::Windmill)),
                (0, 1) => (Use::Woods, None),
                (4, 1) => (Use::Plaza, lm(Kind::Station)),
                (2, 2) => (Use::Park, None),
                (3, 2) => (Use::Plaza, lm(Kind::Keep)),
                (1, 3) => (Use::Park, lm(Kind::Fountain)),
                (2, 4) => (Use::Plaza, lm(Kind::Clocktower)),
                (0, 4) => (Use::Plaza, lm(Kind::Chomp)),
                (3, 5) => (Use::Plaza, lm(Kind::Market)),
                (5, 4) => (Use::Plaza, lm(Kind::Stadium)),
                (5, 5) => return None,
                _ => return Some((Use::Buildings, None)),
            })
        };
        for row in 0..6 {
            for col in 0..6 {
                let Some((kind, landmark)) = special(col, row) else { continue };
                let mut rect = cell(col, row);
                if (col, row) == (5, 4) {
                    // The stadium's superblock takes in the street between its two cells.
                    rect.z1 = cell(5, 5).z1;
                }
                if kind == Use::Buildings {
                    c.add_building_block(rect, row, col, &mut rng);
                } else {
                    c.blocks.push(Block { rect, kind, landmark });
                }
            }
        }
        // The promenade's sea-side walk.
        c.blocks.push(Block { rect: Rect::new(WALL_W, 10000.0, WALL_E, SHORE), kind: Use::Strip, landmark: None });
        c.add_greenery(&mut rng);
        c.add_landmarks();
        c.add_walls();
        c.add_ramps();
        c.add_traffic_routes();
        for b in &c.buildings {
            c.solids.push(Solid { ring: b.rect.ring(), y0: b.base, y1: b.top });
        }
        c
    }

    fn add_building_block(&mut self, rect: Rect, row: usize, col: usize, rng: &mut Rng) {
        // Some blocks are cut by an alley at road level (along the longer side).
        let alley = rng.f() < 0.45;
        let long_x = rect.w() >= rect.d();
        let mut parts: Vec<(Rect, [bool; 4])> = vec![];
        if alley {
            const A: f64 = 600.0;
            if long_x {
                let mid = ((rect.center()[0] / G).floor() * G + G / 2.0).clamp(rect.x0 + 1100.0, rect.x1 - 1100.0);
                parts.push((Rect::new(rect.x0, rect.z0, mid - A / 2.0, rect.z1), [true, true, true, false]));
                parts.push((Rect::new(mid + A / 2.0, rect.z0, rect.x1, rect.z1), [true, true, false, true]));
            } else {
                let mid = ((rect.center()[1] / G).floor() * G + G / 2.0).clamp(rect.z0 + 1100.0, rect.z1 - 1100.0);
                parts.push((Rect::new(rect.x0, rect.z0, rect.x1, mid - A / 2.0), [true, false, true, true]));
                parts.push((Rect::new(rect.x0, mid + A / 2.0, rect.x1, rect.z1), [false, true, true, true]));
            }
        } else {
            parts.push((rect, [true; 4]));
        }
        let downtown = rect.z0 > 1000.0;
        let waterfront = row == 5;
        for (r, walk) in parts {
            self.blocks.push(Block { rect: r, kind: Use::Buildings, landmark: None });
            // walk = sidewalk on [north, south, west, east]; the alley side has none.
            let lots = Rect::new(r.x0 + if walk[2] { WALK } else { 0.0 }, r.z0 + if walk[0] { WALK } else { 0.0 }, r.x1 - if walk[3] { WALK } else { 0.0 }, r.z1 - if walk[1] { WALK } else { 0.0 });
            let n_along = ((lots.w() / 900.0).round() as usize).max(1);
            let n_across = if lots.d() > 1300.0 { 2 } else { 1 };
            for a in 0..n_along {
                for b in 0..n_across {
                    let lot = Rect::new(lots.x0 + lots.w() * a as f64 / n_along as f64, lots.z0 + lots.d() * b as f64 / n_across as f64, lots.x0 + lots.w() * (a + 1) as f64 / n_along as f64, lots.z0 + lots.d() * (b + 1) as f64 / n_across as f64);
                    let (lo, hi) = self.terrain.range(&lot);
                    let center = (lot.center()[0].abs() < 7000.0) as u8 as f64;
                    let height = if waterfront {
                        rng.range(500.0, 1100.0)
                    } else if downtown {
                        rng.range(800.0, 1700.0) + center * rng.range(0.0, 1200.0)
                    } else {
                        rng.range(500.0, 1400.0)
                    };
                    let style = if waterfront { rng.pick(&[0u8, 0, 2, 3]) } else { rng.pick(&[0u8, 0, 0, 1, 2, 3]) };
                    let roof = if height < 1100.0 && rng.f() < 0.65 { Roof::Gable(lot.w() >= lot.d()) } else { Roof::Flat };
                    // An awning on a street-facing side, for shops on the lower floors.
                    let sides: Vec<u8> = [(0u8, b == 0 && walk[0]), (2, b + 1 == n_across && walk[1]), (3, a == 0 && walk[2]), (1, a + 1 == n_along && walk[3])].iter().filter(|s| s.1).map(|s| s.0).collect();
                    let awning = if !sides.is_empty() && (downtown || waterfront) && rng.f() < 0.6 { Some(rng.pick(&sides)) } else { None };
                    let tint = if style == 0 { rng.pick(&TINTS) } else { [rng.range(0.85, 1.0) as f32, rng.range(0.85, 1.0) as f32, rng.range(0.85, 1.0) as f32] };
                    self.buildings.push(Building { rect: lot, base: lo - 60.0, top: hi + height, style, tint, roof, awning, awning_color: rng.pick(&AWNINGS) });
                }
            }
            // Street furniture along the sidewalks: lamps at the curb and a tree now and then.
            let _ = col;
            let curb = r.inset(70.0);
            for (k, (a, b)) in [((curb.x0, curb.z0), (curb.x1, curb.z0)), ((curb.x1, curb.z0), (curb.x1, curb.z1)), ((curb.x1, curb.z1), (curb.x0, curb.z1)), ((curb.x0, curb.z1), (curb.x0, curb.z0))].into_iter().enumerate() {
                // Sides: 0 north, 1 east, 2 south, 3 west -> walk index.
                let has = [walk[0], walk[3], walk[1], walk[2]][k];
                if !has {
                    continue;
                }
                let len = (b.0 - a.0).hypot(b.1 - a.1);
                let n = (len / 1300.0).floor().max(1.0) as usize;
                for s in 0..n {
                    let t = (s as f64 + 0.5) / n as f64;
                    let (x, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    self.lamps.push([x, self.terrain.at(x, z) + CURB, z]);
                }
            }
            // Pedestrians stroll round the middle of the sidewalk.
            if walk.iter().filter(|w| **w).count() >= 3 {
                let m = r.inset(WALK / 2.0);
                self.walks.push(m.ring());
            }
        }
    }

    fn add_tree(&mut self, x: f64, z: f64, kind: Tree, solid: bool) {
        let y = self.terrain.at(x, z) + CURB;
        self.trees.push(([x, y, z], kind));
        if solid {
            self.solids.push(Solid { ring: octagon([x, z], 50.0, 8), y0: y - 40.0, y1: y + 500.0 });
        }
    }

    fn add_greenery(&mut self, rng: &mut Rng) {
        let blocks = self.blocks.clone();
        for b in &blocks {
            let r = b.rect.inset(250.0);
            match b.kind {
                Use::Park => {
                    // Paths cross the park through its middle (where the fountain stands, if any).
                    let c = b.rect.center();
                    let mut z = r.z0;
                    while z <= r.z1 {
                        let mut x = r.x0;
                        while x <= r.x1 {
                            let (px, pz) = (x + rng.range(-150.0, 150.0), z + rng.range(-150.0, 150.0));
                            let on_path = (px - c[0]).abs() < 450.0 || (pz - c[1]).abs() < 450.0;
                            let near_fountain = b.landmark.is_some() && (px - c[0]).hypot(pz - c[1]) < 1000.0;
                            if !on_path && !near_fountain && r.contains(px, pz) {
                                self.add_tree(px, pz, Tree::Bubbly, true);
                            }
                            x += 650.0;
                        }
                        z += 650.0;
                    }
                }
                Use::Woods => {
                    let c = b.rect.center();
                    let mut z = r.z0;
                    while z <= r.z1 {
                        let mut x = r.x0;
                        while x <= r.x1 {
                            let (px, pz) = (x + rng.range(-180.0, 180.0), z + rng.range(-180.0, 180.0));
                            // A track winds through east to west.
                            let track = c[1] + 500.0 * ((px - c[0]) / 900.0).sin();
                            if (pz - track).abs() > 420.0 && r.contains(px, pz) {
                                self.add_tree(px, pz, Tree::Pine, true);
                            }
                            x += 520.0;
                        }
                        z += 520.0;
                    }
                }
                Use::Field => {
                    for k in 0..10 {
                        let t = k as f64 / 10.0;
                        let x = r.x0 + (r.x1 - r.x0) * t;
                        self.add_tree(x + 150.0, r.z0, Tree::Bubbly, true);
                    }
                }
                Use::Strip => {
                    // Palms along the sea walk.
                    let mut x = WALL_W + 600.0;
                    while x < WALL_E - 400.0 {
                        let clear = (x - 6200.0).abs() > 900.0 && (x - ISLAND[0]).abs() > 800.0;
                        if clear {
                            self.add_tree(x, 10250.0, Tree::Palm, true);
                            let lx = x + 800.0;
                            self.lamps.push([lx, self.terrain.at(lx, 10070.0) + CURB, 10070.0]);
                        }
                        x += 1600.0;
                    }
                }
                Use::Plaza => {
                    // Four trees at the plaza's corners (not where stalls or the stadium crowd them).
                    let busy = b.landmark.is_some_and(|k| matches!(self.landmarks[k].kind, Kind::Market | Kind::Stadium));
                    if busy {
                        continue;
                    }
                    let r = b.rect.inset(300.0);
                    for (x, z) in [(r.x0, r.z0), (r.x1, r.z0), (r.x0, r.z1), (r.x1, r.z1)] {
                        self.add_tree(x, z, Tree::Bubbly, true);
                    }
                }
                Use::Buildings => {}
            }
        }
    }

    fn ground(&self, p: [f64; 2]) -> f64 {
        self.terrain.at(p[0], p[1])
    }

    fn add_landmarks(&mut self) {
        let lms = self.landmarks.clone();
        for l in &lms {
            let g = self.ground(l.at) + CURB;
            let a = l.at;
            let deco = |model: &'static str, pos: V3, yaw: f64, scale: f64| Decor { model, pos, yaw, scale, billboard: false };
            match l.kind {
                Kind::Lighthouse => {
                    let g = self.ground(a);
                    self.solids.push(Solid { ring: octagon(a, 360.0, 12), y0: g - 50.0, y1: g + 3000.0 });
                }
                Kind::Clocktower => {
                    self.solids.push(Solid { ring: Rect::new(a[0] - 380.0, a[1] - 380.0, a[0] + 380.0, a[1] + 380.0).ring(), y0: g - 60.0, y1: g + 3300.0 });
                    self.decor.push(deco("actors/star/star_geo.glb", [a[0], g + 4000.0, a[1]], 0.0, 4.0));
                }
                Kind::Market => {
                    for (zc, row) in [(6800.0, 0), (7550.0, 1)] {
                        for (k, xc) in [1000.0, 1700.0, 2400.0, 3100.0].into_iter().enumerate() {
                            let r = Rect::new(xc - 250.0, zc - 150.0, xc + 250.0, zc + 150.0);
                            let (lo, hi) = self.terrain.range(&r);
                            self.stalls.push((r, hi + CURB + 300.0));
                            self.solids.push(Solid { ring: r.ring(), y0: lo, y1: hi + CURB + 300.0 });
                            let _ = (row, k);
                        }
                    }
                }
                Kind::Observatory => {
                    self.solids.push(Solid { ring: octagon(a, 680.0, 16), y0: g - 60.0, y1: g + 1500.0 });
                }
                Kind::Station => {
                    let hall = Rect::new(5200.0, -8200.0, 7600.0, -7400.0);
                    let (lo, hi) = self.terrain.range(&hall);
                    self.solids.push(Solid { ring: hall.ring(), y0: lo, y1: hi + CURB + 1000.0 });
                    let p = [a[0], a[1] + 400.0];
                    let pg = self.ground(p) + CURB;
                    self.solids.push(Solid { ring: octagon(p, 470.0, 12), y0: pg - 40.0, y1: pg + 610.0 });
                    self.decor.push(deco("actors/warp_pipe/warp_pipe_geo.glb", [p[0], pg, p[1]], 0.0, 3.0));
                }
                Kind::Stadium => {
                    let c = [10800.0, 5800.0];
                    let ring: Vec<[f64; 2]> = (0..24).map(|k| {
                        let t = (k as f64 + 0.5) * std::f64::consts::TAU / 24.0;
                        [c[0] + 1150.0 * t.cos(), c[1] + 1950.0 * t.sin()]
                    }).collect();
                    let g = self.ground(c) + CURB;
                    self.solids.push(Solid { ring, y0: g - 40.0, y1: g + 900.0 });
                }
                Kind::Fountain => {
                    self.solids.push(Solid { ring: octagon(a, 460.0, 16), y0: g - 60.0, y1: g + 130.0 });
                    self.solids.push(Solid { ring: octagon(a, 110.0, 8), y0: g, y1: g + 650.0 });
                    self.decor.push(deco("actors/star/star_geo.glb", [a[0], g + 900.0, a[1]], 0.0, 2.5));
                }
                Kind::Pier => {
                    self.pier = vec![Rect::new(5800.0, SHORE, 6600.0, 14000.0), Rect::new(5000.0, 14000.0, 7400.0, 15200.0)];
                    let (y0, y1) = (PIER_Y - 10.0, PIER_Y + 160.0);
                    let w = |a: [f64; 2], b: [f64; 2]| Wall { a, b, y0, y1 };
                    self.rails = vec![
                        w([5800.0, SHORE + 100.0], [5800.0, 14000.0]),
                        w([6600.0, SHORE + 100.0], [6600.0, 14000.0]),
                        w([5000.0, 14000.0], [5800.0, 14000.0]),
                        w([6600.0, 14000.0], [7400.0, 14000.0]),
                        w([5000.0, 14000.0], [5000.0, 15200.0]),
                        w([7400.0, 14000.0], [7400.0, 15200.0]),
                        w([5000.0, 15200.0], [7400.0, 15200.0]),
                    ];
                    self.decor.push(deco("actors/cannon_base/cannon_base_geo.glb", [6200.0, PIER_Y + 100.0, 15000.0], 0.0, 1.6));
                    self.decor.push(deco("actors/cannon_barrel/cannon_barrel_geo.glb", [6200.0, PIER_Y + 150.0, 15000.0], 0.0, 1.6));
                    self.solids.push(Solid { ring: octagon([6200.0, 15000.0], 190.0, 8), y0: PIER_Y - 10.0, y1: PIER_Y + 300.0 });
                }
                Kind::Windmill => {
                    self.solids.push(Solid { ring: octagon(a, 480.0, 8), y0: g - 60.0, y1: g + 1900.0 });
                }
                Kind::Chomp => {
                    self.solids.push(Solid { ring: octagon(a, 330.0, 12), y0: g - 60.0, y1: g + 220.0 });
                    self.decor.push(deco("actors/poundable_pole/wooden_post_geo.glb", [a[0] + 520.0, g, a[1] - 200.0], 0.0, 1.5));
                    self.solids.push(Solid { ring: octagon([a[0] + 520.0, a[1] - 200.0], 150.0, 8), y0: g - 40.0, y1: g + 600.0 });
                    self.decor.push(deco("actors/chain_chomp/chain_chomp_geo.glb", [a[0], g + 760.0, a[1]], 180.0, 3.0));
                }
                Kind::Keep => {
                    self.solids.push(Solid { ring: Rect::new(a[0] - 520.0, a[1] - 520.0, a[0] + 520.0, a[1] + 520.0).ring(), y0: g - 60.0, y1: g + 2200.0 });
                    for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                        let t = [a[0] + dx * 560.0, a[1] + dz * 560.0];
                        self.solids.push(Solid { ring: octagon(t, 200.0, 8), y0: g - 60.0, y1: g + 2600.0 });
                    }
                    self.decor.push(deco("actors/door/castle_door_geo.glb", [a[0] - 150.0, g, a[1] + 525.0], 0.0, 2.0));
                }
            }
            // A wooden signpost beside every drop-off.
            let s = [l.stop[0] + 420.0, l.stop[1]];
            let sy = match l.kind {
                Kind::Pier => PIER_Y,
                Kind::Lighthouse => self.ground(s),
                _ => self.ground(s) + CURB,
            };
            self.decor.push(Decor { model: "actors/wooden_signpost/wooden_signpost_geo.glb", pos: [s[0], sy, s[1]], yaw: 0.0, scale: 1.4, billboard: false });
        }
    }

    fn add_walls(&mut self) {
        let t = &self.terrain;
        let wall = |a: [f64; 2], b: [f64; 2]| {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for k in 0..=20 {
                let f = k as f64 / 20.0;
                let h = t.at(a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f);
                lo = lo.min(h);
                hi = hi.max(h);
            }
            Wall { a, b, y0: lo - 600.0, y1: hi + 700.0 }
        };
        let (w, e, n) = (WALL_W - 100.0, WALL_E + 100.0, WALL_N - 100.0);
        // The banked corners are cut off at 45 degrees.
        self.walls = vec![
            wall([w, -12700.0], [w, 12600.0]),
            wall([e, -12700.0], [e, 12600.0]),
            wall([-13300.0, n], [12700.0, n]),
            wall([w, -12700.0], [-13300.0, n]),
            wall([12700.0, n], [e, -12700.0]),
        ];
    }

    fn add_ramps(&mut self) {
        for (at, dir) in [([2000.0, 2200.0], [1.0, 0.0]), ([-4800.0, 7400.0], [0.0, 1.0])] {
            let base = self.terrain.at(at[0], at[1]);
            self.ramps.push(Ramp { at, dir, width: 520.0, length: 1100.0, height: 250.0, base });
        }
    }

    fn add_traffic_routes(&mut self) {
        let p = |a: usize, s: usize| [AVENUES[a].0, STREETS[s].0];
        self.loops = vec![
            vec![p(0, 4), p(6, 4), p(6, 6), p(0, 6)],
            vec![p(1, 1), p(3, 1), p(3, 3), p(1, 3)],
            vec![p(2, 0), p(6, 0), p(6, 2), p(2, 2)],
            vec![p(4, 2), p(4, 5), p(5, 5), p(5, 2)],
        ];
    }

    /// The raised blocks (sidewalks, parks, plazas): where the ground is at curb height.
    pub fn plinth_at(&self, x: f64, z: f64) -> Option<&Block> {
        self.blocks.iter().find(|b| b.rect.inside(x, z))
    }

    /// The drivable floor height under `(x, z)` (road, block or pier), ignoring solids.
    pub fn floor(&self, x: f64, z: f64) -> f64 {
        if self.pier.iter().any(|r| r.contains(x, z)) {
            return PIER_Y;
        }
        self.terrain.at(x, z) + if self.plinth_at(x, z).is_some() { CURB } else { 0.0 }
    }
}

/// The eleven destinations.
pub fn landmarks() -> Vec<Landmark> {
    let l = |name, the, kind, at: [f64; 2], stop: [f64; 2], color| Landmark { name, the, kind, at, stop, color };
    vec![
        l("Lighthouse", true, Kind::Lighthouse, [ISLAND[0], ISLAND[1] + 100.0], [ISLAND[0], 12800.0], [1.0, 0.45, 0.4]),
        l("Clocktower Plaza", false, Kind::Clocktower, [-2400.0, 4300.0], [-2400.0, 3500.0], [1.0, 0.85, 0.4]),
        l("Harbor Market", false, Kind::Market, [2000.0, 7200.0], [2000.0, 8150.0], [1.0, 0.6, 0.3]),
        l("Observatory", true, Kind::Observatory, [-7100.0, -11100.0], [-7100.0, -10000.0], [0.75, 0.8, 1.0]),
        l("Pipe Station", false, Kind::Station, [6400.0, -7300.0], [6400.0, -6100.0], [0.4, 0.95, 0.45]),
        l("Stadium", true, Kind::Stadium, [10800.0, 5800.0], [10800.0, 3450.0], [0.95, 0.4, 0.95]),
        l("Fountain Park", false, Kind::Fountain, [-7100.0, 100.0], [-7100.0, 950.0], [0.45, 0.85, 1.0]),
        l("Pier", true, Kind::Pier, [6200.0, 14600.0], [6200.0, 14500.0], [0.8, 0.6, 0.35]),
        l("Windmill", true, Kind::Windmill, [10800.0, -11200.0], [10800.0, -10000.0], [0.95, 0.95, 0.6]),
        l("Chomp Square", false, Kind::Chomp, [-11400.0, 4300.0], [-11400.0, 3500.0], [0.75, 0.75, 0.8]),
        l("Old Keep", true, Kind::Keep, [2000.0, -3500.0], [2000.0, -2600.0], [0.85, 0.7, 0.55]),
    ]
}

// ---------------------------------------------------------------------------------------------
// Collision
// ---------------------------------------------------------------------------------------------

/// Whether the ground square whose low corner is grid point `(i, j)` gets collision: everything inside the walls and
/// the whole shore and sea; not under a raised block (which has its own floor) nor the backdrop hills.
fn ground_square(city: &City, x: f64, z: f64) -> bool {
    let (cx, cz) = (x + G / 2.0, z + G / 2.0);
    let inside = cx > WALL_W - 400.0 && cx < WALL_E + 400.0 && cz > WALL_N - 400.0;
    (inside || cz > SHORE) && city.plinth_at(cx, cz).is_none()
}

/// Add a floor quad over grid square `(i, j)` at the terrain plus `lift`, wound to face up.
fn floor_square(world: &mut CollisionWorld, t: &Terrain, i: usize, j: usize, lift: f64, o: &SurfaceOptions) {
    let p = |i: usize, j: usize| [X0 + i as f64 * G, t.grid(i, j) + lift, Z0 + j as f64 * G];
    let (a, b, c, d) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
    world.add_triangle(a, c, b, o);
    world.add_triangle(a, d, c, o);
}

/// Walls round a convex footprint plus a flat top.
fn add_solid(world: &mut CollisionWorld, s: &Solid, o: &SurfaceOptions) {
    let n = s.ring.len() as f64;
    let c = [s.ring.iter().map(|p| p[0]).sum::<f64>() / n, s.ring.iter().map(|p| p[1]).sum::<f64>() / n];
    for k in 0..s.ring.len() {
        let (a, b) = (s.ring[k], s.ring[(k + 1) % s.ring.len()]);
        // Outward: away from the centre.
        let mid = [(a[0] + b[0]) / 2.0 - c[0], (a[1] + b[1]) / 2.0 - c[1]];
        let quad = [[a[0], s.y0, a[1]], [b[0], s.y0, b[1]], [b[0], s.y1, b[1]], [a[0], s.y1, a[1]]];
        let mut into = vec![];
        crate::experiments::geometry::add_face(world, &quad, [mid[0], 0.0, mid[1]], &mut into, o);
    }
    let top: Vec<[f64; 3]> = s.ring.iter().map(|p| [p[0], s.y1, p[1]]).collect();
    let mut into = vec![];
    crate::experiments::geometry::add_face(world, &top, [0.0, 1.0, 0.0], &mut into, o);
}

/// A thin wall along a segment (thickness `t`).
fn wall_solid(w: &Wall, t: f64) -> Solid {
    let (dx, dz) = (w.b[0] - w.a[0], w.b[1] - w.a[1]);
    let len = dx.hypot(dz).max(1.0);
    let (nx, nz) = (-dz / len * t / 2.0, dx / len * t / 2.0);
    Solid { ring: vec![[w.a[0] + nx, w.a[1] + nz], [w.b[0] + nx, w.b[1] + nz], [w.b[0] - nx, w.b[1] - nz], [w.a[0] - nx, w.a[1] - nz]], y0: w.y0, y1: w.y1 }
}

/// The ramp's faces: the slope, the back drop and the two sides (no underside).
pub fn ramp_corners(r: &Ramp) -> ([f64; 3], [f64; 3], [f64; 3], [f64; 3], [f64; 3], [f64; 3]) {
    let (fx, fz) = (r.dir[0], r.dir[1]);
    let (sx, sz) = (-fz * r.width / 2.0, fx * r.width / 2.0);
    let (hx, hz) = (fx * r.length / 2.0, fz * r.length / 2.0);
    let y = r.base;
    let lo_l = [r.at[0] - hx + sx, y, r.at[1] - hz + sz];
    let lo_r = [r.at[0] - hx - sx, y, r.at[1] - hz - sz];
    let top_l = [r.at[0] + hx + sx, y + r.height, r.at[1] + hz + sz];
    let top_r = [r.at[0] + hx - sx, y + r.height, r.at[1] + hz - sz];
    let back_l = [top_l[0], y - 20.0, top_l[2]];
    let back_r = [top_r[0], y - 20.0, top_r[2]];
    (lo_l, lo_r, top_l, top_r, back_l, back_r)
}

pub fn collision(city: &City) -> CollisionWorld {
    use crate::experiments::geometry::add_face;
    let mut world = CollisionWorld::new(jumpman_sim::collision::CELL_SIZE, BOUNDARY);
    world.water_boxes = vec![WaterBox(1.0, -BOUNDARY, SHORE + 50.0, BOUNDARY, BOUNDARY, SEA_LEVEL)];
    let o = SurfaceOptions::default();
    let mut into = vec![];
    // Ramps first: their low edge ties with the road under it and must win (floors keep insertion order on ties).
    for r in &city.ramps {
        let (lo_l, lo_r, top_l, top_r, back_l, back_r) = ramp_corners(r);
        add_face(&mut world, &[lo_l, lo_r, top_r, top_l], [0.0, 1.0, 0.0], &mut into, &o);
        add_face(&mut world, &[top_l, top_r, back_r, back_l], [r.dir[0], 0.0, r.dir[1]], &mut into, &o);
        let side = [-r.dir[1], 0.0, r.dir[0]];
        add_face(&mut world, &[lo_l, top_l, back_l], side, &mut into, &o);
        add_face(&mut world, &[lo_r, top_r, back_r], [-side[0], 0.0, -side[2]], &mut into, &o);
    }
    // The pier deck over the sea.
    for r in &city.pier {
        let q = [[r.x0, PIER_Y, r.z0], [r.x1, PIER_Y, r.z0], [r.x1, PIER_Y, r.z1], [r.x0, PIER_Y, r.z1]];
        add_face(&mut world, &q, [0.0, 1.0, 0.0], &mut into, &o);
    }
    let t = &city.terrain;
    for j in 0..t.nz - 1 {
        for i in 0..t.nx - 1 {
            let (x, z) = (X0 + i as f64 * G, Z0 + j as f64 * G);
            let (cx, cz) = (x + G / 2.0, z + G / 2.0);
            if city.plinth_at(cx, cz).is_some() {
                floor_square(&mut world, t, i, j, CURB, &o);
            } else if ground_square(city, x, z) {
                floor_square(&mut world, t, i, j, 0.0, &o);
            }
        }
    }
    for s in &city.solids {
        add_solid(&mut world, s, &o);
    }
    for w in city.walls.iter() {
        add_solid(&mut world, &wall_solid(w, 200.0), &o);
    }
    for w in city.rails.iter() {
        add_solid(&mut world, &wall_solid(w, 40.0), &o);
    }
    world
}

/// The course the shell loads: the town's collision, its spawn on Seaview Boulevard, the sea, and the decorations
/// from the player's own import (trees, signposts, the station's pipe...), skipped where the import lacks them.
pub fn load(request: CourseRequest) -> LoadedCourse {
    let c = city();
    let world = collision(c);
    let mut props: Vec<Prop> = c.decor.iter().map(|d| Prop { model: d.model.into(), pos: d.pos, yaw: d.yaw, rotation: None, scale: d.scale, billboard: d.billboard, scroll_t: 0.0, spin_z: 0.0 }).collect();
    for (p, kind) in &c.trees {
        let (model, scale) = tree_model(*kind);
        props.push(Prop { model: model.into(), pos: *p, yaw: 0.0, rotation: None, scale, billboard: true, scroll_t: 0.0, spin_z: 0.0 });
    }
    LoadedCourse {
        request,
        name: "Breezeport".into(),
        visual: CourseVisual::Glb { models: vec![] },
        world: Arc::new(world),
        spawn: SpawnPoint { action: None, pos: c.spawn, face_yaw: c.spawn_yaw },
        death_height: -3000.0,
        sky: None,
        objects: ObjectManager::new(vec![], None, None),
        props,
        coins: vec![],
        red_coins: vec![],
        doors: vec![],
        warp_spawns: Default::default(),
        fading_warps: vec![],
        death_warp: None,
        fall_warp: None,
        success_entry: None,
        success_area: None,
        success_course: None,
        skipped_behaviors: vec![],
        extras: Default::default(),
    }
}

/// The imported tree model for a kind of tree, and its scale.
pub fn tree_model(kind: Tree) -> (&'static str, f64) {
    match kind {
        Tree::Bubbly => ("actors/tree/bubbly_tree_geo.glb", 0.95),
        Tree::Palm => ("actors/tree/palm_tree_geo.glb", 1.35),
        Tree::Pine => ("actors/tree/spiky_tree_geo.glb", 1.3),
    }
}

// ---------------------------------------------------------------------------------------------
// Traffic
// ---------------------------------------------------------------------------------------------

/// Lane offset from a road's centre line (to the driver's right).
pub const LANE: f64 = 380.0;
/// Cruising speed (world units a second).
pub const CAR_SPEED: f64 = 820.0;
/// A kart this close to a car (centre to centre, across the ground) bumps it.
pub const BUMP_RADIUS: f64 = 270.0;

#[derive(Clone, Debug)]
pub struct Lane {
    pub pts: Vec<[f64; 2]>,
    pub len: f64,
}

impl Lane {
    /// The lane of a closed loop of road centres driven in order (or reversed), offset to the right.
    pub fn new(center: &[[f64; 2]], reverse: bool) -> Lane {
        let mut c: Vec<[f64; 2]> = center.to_vec();
        if reverse {
            c.reverse();
        }
        let n = c.len();
        let mut pts = vec![];
        for k in 0..n {
            let (p, a, b) = (c[(k + n - 1) % n], c[k], c[(k + 1) % n]);
            let right = |u: [f64; 2], v: [f64; 2]| {
                let (dx, dz) = (v[0] - u[0], v[1] - u[1]);
                let l = dx.hypot(dz).max(1.0);
                // Facing +z, the driver's right is -x.
                [-dz / l, dx / l]
            };
            let (r1, r2) = (right(p, a), right(a, b));
            pts.push([a[0] + (r1[0] + r2[0]) * LANE, a[1] + (r1[1] + r2[1]) * LANE]);
        }
        let len = (0..n).map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % n]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        }).sum();
        Lane { pts, len }
    }

    /// The point `s` along the lane.
    pub fn at(&self, s: f64) -> [f64; 2] {
        let mut s = s.rem_euclid(self.len);
        let n = self.pts.len();
        for k in 0..n {
            let (a, b) = (self.pts[k], self.pts[(k + 1) % n]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            if s <= l {
                let t = s / l.max(1e-6);
                return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            }
            s -= l;
        }
        self.pts[0]
    }
}

#[derive(Clone, Debug)]
pub struct Car {
    pub lane: usize,
    pub s: f64,
    pub speed: f64,
    pub pos: V3,
    /// SM64 heading (radians; forward is (sin, cos)).
    pub yaw: f64,
    pub color: usize,
    /// Seconds stopped after a bump.
    pub pause: f64,
    /// Seconds before this car can bump the kart again.
    pub cool: f64,
}

#[derive(Clone, Debug)]
pub struct Traffic {
    pub lanes: Vec<Lane>,
    pub cars: Vec<Car>,
}

impl Traffic {
    pub fn new(city: &City) -> Traffic {
        let mut lanes = vec![];
        for l in &city.loops {
            lanes.push(Lane::new(l, false));
            lanes.push(Lane::new(l, true));
        }
        // Cars per lane, spread out along it.
        let per = [2usize, 2, 1, 1, 1, 1, 1, 1];
        let mut cars = vec![];
        for (li, lane) in lanes.iter().enumerate() {
            let n = per.get(li).copied().unwrap_or(1);
            for k in 0..n {
                let s = lane.len * (k as f64 + 0.3 * li as f64) / n as f64;
                cars.push(Car { lane: li, s, speed: CAR_SPEED, pos: [0.0; 3], yaw: 0.0, color: cars.len(), pause: 0.0, cool: 0.0 });
            }
        }
        let mut t = Traffic { lanes, cars };
        t.place(city);
        t
    }

    fn place(&mut self, city: &City) {
        for car in &mut self.cars {
            let lane = &self.lanes[car.lane];
            let (p, a, b) = (lane.at(car.s), lane.at(car.s - 160.0), lane.at(car.s + 160.0));
            car.pos = [p[0], city.terrain.at(p[0], p[1]), p[1]];
            car.yaw = (b[0] - a[0]).atan2(b[1] - a[1]);
        }
    }

    /// One step of `dt` seconds. Cars stop for a kart just ahead of them in their lane.
    pub fn step(&mut self, city: &City, kart: V3, dt: f64) {
        for car in &mut self.cars {
            car.pause = (car.pause - dt).max(0.0);
            car.cool = (car.cool - dt).max(0.0);
            let (fx, fz) = (car.yaw.sin(), car.yaw.cos());
            let (dx, dz) = (kart[0] - car.pos[0], kart[2] - car.pos[2]);
            let ahead = dx * fx + dz * fz;
            let side = (dx * fz - dz * fx).abs();
            let blocked = ahead > 0.0 && ahead < 700.0 && side < 260.0 && (kart[1] - car.pos[1]).abs() < 300.0;
            let want = if car.pause > 0.0 || blocked { 0.0 } else { CAR_SPEED };
            car.speed += (want - car.speed).clamp(-2400.0 * dt, 900.0 * dt);
            car.s += car.speed * dt;
        }
        self.place(city);
    }

    /// The kart at `kart` touching a car: the direction to push it away (x, z), once per car a second.
    pub fn bump(&mut self, kart: V3) -> Option<[f64; 2]> {
        for car in &mut self.cars {
            let (dx, dz) = (kart[0] - car.pos[0], kart[2] - car.pos[2]);
            let d = dx.hypot(dz);
            if d < BUMP_RADIUS && (kart[1] - car.pos[1]).abs() < 250.0 && car.cool <= 0.0 {
                car.pause = 1.2;
                car.cool = 1.0;
                return Some(if d > 1.0 { [dx / d, dz / d] } else { [car.yaw.sin(), car.yaw.cos()] });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_is_the_same_every_time() {
        let (a, b) = (City::build(), City::build());
        assert_eq!(a.buildings.len(), b.buildings.len());
        for (x, y) in a.buildings.iter().zip(&b.buildings) {
            assert_eq!(x.rect, y.rect);
            assert_eq!(x.top, y.top);
            assert_eq!(x.style, y.style);
        }
        assert_eq!(a.trees.len(), b.trees.len());
        assert_eq!(a.solids.len(), b.solids.len());
        assert!(a.buildings.len() > 80, "{} buildings", a.buildings.len());
        assert_eq!(a.landmarks.len(), 11);
    }

    #[test]
    fn every_street_and_block_lies_on_the_grid() {
        let c = city();
        let on = |v: f64| (v / G - (v / G).round()).abs() < 1e-9;
        for b in &c.blocks {
            assert!(on(b.rect.x0) && on(b.rect.x1) && on(b.rect.z0) && on(b.rect.z1), "{:?}", b.rect);
        }
        for (x, w) in AVENUES.iter().chain(STREETS.iter()) {
            assert!(on(x - w / 2.0) && on(x + w / 2.0));
        }
    }

    #[test]
    fn the_collision_has_floor_everywhere_on_the_roads() {
        let c = city();
        let world = collision(c);
        // Every road centre line, sampled every 100 units between the walls: a floor at the road's height.
        let mut checked = 0;
        for (x, _) in AVENUES {
            let mut z = WALL_N + 50.0;
            while z < 10000.0 {
                if c.ramps.iter().any(|r| (r.at[0] - x).abs() < 700.0 && (r.at[1] - z).abs() < 700.0) {
                    z += 100.0;
                    continue;
                }
                let want = c.floor(x, z);
                let hit = world.find_floor(x, want + 50.0, z);
                assert!(hit.surface.is_some() && (hit.height - want).abs() < 2.0, "hole at ({x}, {z}): {} vs {want}", hit.height);
                checked += 1;
                z += 100.0;
            }
        }
        for (z, _) in STREETS {
            let mut x = WALL_W + 50.0;
            while x < WALL_E - 50.0 {
                if c.ramps.iter().any(|r| (r.at[0] - x).abs() < 700.0 && (r.at[1] - z).abs() < 700.0) || c.blocks.iter().any(|b| b.rect.inside(x, z)) {
                    x += 100.0;
                    continue;
                }
                let want = c.floor(x, z);
                let hit = world.find_floor(x, want + 50.0, z);
                assert!(hit.surface.is_some() && (hit.height - want).abs() < 2.0, "hole at ({x}, {z}): {} vs {want}", hit.height);
                checked += 1;
                x += 100.0;
            }
        }
        assert!(checked > 3000);
        // Sidewalks stand a curb above the road, and the pier over the sea.
        let b = c.blocks.iter().find(|b| b.kind == Use::Buildings).unwrap();
        let (x, z) = (b.rect.x0 + 100.0, b.rect.z0 + 100.0);
        let hit = world.find_floor(x, c.terrain.at(x, z) + 200.0, z);
        assert!((hit.height - c.terrain.at(x, z) - CURB).abs() < 2.0);
        assert!((world.find_floor(6200.0, 500.0, 12000.0).height - PIER_Y).abs() < 1.0);
        assert!(world.water_level(6200.0, 16000.0) > world.find_floor(6200.0, 0.0, 16000.0).height + 300.0, "deep sea off the pier");
    }

    #[test]
    fn the_hill_climbs_north_and_levels_off_at_the_crossings() {
        let c = city();
        let x = AVENUES[2].0;
        let h = |z: f64| c.terrain.at(x, z);
        assert!(h(5000.0).abs() < 1.0);
        assert!(h(-12000.0) > 1700.0);
        // The crossing at Keep Row is level; the climb below it is steep.
        assert!((h(-1200.0) - h(-2000.0)).abs() < 30.0);
        assert!(h(-1000.0) - h(0.0) > 200.0);
        // Steep but drivable: no stretch steeper than the road map allows.
        let mut z = 1400.0;
        while z > -13000.0 {
            let slope = (h(z - 200.0) - h(z)).abs() / 200.0;
            assert!(slope < 0.4, "slope {slope} at {z}");
            z -= 200.0;
        }
    }

    #[test]
    fn cars_follow_their_lanes_and_stop_for_the_kart() {
        let c = city();
        let mut t = Traffic::new(c);
        assert!(t.cars.len() >= 8);
        let start: Vec<V3> = t.cars.iter().map(|c| c.pos).collect();
        for _ in 0..60 {
            t.step(c, [1e6, 0.0, 1e6], 1.0 / 30.0);
        }
        for (car, s) in t.cars.iter().zip(&start) {
            let moved = (car.pos[0] - s[0]).hypot(car.pos[2] - s[2]);
            assert!(moved > 400.0, "car moved {moved}");
            // On a road (not up on a block) and on its lane's ground.
            assert!(c.plinth_at(car.pos[0], car.pos[2]).is_none(), "car on a block at {:?}", car.pos);
        }
        // A kart parked just ahead of a car: it stops, and touching it bumps.
        let car = t.cars[0].clone();
        let kart = [car.pos[0] + car.yaw.sin() * 400.0, car.pos[1], car.pos[2] + car.yaw.cos() * 400.0];
        for _ in 0..60 {
            t.step(c, kart, 1.0 / 30.0);
        }
        assert!(t.cars[0].speed < 1.0);
        assert!(t.bump([t.cars[0].pos[0] + 100.0, t.cars[0].pos[1], t.cars[0].pos[2]]).is_some());
        assert!(t.bump([t.cars[0].pos[0] + 100.0, t.cars[0].pos[1], t.cars[0].pos[2]]).is_none(), "once a second");
    }
}
