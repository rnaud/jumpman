//! Breezeport: Kart Courier's own seaside hill town, built in code from one fixed layout (no game data needed).
//!
//! The town sits in a bay: the sea along the south and the east, mountains on the north and the west. Five districts
//! read at a glance:
//!
//! - **Old Town** (west): narrow winding cobbled lanes over Keep Hill, brick and stone houses, arches over the lanes,
//!   the Old Keep on the hilltop and Chomp Square.
//! - **Downtown** (centre): the towers, Grand Boulevard, the Breeze Diagonal cutting across the grid through the Star
//!   Circle roundabout, and Clocktower Plaza, a stepped plaza to launch off.
//! - **Hillside** (north): villas on three terraces; Grand Boulevard and the hill streets drop straight down toward
//!   the sea (big air at every terrace), switchbacks wind up the west side, the Observatory crowns the summit.
//! - **Harbor** (east of the canal): warehouses, cranes, crates, a market arcade to drive through, the Stadium, the
//!   long Pier and the Mole, whose row of warehouse roofs a ramp lets you drive along.
//! - **Beach strip** (south-west): drivable sand and palms along the curving Shore Drive; the Lighthouse stands on
//!   its island at the end of a causeway.
//!
//! A canal runs from the hill foot to the sea between Downtown and the Harbor: three bridges (one arched), an arched
//! footbridge and a ramp where Tide Street ends at the water. The rocky Spine ridge splits the Harbor and the cliff
//! road from the hill; First Terrace runs through it in a tunnel. Cliff Drive runs along the sea cliffs to the
//! Windmill. Eleven landmarks are the destinations passengers ask for.
//!
//! Streets are ribbons laid over the ground; everything that is not a building, a wall or the sea can be driven (the
//! sidewalks, the parks, the beach), which is where the shortcuts are.
//!
//! This module is engine-free: the layout ([`City`]), its terrain, its collision world in the simulation's format,
//! the course the shell loads ([`load`]), and the ambient traffic that drives the streets ([`Traffic`]). How it looks is
//! `experiments::courier_city_view`. Everything is deterministic: the same city every run, so the road map, the
//! landmarks and the tests are stable.
use super::world::{CourseRequest, CourseVisual, LoadedCourse, Prop};
use jumpman_sim::collision::{CollisionWorld, SurfaceOptions, WaterBox};
use jumpman_sim::mario_runtime::SpawnPoint;
use jumpman_sim::object_manager::ObjectManager;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

pub type V3 = [f64; 3];

/// The course id the shell loads the town by (not listed with the game's courses: only Kart Courier drives it).
pub const COURSE_ID: &str = "courier_city";
pub const NAME: &str = "BREEZEPORT";
/// Terrain grid spacing (world units).
pub const G: f64 = 200.0;
/// The terrain's extent (the drivable town sits well within).
pub const X0: f64 = -17000.0;
pub const X1: f64 = 17000.0;
pub const Z0: f64 = -17000.0;
pub const Z1: f64 = 18000.0;
/// The world's horizontal boundary.
pub const BOUNDARY: f64 = 18000.0;
pub const SEA_LEVEL: f64 = -80.0;
/// The town's road map leaves out slots narrower than twice this (a kart wedges in them).
pub const KART_ROOM: f64 = 160.0;
/// The pier deck height.
pub const PIER_Y: f64 = 60.0;

/// The hill: (z, height) knots from the flat lowland north to the summit. Each climb levels off on a terrace (where a
/// street runs across it); a kart going down the hill fast takes off where the terrace ends.
const HILL: [(f64, f64); 7] = [(-2400.0, 0.0), (-4000.0, 600.0), (-5600.0, 600.0), (-7200.0, 1200.0), (-8800.0, 1200.0), (-10200.0, 1750.0), (-13000.0, 1750.0)];
/// The terrace streets' z (First Terrace, High Terrace, Summit Road) and Foothill Road.
pub const FOOTHILL_Z: f64 = -1600.0;
pub const TERRACE_Z: [f64; 3] = [-4800.0, -8000.0, -10800.0];

/// The south coast's waterline: (x, z) knots.
const ZS: [(f64, f64); 13] = [(-22000.0, 9400.0), (-14600.0, 9400.0), (-12800.0, 9900.0), (-11000.0, 10200.0), (-8000.0, 10800.0), (-4600.0, 11400.0), (-1200.0, 11200.0), (2000.0, 10600.0), (4400.0, 9800.0), (8400.0, 9800.0), (11600.0, 10200.0), (13600.0, 10400.0), (22000.0, 10400.0)];
/// The east coast's waterline: (z, x) knots.
const XE: [(f64, f64); 9] = [(-22000.0, 13000.0), (-12000.0, 13000.0), (-9000.0, 12800.0), (-6000.0, 13000.0), (-3000.0, 12700.0), (0.0, 13000.0), (3000.0, 13400.0), (6000.0, 13400.0), (22000.0, 13400.0)];
/// The harbor basin (open to the sea in the south).
pub const BASIN: [f64; 3] = [8400.0, 11000.0, 5600.0];
/// The canal: its water's half width and its north end.
pub const CANAL_HALF: f64 = 350.0;
pub const CANAL_N: f64 = -800.0;
/// Keep Hill (Old Town): centre.
pub const KEEP_HILL: [f64; 2] = [-9600.0, 2200.0];
/// The lighthouse island: centre and flat radius; the causeway runs north from it to the beach.
pub const ISLAND: [f64; 2] = [-11000.0, 12900.0];
pub const ISLAND_R: f64 = 1100.0;
/// The Spine ridge between the hill and the cliff road: (foot west, top west, top east, foot east), and its height.
pub const SPINE: [f64; 4] = [9400.0, 9600.0, 10800.0, 11000.0];
pub const SPINE_H: f64 = 1100.0;

/// The tunnel through the Spine, along First Terrace.
#[derive(Clone, Copy, Debug)]
pub struct Tunnel {
    /// Where the cut starts and ends (x).
    pub x0: f64,
    pub x1: f64,
    /// The portals (x): the roof is between them.
    pub p0: f64,
    pub p1: f64,
    /// The corridor (z).
    pub z0: f64,
    pub z1: f64,
    pub floor: f64,
    pub ceil: f64,
}

pub const TUNNEL: Tunnel = Tunnel { x0: SPINE[0], x1: SPINE[3], p0: SPINE[1], p1: SPINE[2], z0: -5200.0, z1: -4400.0, floor: 600.0, ceil: 1120.0 };

impl Tunnel {
    /// Inside the corridor between the cuts (the tunnel floor is here).
    pub fn contains(&self, x: f64, z: f64) -> bool {
        x > self.x0 && x < self.x1 && z > self.z0 && z < self.z1
    }
    /// Under the roof.
    pub fn roofed(&self, x: f64, z: f64) -> bool {
        x > self.p0 && x < self.p1 && z > self.z0 && z < self.z1
    }
}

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

/// An oriented rectangle: centre, unit axis `u`, half sizes along `u` and along `v` (`u` turned a quarter left).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obb {
    pub c: [f64; 2],
    pub u: [f64; 2],
    pub hu: f64,
    pub hv: f64,
}

impl Obb {
    pub fn v(&self) -> [f64; 2] {
        [-self.u[1], self.u[0]]
    }
    /// Corners in ring order.
    pub fn ring(&self) -> Vec<[f64; 2]> {
        let (u, v) = (self.u, self.v());
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(a, b)| [self.c[0] + u[0] * self.hu * a + v[0] * self.hv * b, self.c[1] + u[1] * self.hu * a + v[1] * self.hv * b]).collect()
    }
    /// Local (along u, along v) coordinates of a point.
    pub fn local(&self, x: f64, z: f64) -> [f64; 2] {
        let (dx, dz) = (x - self.c[0], z - self.c[1]);
        let v = self.v();
        [dx * self.u[0] + dz * self.u[1], dx * v[0] + dz * v[1]]
    }
    pub fn contains(&self, x: f64, z: f64, pad: f64) -> bool {
        let l = self.local(x, z);
        l[0].abs() <= self.hu + pad && l[1].abs() <= self.hv + pad
    }
    /// Separating-axis test, each box grown by `pad`.
    pub fn overlaps(&self, o: &Obb, pad: f64) -> bool {
        let reach = self.hu + self.hv + o.hu + o.hv + pad;
        if (self.c[0] - o.c[0]).abs() > reach || (self.c[1] - o.c[1]).abs() > reach {
            return false;
        }
        let axes = [self.u, self.v(), o.u, o.v()];
        let (a, b) = (self.ring(), o.ring());
        for ax in axes {
            let proj = |r: &[[f64; 2]]| r.iter().map(|p| p[0] * ax[0] + p[1] * ax[1]).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
            let (a0, a1) = proj(&a);
            let (b0, b1) = proj(&b);
            if a1 + pad < b0 || b1 + pad < a0 {
                return false;
            }
        }
        true
    }
    pub fn rect(r: &Rect) -> Obb {
        Obb { c: r.center(), u: [1.0, 0.0], hu: r.w() / 2.0, hv: r.d() / 2.0 }
    }
}

/// The part of town a place is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum District {
    OldTown,
    Downtown,
    Hillside,
    Harbor,
    Beach,
    /// The cliff road east of the Spine.
    Cliffs,
    /// Mountains, the ridge, the sea.
    Wilds,
}

/// How a road is paved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pave {
    Asphalt,
    /// Old Town's cobbles.
    Cobble,
    /// The causeway's stone path.
    Flagstone,
}

#[derive(Clone, Debug)]
pub struct Road {
    pub name: &'static str,
    /// Centre line.
    pub pts: Vec<[f64; 2]>,
    pub width: f64,
    pub pave: Pave,
    /// A boulevard: double yellow centre line.
    pub wide: bool,
    /// Sidewalk depth either side (where buildings stand back from the road).
    pub walk: f64,
    /// Lots are built along it.
    pub lots: bool,
    bbox: [f64; 4],
}

impl Road {
    pub fn new(name: &'static str, pts: Vec<[f64; 2]>, width: f64, pave: Pave) -> Road {
        let mut bbox = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in &pts {
            bbox = [bbox[0].min(p[0]), bbox[1].min(p[1]), bbox[2].max(p[0]), bbox[3].max(p[1])];
        }
        Road { name, pts, width, pave, wide: width >= 1200.0, walk: 220.0, lots: true, bbox }
    }
    /// Distance from `(x, z)` to the centre line (infinite well away from it).
    pub fn dist(&self, x: f64, z: f64) -> f64 {
        let m = self.width / 2.0 + 1200.0;
        if x < self.bbox[0] - m || x > self.bbox[2] + m || z < self.bbox[1] - m || z > self.bbox[3] + m {
            return f64::INFINITY;
        }
        nearest_on(&self.pts, [x, z]).0
    }
    pub fn covers(&self, x: f64, z: f64) -> bool {
        self.dist(x, z) <= self.width / 2.0
    }
    pub fn length(&self) -> f64 {
        self.pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
    }
    /// The point `s` along the centre line and the unit direction there.
    pub fn at(&self, s: f64) -> ([f64; 2], [f64; 2]) {
        along(&self.pts, s)
    }
}

/// A point and the direction `s` along a polyline (clamped to its ends).
pub fn along(pts: &[[f64; 2]], s: f64) -> ([f64; 2], [f64; 2]) {
    let mut s = s.max(0.0);
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        let d = [(b[0] - a[0]) / l.max(1e-9), (b[1] - a[1]) / l.max(1e-9)];
        if s <= l {
            return ([a[0] + d[0] * s, a[1] + d[1] * s], d);
        }
        s -= l;
    }
    let n = pts.len();
    let (a, b) = (pts[n - 2], pts[n - 1]);
    let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
    (b, [(b[0] - a[0]) / l, (b[1] - a[1]) / l])
}

/// The nearest point of a polyline to `p`: (distance, the point, the distance along the line to it).
pub fn nearest_on(pts: &[[f64; 2]], p: [f64; 2]) -> (f64, [f64; 2], f64) {
    let mut best = (f64::INFINITY, pts[0], 0.0);
    let mut s0 = 0.0;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l2 = (dx * dx + dz * dz).max(1e-9);
        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0.0, 1.0);
        let q = [a[0] + dx * t, a[1] + dz * t];
        let d = (p[0] - q[0]).hypot(p[1] - q[1]);
        if d < best.0 {
            best = (d, q, s0 + t * l2.sqrt());
        }
        s0 += l2.sqrt();
    }
    best
}

#[derive(Clone, Copy, Debug)]
pub struct Roundabout {
    pub c: [f64; 2],
    pub r_out: f64,
    pub r_in: f64,
}

/// An area set aside from the lots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneKind {
    /// Grass with paths and trees.
    Park,
    /// Paving round a landmark.
    Plaza,
    /// The windmill's meadow.
    Field,
    /// The harbor's crate yard and the Mole's warehouses.
    Yard,
    /// Kept clear (bridge approaches, the beach).
    Clear,
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Rect(Rect),
    Circle([f64; 2], f64),
}

#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub kind: ZoneKind,
    pub shape: Shape,
}

impl Zone {
    pub fn contains(&self, x: f64, z: f64, pad: f64) -> bool {
        match self.shape {
            Shape::Rect(r) => x >= r.x0 - pad && x <= r.x1 + pad && z >= r.z0 - pad && z <= r.z1 + pad,
            Shape::Circle(c, r) => (x - c[0]).hypot(z - c[1]) <= r + pad,
        }
    }
}

/// A building's walls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facade {
    /// Windowed brick (apartments).
    WinBrick,
    RedBrick,
    WhiteBrick,
    Sandstone,
    /// Old stone.
    StoneBrick,
    /// Painted plaster (villas, Old Town houses).
    Plaster,
    /// Office glass.
    Glass,
    /// Office panels.
    Panel,
    /// Warehouse siding.
    Siding,
    /// Riveted metal (sheds).
    Metal,
    /// Dark planks (boathouses, beach huts).
    Planks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    /// Flat with a parapet.
    Flat,
    /// A pitched roof whose ridge runs along the building's `u` axis (`true`) or across it.
    Gable(bool),
    /// Four slopes to a point (villas).
    Hip,
    /// Flat and drivable, no parapet (the Mole's warehouse row).
    Deck,
}

#[derive(Clone, Debug)]
pub struct Building {
    /// Footprint: the street front is the `+v` side.
    pub obb: Obb,
    /// Bottom (below the lowest ground under it) and the top of the walls.
    pub base: f64,
    pub top: f64,
    pub facade: Facade,
    pub tint: [f32; 3],
    pub roof: Roof,
    pub roof_tint: [f32; 3],
    /// A shop awning over the street front.
    pub awning: Option<[f32; 3]>,
    /// Balconies on the street front.
    pub balconies: bool,
    /// A shop sign board over the front (its colour).
    pub sign: Option<[f32; 3]>,
    pub district: District,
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

/// A wall along a segment (centre line from `a` to `b`).
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub y0: f64,
    pub y1: f64,
}

/// A bridge deck from `a` to `b` (its centre line), level at `y` at the ends and `arch` higher in the middle.
#[derive(Clone, Copy, Debug)]
pub struct Deck {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub width: f64,
    pub y: f64,
    pub arch: f64,
}

impl Deck {
    pub fn obb(&self) -> Obb {
        let (dx, dz) = (self.b[0] - self.a[0], self.b[1] - self.a[1]);
        let l = dx.hypot(dz);
        Obb { c: [(self.a[0] + self.b[0]) / 2.0, (self.a[1] + self.b[1]) / 2.0], u: [dx / l, dz / l], hu: l / 2.0, hv: self.width / 2.0 }
    }
    /// The deck's height a fraction `t` from `a` to `b`.
    pub fn height(&self, t: f64) -> f64 {
        self.y + self.arch * (PI * t.clamp(0.0, 1.0)).sin()
    }
    /// The deck's height over `(x, z)`, if it is over it.
    pub fn top(&self, x: f64, z: f64) -> Option<f64> {
        let o = self.obb();
        if !o.contains(x, z, 0.0) {
            return None;
        }
        Some(self.height((o.local(x, z)[0] + o.hu) / (2.0 * o.hu)))
    }
}

/// An arch over a lane: two pillars and a lintel.
#[derive(Clone, Copy, Debug)]
pub struct Arch {
    pub left: [f64; 2],
    pub right: [f64; 2],
    pub y: f64,
}

/// A harbor crane: its four legs' footprint (straddling `u`), and the way its boom reaches.
#[derive(Clone, Copy, Debug)]
pub struct Crane {
    pub obb: Obb,
    pub y: f64,
    pub reach: [f64; 2],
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

/// A closed loop ambient cars drive (road centre points; each lane keeps `lane` to the right of it). `both`: a lane
/// each way.
#[derive(Clone, Debug)]
pub struct Loop {
    pub pts: Vec<[f64; 2]>,
    pub lane: f64,
    pub both: bool,
    pub cars: usize,
}

pub struct City {
    pub terrain: Terrain,
    pub roads: Vec<Road>,
    pub roundabouts: Vec<Roundabout>,
    pub zones: Vec<Zone>,
    pub buildings: Vec<Building>,
    pub landmarks: Vec<Landmark>,
    pub solids: Vec<Solid>,
    pub trees: Vec<([f64; 3], Tree)>,
    pub lamps: Vec<[f64; 3]>,
    pub ramps: Vec<Ramp>,
    /// Hidden walls at the foot of the mountains and the ridge.
    pub walls: Vec<Wall>,
    /// Low walls you see: parapets, railings (thickness 40).
    pub rails: Vec<Wall>,
    pub decks: Vec<Deck>,
    pub arches: Vec<Arch>,
    pub cranes: Vec<Crane>,
    /// Stacked crates and containers (footprint, height, container colour or `None` for a wooden crate).
    pub crates: Vec<(Obb, f64, f64, Option<[f32; 3]>)>,
    /// Beach umbrellas (base point, colour).
    pub umbrellas: Vec<([f64; 3], [f32; 3])>,
    /// Stepped plaza levels (footprint, top).
    pub terraces: Vec<(Rect, f64)>,
    pub decor: Vec<Decor>,
    /// Pier deck rectangles (at [`PIER_Y`]).
    pub pier: Vec<Rect>,
    /// Market stalls (footprint, top).
    pub stalls: Vec<(Rect, f64)>,
    pub loops: Vec<Loop>,
    /// Closed walks pedestrians stroll (out along a sidewalk and back).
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

/// Knots with decreasing keys (the hill).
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

/// Knots with increasing keys (the coasts).
fn interp(knots: &[(f64, f64)], x: f64) -> f64 {
    if x <= knots[0].0 {
        return knots[0].1;
    }
    for w in knots.windows(2) {
        let ((xa, ya), (xb, yb)) = (w[0], w[1]);
        if x >= xa && x <= xb {
            return ya + (yb - ya) * (x - xa) / (xb - xa);
        }
    }
    knots[knots.len() - 1].1
}

pub fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The hill's height (no ridge, no mounds): the terrace profile.
pub fn hill(z: f64) -> f64 {
    lerp_knots(&HILL, z)
}

/// The south coast's waterline z at `x`.
pub fn coast_z(x: f64) -> f64 {
    interp(&ZS, x)
}

/// The east coast's waterline x at `z`.
pub fn coast_x(z: f64) -> f64 {
    interp(&XE, z)
}

/// The canal's centre x at `z`.
pub fn canal_x(z: f64) -> f64 {
    5000.0 + 400.0 * ((z + 800.0) / 2600.0).sin()
}

/// The town's west edge (where the mountains begin) at `z`.
pub fn edge_w(z: f64) -> f64 {
    -14400.0 + 500.0 * (z / 2100.0).sin()
}

/// The town's north edge at `x`.
pub fn edge_n(x: f64) -> f64 {
    -12900.0 + 350.0 * (x / 1900.0 + 1.0).sin()
}

/// How far beyond the town's edge into the mountains (0 inside).
pub fn beyond(x: f64, z: f64) -> f64 {
    (edge_w(z) - x).max(edge_n(x) - z).max(0.0)
}

/// The mountains north and west: a steep cliff rising from the edge, then rugged peaks.
pub fn mountains(x: f64, z: f64) -> f64 {
    let e = beyond(x, z);
    if e <= 0.0 {
        return 0.0;
    }
    let rough = 1.0 + 0.3 * (x / 1300.0).sin() * (z / 1700.0).sin();
    (e * 1.3).min(3400.0) * rough + 1100.0 * smooth(0.0, 2500.0, e) * (0.5 + 0.5 * (x / 2900.0 + z / 2300.0).sin())
}

/// The Spine ridge's height over the hill.
pub fn spine(x: f64, z: f64) -> f64 {
    let fx = if x <= SPINE[0] || x >= SPINE[3] {
        0.0
    } else if x < SPINE[1] {
        (x - SPINE[0]) / (SPINE[1] - SPINE[0])
    } else if x > SPINE[2] {
        (SPINE[3] - x) / (SPINE[3] - SPINE[2])
    } else {
        1.0
    };
    SPINE_H * fx * smooth(1000.0, 800.0, z) * smooth(-10200.0, -9400.0, z)
}

/// Keep Hill's height.
fn keep_hill(x: f64, z: f64) -> f64 {
    let r = (x - KEEP_HILL[0]).hypot(z - KEEP_HILL[1]);
    400.0 * smooth(2700.0, 1000.0, r)
}

/// What kind of shore is nearest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coast {
    Beach,
    /// Built quays: the canal, the basin, the harbor front.
    Quay,
    Cliff,
}

/// The distance inland from the nearest waterline (negative out on the water), and what kind of shore that is.
pub fn shore(x: f64, z: f64) -> (f64, Coast) {
    let s = coast_z(x) - z;
    let e = coast_x(z) - x;
    let b = (BASIN[0] - x).max(x - BASIN[1]).max(BASIN[2] - z);
    let c = ((x - canal_x(z)).abs() - CANAL_HALF).max(CANAL_N - z);
    let mut best = (s, if x < 4400.0 { Coast::Beach } else { Coast::Quay });
    if e < best.0 {
        best = (e, if z < 1600.0 { Coast::Cliff } else { Coast::Quay });
    }
    if b < best.0 {
        best = (b, Coast::Quay);
    }
    if c < best.0 {
        best = (c, Coast::Quay);
    }
    best
}

/// The switchbacks up the west of the hill: the ground is cut flat across them.
const ZIGZAG: [[f64; 2]; 6] = [[-11600.0, -1600.0], [-8800.0, -3000.0], [-11800.0, -4400.0], [-8800.0, -5800.0], [-11800.0, -7200.0], [-9000.0, -8000.0]];

/// The ground height the terrain grid samples (the surface: over the tunnel it is the ridge on top).
pub fn raw_height(x: f64, z: f64) -> f64 {
    let mtn = mountains(x, z);
    let mut land = hill(z) + keep_hill(x, z) + spine(x, z) + mtn;
    // The switchbacks are benched into the hillside: level across, cut and filled at the sides.
    if x < -8000.0 && x > -12800.0 && z < -1000.0 && z > -8600.0 {
        let (d, q, _) = nearest_on(&ZIGZAG, [x, z]);
        let w = 1.0 - smooth(500.0, 1000.0, d);
        if w > 0.0 {
            land = land * (1.0 - w) + (hill(q[1]) + mtn) * w;
        }
    }
    let (d, coast) = shore(x, z);
    let mut h = match coast {
        Coast::Beach => {
            if d >= 800.0 {
                land
            } else if d >= 0.0 {
                SEA_LEVEL * (1.0 - d / 800.0) + mtn
            } else {
                SEA_LEVEL - 420.0 * smooth(0.0, 1600.0, -d) + mtn
            }
        }
        Coast::Quay => {
            if d >= 0.0 {
                land
            } else {
                SEA_LEVEL - 400.0
            }
        }
        Coast::Cliff => {
            if d >= 0.0 {
                land
            } else {
                SEA_LEVEL - 420.0 * smooth(0.0, 600.0, -d)
            }
        }
    };
    // The causeway out to the lighthouse island, and the island.
    if z > 9400.0 && z < ISLAND[1] {
        let dx = (x - ISLAND[0]).abs();
        let top = -40.0 + 80.0 * smooth(9900.0, 11800.0, z);
        h = h.max(top - 560.0 * smooth(800.0, 1300.0, dx));
    }
    let r = (x - ISLAND[0]).hypot(z - ISLAND[1]);
    h = h.max(60.0 - 560.0 * smooth(ISLAND_R, ISLAND_R + 500.0, r));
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
    /// Lowest and highest ground over a set of points.
    pub fn range_pts(&self, pts: &[[f64; 2]]) -> (f64, f64) {
        pts.iter().map(|p| self.at(p[0], p[1])).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), h| (lo.min(h), hi.max(h)))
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

/// Which district `(x, z)` is in.
pub fn district(x: f64, z: f64) -> District {
    let (d, coast) = shore(x, z);
    if d < 0.0 || beyond(x, z) > 0.0 || spine(x, z) > 1.0 {
        return District::Wilds;
    }
    if coast == Coast::Beach && d < 1300.0 {
        return District::Beach;
    }
    if x > SPINE[3] && z < 1000.0 {
        return District::Cliffs;
    }
    if x > canal_x(z) && z > CANAL_N - 200.0 {
        return District::Harbor;
    }
    if z < -2200.0 {
        return District::Hillside;
    }
    if x < -4300.0 {
        return District::OldTown;
    }
    District::Downtown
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

const TINTS: [[f32; 3]; 9] = [[1.0, 0.86, 0.7], [0.74, 0.88, 1.0], [1.0, 0.74, 0.72], [0.82, 1.0, 0.78], [1.0, 0.95, 0.68], [0.9, 0.8, 1.0], [1.0, 1.0, 1.0], [0.7, 0.95, 0.92], [1.0, 0.82, 0.92]];
const PASTELS: [[f32; 3]; 8] = [[1.0, 0.92, 0.75], [1.0, 0.8, 0.7], [0.95, 0.95, 1.0], [0.85, 1.0, 0.85], [1.0, 0.88, 0.9], [0.8, 0.92, 1.0], [1.0, 1.0, 0.85], [0.98, 0.85, 0.65]];
const AWNINGS: [[f32; 3]; 6] = [[0.9, 0.2, 0.2], [0.2, 0.55, 0.95], [0.15, 0.7, 0.3], [0.95, 0.75, 0.15], [0.85, 0.35, 0.75], [0.95, 0.5, 0.15]];
const ROOFS: [[f32; 3]; 6] = [[1.0, 1.0, 1.0], [0.85, 0.6, 0.5], [0.7, 0.75, 0.95], [0.75, 0.95, 0.8], [1.0, 0.85, 0.6], [0.8, 0.8, 0.8]];
const CONTAINERS: [[f32; 3]; 5] = [[0.85, 0.25, 0.2], [0.2, 0.45, 0.8], [0.2, 0.6, 0.35], [0.95, 0.65, 0.15], [0.55, 0.55, 0.6]];

fn octagon(c: [f64; 2], r: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n).map(|k| {
        let a = (k as f64 + 0.5) * TAU / n as f64;
        [c[0] + r * a.cos(), c[1] + r * a.sin()]
    }).collect()
}

/// How a district builds along its streets.
struct Zoning {
    front: (f64, f64),
    depth: (f64, f64),
    gap: (f64, f64),
    height: (f64, f64),
    facades: &'static [Facade],
    pitched: f64,
    awning: f64,
    balcony: f64,
    sign: f64,
}

fn zoning(d: District) -> Option<Zoning> {
    use Facade::*;
    Some(match d {
        District::Downtown => Zoning { front: (650.0, 1200.0), depth: (600.0, 1100.0), gap: (45.0, 65.0), height: (900.0, 2000.0), facades: &[WinBrick, WinBrick, Glass, Panel, WhiteBrick, Sandstone, RedBrick], pitched: 0.1, awning: 0.55, balcony: 0.2, sign: 0.4 },
        District::OldTown => Zoning { front: (550.0, 950.0), depth: (600.0, 1000.0), gap: (45.0, 65.0), height: (450.0, 1050.0), facades: &[RedBrick, StoneBrick, Plaster, Plaster, Sandstone, WinBrick], pitched: 0.8, awning: 0.3, balcony: 0.35, sign: 0.2 },
        District::Harbor => Zoning { front: (1100.0, 2000.0), depth: (900.0, 1500.0), gap: (350.0, 700.0), height: (450.0, 900.0), facades: &[Siding, Siding, Metal, Planks, RedBrick], pitched: 0.55, awning: 0.1, balcony: 0.0, sign: 0.35 },
        District::Hillside | District::Cliffs => Zoning { front: (750.0, 1100.0), depth: (650.0, 950.0), gap: (350.0, 800.0), height: (420.0, 750.0), facades: &[Plaster, Plaster, WhiteBrick, Sandstone], pitched: 0.9, awning: 0.05, balcony: 0.6, sign: 0.0 },
        District::Beach | District::Wilds => return None,
    })
}

/// The same gates drive paint, the map and the once-per-shift discovery bonus.
pub struct Shortcut {
    pub name: &'static str,
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub half_width: f64,
}
pub const SHORTCUTS: [Shortcut; 6] = [
    Shortcut { name: "Skyline Garage", start: [1200., -1100.], end: [1200., 1350.], half_width: 210. },
    Shortcut { name: "Lantern Alley", start: [-10100., 900.], end: [-7950., 900.], half_width: 185. },
    Shortcut { name: "Orchard Steps", start: [-2400., -4160.], end: [-2400., -2250.], half_width: 180. },
    Shortcut { name: "Sunset Boardwalk", start: [-8000., 10380.], end: [-5400., 10380.], half_width: 230. },
    Shortcut { name: "Freight Flight", start: [12500., 5100.], end: [12500., 8700.], half_width: 310. },
    Shortcut { name: "Cliff Chute", start: [11320., -10300.], end: [11320., -5400.], half_width: 175. },
];

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum StreetEvent { Works, Parade, Express }
pub const SLALOM: [[f64;2];3] = [[-155.,4250.],[155.,5250.],[-155.,6250.]];
pub const LINK:[f64;2]=[2100.,2600.];
pub const LINK_EXIT:[f64;2]=[0.,-10800.];
pub const CROSSINGS: [[f64; 2]; 4] = [[-3600., 3550.], [2800., 500.], [7700., 4300.], [-3600., 7400.]];
pub const GARAGE: Rect = Rect::new(875., -850., 1480., 980.);
pub const CEILING: f64 = 580.;
pub fn pillars() -> impl Iterator<Item = Rect> {
    [935., 1435.].into_iter().flat_map(|x| [-760., 0., 900.].into_iter().map(move |z| Rect::new(x - 38., z - 38., x + 38., z + 38.)))
}

impl City {
    fn add_shortcuts(&mut self) {
        // Retrofit two generated lots after zoning, preserving the RNG stream for every other block.
        for b in &mut self.buildings {
            if b.obb.contains(1200., -360., 0.) || b.obb.contains(1200., 550., 0.) {
                b.base = CEILING + 60.;
                b.awning = None;
                b.sign = None;
                b.balconies = false;
            }
            if b.roof == Roof::Deck && b.obb.contains(12500., 7500., 0.) {
                b.obb.c[1] -= 125.;
                b.obb.hu -= 125.;
            }
        }
        self.solids.push(Solid { ring: GARAGE.ring(), y0: CEILING, y1: CEILING + 60. });
        self.solids.extend(pillars().map(|r| Solid { ring: r.ring(), y0: -10., y1: CEILING }));
        self.ramps.push(Ramp { at: [12500., 7420.], dir: [0., 1.], length: 490., width: 650., height: 135., base: 300. });
        self.ramps.push(Ramp { at: [11320., -7960.], dir: [0., 1.], length: 440., width: 360., height: 125., base: 1200. });
        // Short treads follow the actual fall line. Do not put a vertical wall across either street.
        for i in 0..18 {
            let z = -4100. + 100. * i as f64;
            let top = self.terrain.at(-2400., z) + 10.;
            let r = Rect::new(-2580., z, -2220., z + 100.);
            self.terraces.push((r, top));
            self.solids.push(Solid { ring: r.ring(), y0: top - 90., y1: top });
        }
    }

    pub fn build() -> City {
        let terrain = Terrain::build();
        let mut rng = Rng(0x00b2_ee2e_9012_7777);
        let mut c = City {
            terrain,
            roads: roads(),
            roundabouts: vec![Roundabout { c: STAR_CIRCLE, r_out: 1500.0, r_in: 650.0 }, Roundabout { c: LIGHT_CIRCLE, r_out: 1100.0, r_in: 450.0 }],
            zones: zones(),
            buildings: vec![],
            landmarks: landmarks(),
            solids: vec![],
            trees: vec![],
            lamps: vec![],
            ramps: vec![],
            walls: vec![],
            rails: vec![],
            decks: vec![],
            arches: vec![],
            cranes: vec![],
            crates: vec![],
            umbrellas: vec![],
            terraces: vec![],
            decor: vec![],
            pier: vec![],
            stalls: vec![],
            loops: vec![],
            walks: vec![],
            spawn: [-2800.0, 10.0, 2600.0],
            spawn_yaw: 16384.0,
        };
        c.add_decks();
        c.add_ramps();
        c.add_arches();
        c.add_landmarks();
        c.add_harbor(&mut rng);
        c.add_lots(&mut rng);
        c.add_infill(&mut rng);
        c.add_greenery(&mut rng);
        c.add_lamps();
        c.add_beach(&mut rng);
        c.add_walls();
        c.add_traffic_routes();
        c.add_walks();
        c.add_shortcuts();
        for [x, z] in CROSSINGS {
            c.walks.push(vec![[x - 650., z], [x + 650., z]]);
        }
        for b in &c.buildings {
            c.solids.push(Solid { ring: b.obb.ring(), y0: b.base, y1: b.top });
        }
        c
    }

    /// The road surface under `(x, z)`, if any (a road or a roundabout's ring).
    pub fn road_at(&self, x: f64, z: f64) -> Option<&Road> {
        self.roads.iter().find(|r| r.covers(x, z))
    }

    /// On a road or a roundabout's ring.
    pub fn on_road(&self, x: f64, z: f64) -> bool {
        self.road_at(x, z).is_some() || self.roundabouts.iter().any(|r| {
            let d = (x - r.c[0]).hypot(z - r.c[1]);
            d <= r.r_out && d >= r.r_in
        })
    }

    /// The drivable floors over `(x, z)` (ground or roof, tunnel, bridge decks, pier), highest first.
    pub fn floors(&self, x: f64, z: f64) -> Vec<f64> {
        let mut f = vec![];
        if self.pier.iter().any(|r| r.contains(x, z)) {
            f.push(PIER_Y);
        }
        for d in &self.decks {
            if let Some(y) = d.top(x, z) {
                f.push(y);
            }
        }
        for (r, top) in &self.terraces {
            if r.contains(x, z) {
                f.push(*top);
            }
        }
        f.push(self.terrain.at(x, z));
        if TUNNEL.contains(x, z) {
            f.push(TUNNEL.floor);
        }
        f.sort_by(|a, b| b.total_cmp(a));
        f
    }

    /// The highest drivable floor under `(x, z)` (ignoring buildings).
    pub fn floor(&self, x: f64, z: f64) -> f64 {
        self.floors(x, z)[0]
    }

    /// The floor under `(x, z)` that something at height `y` stands on: the highest at most a little above it.
    pub fn floor_near(&self, x: f64, z: f64, y: f64) -> f64 {
        let f = self.floors(x, z);
        f.iter().copied().find(|h| *h <= y + 120.0).unwrap_or(f[f.len() - 1])
    }

    /// The height a road is laid at: the tunnel floor in the tunnel, a bridge deck over the water, else the ground.
    /// Whether `p` is inside a building (under its roof), where no road goes.
    pub fn shut_in(&self, p: V3) -> bool {
        self.buildings.iter().any(|b| p[1] + KART_ROOM > b.base && p[1] < b.top - 50.0 && b.obb.contains(p[0], p[2], -20.0))
    }

    pub fn road_y(&self, x: f64, z: f64) -> f64 {
        if TUNNEL.contains(x, z) {
            return TUNNEL.floor;
        }
        for d in &self.decks {
            if let Some(y) = d.top(x, z) {
                return y;
            }
        }
        self.terrain.at(x, z)
    }

    fn road(&self, name: &str) -> &Road {
        self.roads.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no road {name}"))
    }

    fn add_decks(&mut self) {
        // Bridges over the canal: Market Row's is arched (a kart takes off over it), the others are level, and an arched
        // footbridge links Mint Street's end to the Stadium.
        let cross = |z: f64, half: f64| ([canal_x(z) - half, z], [canal_x(z) + half, z]);
        let (a, b) = cross(2600.0, 850.0);
        self.decks.push(Deck { a, b, width: 1100.0, y: 2.0, arch: 140.0 });
        let (a, b) = cross(8300.0, 850.0);
        self.decks.push(Deck { a, b, width: 1300.0, y: 2.0, arch: 0.0 });
        // The Diagonal crosses at an angle.
        let d = diag_dir();
        let z = 5470.0;
        let p = [canal_x(z), z];
        self.decks.push(Deck { a: [p[0] - d[0] * 1150.0, p[1] - d[1] * 1150.0], b: [p[0] + d[0] * 1150.0, p[1] + d[1] * 1150.0], width: 1300.0, y: 2.0, arch: 0.0 });
        let (a, b) = cross(1000.0, 800.0);
        self.decks.push(Deck { a, b, width: 600.0, y: 2.0, arch: 200.0 });
        // Parapets along every deck.
        let decks = self.decks.clone();
        for dk in &decks {
            let o = dk.obb();
            let v = o.v();
            for side in [-1.0, 1.0] {
                let n = 8;
                for k in 0..n {
                    let (t0, t1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
                    let p = |t: f64| [dk.a[0] + (dk.b[0] - dk.a[0]) * t + v[0] * side * (o.hv - 20.0), dk.a[1] + (dk.b[1] - dk.a[1]) * t + v[1] * side * (o.hv - 20.0)];
                    let y = dk.height(t0).min(dk.height(t1));
                    self.rails.push(Wall { a: p(t0), b: p(t1), y0: y - 30.0, y1: dk.height(t0).max(dk.height(t1)) + 130.0 });
                }
            }
        }
    }

    fn add_ramps(&mut self) {
        let ramp = |c: &mut City, at: [f64; 2], dir: [f64; 2], width: f64, length: f64, height: f64| {
            let base = c.terrain.at(at[0] - dir[0] * length / 2.0, at[1] - dir[1] * length / 2.0);
            c.ramps.push(Ramp { at, dir, width, length, height, base });
        };
        // Tide Street ends at the canal: jump it.
        let z = 6000.0;
        let edge = canal_x(z) - CANAL_HALF - 220.0;
        ramp(self, [edge - 350.0, z], [1.0, 0.0], 720.0, 700.0, 230.0);
        // Up onto the Mole's warehouse roofs.
        ramp(self, [12500.0, 5650.0], [0.0, 1.0], 720.0, 1100.0, 300.0);
        // Clocktower Plaza: up to its top level.
        ramp(self, [-1900.0, 3750.0], [0.0, 1.0], 1200.0, 1000.0, 300.0);
        // On the beach, along the sand.
        let x = -6200.0;
        ramp(self, [x, coast_z(x) - 900.0], [1.0, 0.0], 600.0, 1000.0, 220.0);
        // On Grand Boulevard, south of the Star Circle.
        ramp(self, [-450.0, 7400.0], [0.0, 1.0], 600.0, 1000.0, 200.0);
        // The crate yard.
        ramp(self, [10200.0, 3700.0], [0.0, 1.0], 600.0, 900.0, 220.0);
    }

    fn add_arches(&mut self) {
        // Arches over Old Town's lanes, at these fractions along them.
        for (name, fracs) in [("High Lane", &[0.18, 0.64][..]), ("Chandler Lane", &[0.3, 0.78][..]), ("Smithy Lane", &[0.52][..])] {
            let r = self.road(name).clone();
            let len = r.length();
            for f in fracs {
                let (p, d) = r.at(len * f);
                let n = [-d[1], d[0]];
                let off = r.width / 2.0 + 90.0;
                let left = [p[0] + n[0] * off, p[1] + n[1] * off];
                let right = [p[0] - n[0] * off, p[1] - n[1] * off];
                let y = self.terrain.at(p[0], p[1]);
                self.arches.push(Arch { left, right, y });
                for q in [left, right] {
                    let g = self.terrain.at(q[0], q[1]);
                    let o = Obb { c: q, u: d, hu: 100.0, hv: 100.0 };
                    self.solids.push(Solid { ring: o.ring(), y0: g - 60.0, y1: y + 900.0 });
                }
                // The lintel, well over a kart.
                let lin = Obb { c: p, u: n, hu: off + 100.0, hv: 100.0 };
                self.solids.push(Solid { ring: lin.ring(), y0: y + 680.0, y1: y + 900.0 });
            }
        }
    }

    /// Building lots along the streets, in each district's style.
    fn add_lots(&mut self, rng: &mut Rng) {
        let roads = self.roads.clone();
        let mut placed: Vec<Obb> = self.buildings.iter().map(|b| b.obb).collect();
        // Landmark structures, ramps, decks and plaza levels keep their room.
        let mut keep: Vec<Obb> = self.solids.iter().map(|s| ring_box(&s.ring)).collect();
        keep.extend(self.ramps.iter().map(|r| Obb { c: r.at, u: r.dir, hu: r.length / 2.0 + 200.0, hv: r.width / 2.0 + 200.0 }));
        keep.extend(self.landmarks.iter().map(|l| Obb { c: l.stop, u: [1.0, 0.0], hu: 450.0, hv: 450.0 }));
        keep.push(Obb { c: [self.spawn[0], self.spawn[2]], u: [1.0, 0.0], hu: 500.0, hv: 500.0 });
        keep.extend(self.decks.iter().map(|d| {
            let mut o = d.obb();
            o.hu += 300.0;
            o
        }));
        for road in &roads {
            if !road.lots {
                continue;
            }
            let len = road.length();
            for side in [-1.0f64, 1.0] {
                let mut s = rng.range(0.0, 300.0);
                while s < len {
                    let (p, _) = road.at(s);
                    let dist = district(p[0], p[1]);
                    let probe_d = {
                        let (_, t) = road.at(s);
                        let n = [-t[1] * side, t[0] * side];
                        district(p[0] + n[0] * (road.width / 2.0 + 900.0), p[1] + n[1] * (road.width / 2.0 + 900.0))
                    };
                    let Some(zo) = zoning(probe_d).or_else(|| zoning(dist)) else {
                        s += 300.0;
                        continue;
                    };
                    let front = rng.range(zo.front.0, zo.front.1);
                    let depth = rng.range(zo.depth.0, zo.depth.1);
                    let (q, t) = road.at(s + front / 2.0);
                    let n = [-t[1] * side, t[0] * side];
                    let u = [-side * t[0], -side * t[1]];
                    let lot = |depth: f64| {
                        let set = road.width / 2.0 + road.walk + depth / 2.0;
                        Obb { c: [q[0] + n[0] * set, q[1] + n[1] * set], u, hu: front / 2.0, hv: depth / 2.0 }
                    };
                    // A shallower lot where the block behind is short.
                    let mut obb = lot(depth);
                    let mut ok = self.lot_ok(&obb, &placed, &keep);
                    for d in [depth * 0.75, 520.0] {
                        if ok == Err("road") && d < depth {
                            obb = lot(d);
                            ok = self.lot_ok(&obb, &placed, &keep);
                        }
                    }
                    if ok.is_ok() {
                        let d = district(obb.c[0], obb.c[1]);
                        let zo = zoning(d).unwrap_or(zo);
                        placed.push(obb);
                        let b = self.make_building(obb, d, &zo, rng);
                        self.buildings.push(b);
                        s += front + rng.range(zo.gap.0, zo.gap.1);
                    } else {
                        s += 200.0;
                    }
                }
            }
        }
    }

    /// Buildings in the blocks' middles, behind the street fronts, facing the nearest street.
    fn add_infill(&mut self, rng: &mut Rng) {
        let mut placed: Vec<Obb> = self.buildings.iter().map(|b| b.obb).collect();
        let mut keep: Vec<Obb> = self.solids.iter().map(|s| ring_box(&s.ring)).collect();
        keep.extend(self.ramps.iter().map(|r| Obb { c: r.at, u: r.dir, hu: r.length / 2.0 + 200.0, hv: r.width / 2.0 + 200.0 }));
        keep.extend(self.landmarks.iter().map(|l| Obb { c: l.stop, u: [1.0, 0.0], hu: 450.0, hv: 450.0 }));
        keep.push(Obb { c: [self.spawn[0], self.spawn[2]], u: [1.0, 0.0], hu: 500.0, hv: 500.0 });
        keep.extend(self.decks.iter().map(|d| {
            let mut o = d.obb();
            o.hu += 300.0;
            o
        }));
        let step = 300.0;
        let mut z = Z0 + step;
        while z < Z1 - step {
            let mut x = X0 + step;
            while x < X1 - step {
                let (cx, cz) = (x + rng.range(-90.0, 90.0), z + rng.range(-90.0, 90.0));
                x += step;
                let d = district(cx, cz);
                let Some(zo) = zoning(d) else { continue };
                if d == District::Hillside || d == District::Cliffs {
                    // The hill keeps its gardens.
                    continue;
                }
                // Face the nearest street.
                let Some((dist, q)) = self.roads.iter().map(|r| {
                    let (dd, q, _) = nearest_on(&r.pts, [cx, cz]);
                    (dd - r.width / 2.0, q)
                }).min_by(|a, b| a.0.total_cmp(&b.0)) else { continue };
                if dist > 2600.0 || dist < 300.0 {
                    continue;
                }
                let l = (q[0] - cx).hypot(q[1] - cz).max(1e-6);
                let w = [(q[0] - cx) / l, (q[1] - cz) / l];
                let u = [w[1], -w[0]];
                let front = rng.range(zo.front.0, zo.front.1);
                let depth = rng.range(zo.depth.0, zo.depth.1);
                for f in [1.0, 0.8, 0.65, 0.5] {
                    let obb = Obb { c: [cx, cz], u, hu: (front * f).max(300.0), hv: (depth * f).max(300.0) / 2.0 };
                    let obb = Obb { hu: obb.hu / 2.0, ..obb };
                    let ok = self.lot_ok(&obb, &placed, &keep);
                    if ok.is_ok() {
                        placed.push(obb);
                        let b = self.make_building(obb, d, &zo, rng);
                        self.buildings.push(b);
                        break;
                    }
                }
            }
            z += step;
        }
    }

    fn lot_ok(&self, o: &Obb, placed: &[Obb], keep: &[Obb]) -> Result<(), &'static str> {
        let ring = o.ring();
        let mut pts = ring.clone();
        for k in 0..4 {
            let (a, b) = (ring[k], ring[(k + 1) % 4]);
            pts.push([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
        }
        pts.push(o.c);
        for p in &pts {
            let (d, _) = shore(p[0], p[1]);
            if d < 350.0 {
                return Err("shore");
            }
            if beyond(p[0], p[1]) > 0.0 || spine(p[0], p[1]) > 0.0 || TUNNEL.contains(p[0], p[1]) {
                return Err("mountain");
            }
            for r in &self.roads {
                if r.dist(p[0], p[1]) < r.width / 2.0 + r.walk.min(260.0) - 20.0 {
                    return Err("road");
                }
            }
            for r in &self.roundabouts {
                if (p[0] - r.c[0]).hypot(p[1] - r.c[1]) < r.r_out + 300.0 {
                    return Err("roundabout");
                }
            }
            if self.zones.iter().any(|z| z.contains(p[0], p[1], 60.0)) {
                return Err("zone");
            }
        }
        if nearest_on(&ZIGZAG, o.c).0 < 400.0 + o.hu.max(o.hv) {
            return Err("zigzag");
        }
        let (lo, hi) = self.terrain.range_pts(&pts);
        if hi - lo > 420.0 {
            return Err("slope");
        }
        if placed.iter().any(|p| p.overlaps(o, 40.0)) {
            return Err("building");
        }
        // Neighbours touch, or leave a gap a kart drives through (never a slot it wedges in).
        if placed.iter().any(|p| p.overlaps(o, 340.0) && !p.overlaps(o, 70.0)) {
            return Err("slot");
        }
        if keep.iter().any(|k| k.overlaps(o, 60.0)) {
            return Err("keep");
        }
        Ok(())
    }

    fn make_building(&self, obb: Obb, d: District, zo: &Zoning, rng: &mut Rng) -> Building {
        let ring = obb.ring();
        let (lo, hi) = self.terrain.range_pts(&ring);
        let mut height = rng.range(zo.height.0, zo.height.1);
        let facade = rng.pick(zo.facades);
        if d == District::Downtown {
            // Towers round the Star Circle and along Grand Boulevard.
            let near = (obb.c[0] - STAR_CIRCLE[0]).hypot(obb.c[1] - STAR_CIRCLE[1]) < 4200.0 || obb.c[0].abs() < 2600.0;
            if near && rng.f() < 0.6 {
                height += rng.range(800.0, 2600.0);
            }
            if matches!(facade, Facade::Glass | Facade::Panel) {
                height += rng.range(400.0, 1200.0);
            }
        }
        let pitched = height < 1200.0 && rng.f() < zo.pitched;
        let roof = if !pitched {
            Roof::Flat
        } else if matches!(d, District::Hillside | District::Cliffs) && obb.hu.max(obb.hv) < 1.35 * obb.hu.min(obb.hv) && rng.f() < 0.55 {
            Roof::Hip
        } else {
            Roof::Gable(if d == District::Harbor { obb.hv > obb.hu } else { obb.hu >= obb.hv })
        };
        let tint = match facade {
            Facade::WinBrick => rng.pick(&TINTS),
            Facade::Plaster => rng.pick(&PASTELS),
            Facade::Glass => [rng.range(0.6, 0.8) as f32, rng.range(0.8, 0.95) as f32, 1.0],
            Facade::Panel => [rng.range(0.75, 0.95) as f32, rng.range(0.8, 0.95) as f32, rng.range(0.85, 1.0) as f32],
            Facade::Siding | Facade::Metal => rng.pick(&[[0.95, 0.95, 0.95], [0.8, 0.9, 1.0], [1.0, 0.85, 0.75], [0.85, 1.0, 0.85], [1.0, 0.95, 0.75]]),
            _ => [rng.range(0.85, 1.0) as f32, rng.range(0.85, 1.0) as f32, rng.range(0.85, 1.0) as f32],
        };
        let roof_tint = match d {
            District::Hillside | District::Cliffs => rng.pick(&[[1.0, 1.0, 1.0], [1.0, 0.8, 0.65], [0.95, 0.65, 0.55], [0.7, 0.85, 0.95]]),
            District::Harbor => rng.pick(&[[0.6, 0.65, 0.75], [0.7, 0.55, 0.45], [0.55, 0.7, 0.6]]),
            _ => rng.pick(&ROOFS),
        };
        let awning = (rng.f() < zo.awning).then(|| rng.pick(&AWNINGS));
        let balconies = height > 500.0 && rng.f() < zo.balcony;
        let sign = (rng.f() < zo.sign).then(|| rng.pick(&AWNINGS));
        Building { obb, base: lo - 60.0, top: hi + height, facade, tint, roof, roof_tint, awning, balconies, sign, district: d }
    }

    fn add_tree(&mut self, x: f64, z: f64, kind: Tree, solid: bool) {
        let y = self.floor(x, z);
        self.trees.push(([x, y, z], kind));
        if solid {
            self.solids.push(Solid { ring: octagon([x, z], 50.0, 8), y0: y - 40.0, y1: y + 500.0 });
        }
    }

    /// A tree may go at `(x, z)`: off the roads and the water, clear of buildings and structures.
    fn tree_room(&self, x: f64, z: f64, pad: f64) -> bool {
        if self.on_road(x, z) || self.roads.iter().any(|r| r.dist(x, z) < r.width / 2.0 + pad) {
            return false;
        }
        if shore(x, z).0 < 250.0 || beyond(x, z) > 0.0 || spine(x, z) > 0.0 {
            return false;
        }
        if self.buildings.iter().any(|b| b.obb.contains(x, z, 150.0)) || self.solids.iter().any(|s| ring_box(&s.ring).contains(x, z, 120.0)) {
            return false;
        }
        if self.ramps.iter().any(|r| Obb { c: r.at, u: r.dir, hu: r.length / 2.0 + 150.0, hv: r.width / 2.0 + 150.0 }.contains(x, z, 0.0)) {
            return false;
        }
        !self.decks.iter().any(|d| d.obb().contains(x, z, 200.0)) && !self.terraces.iter().any(|(r, _)| r.contains(x, z))
    }

    fn add_greenery(&mut self, rng: &mut Rng) {
        let zones = self.zones.clone();
        for zn in &zones {
            let Shape::Rect(r) = zn.shape else { continue };
            match zn.kind {
                ZoneKind::Park => {
                    // Trees in loose rows, with two paths crossing through the middle (the shortcut).
                    let c = r.center();
                    let mut z = r.z0 + 250.0;
                    while z < r.z1 - 200.0 {
                        let mut x = r.x0 + 250.0;
                        while x < r.x1 - 200.0 {
                            let (px, pz) = (x + rng.range(-150.0, 150.0), z + rng.range(-150.0, 150.0));
                            let on_path = (px - c[0]).abs() < 450.0 || (pz - c[1]).abs() < 450.0;
                            if !on_path && self.tree_room(px, pz, 150.0) {
                                self.add_tree(px, pz, Tree::Bubbly, true);
                            }
                            x += 700.0;
                        }
                        z += 700.0;
                    }
                }
                ZoneKind::Field => {
                    let mut x = r.x0 + 200.0;
                    while x < r.x1 {
                        if self.tree_room(x, r.z0 + 150.0, 100.0) {
                            self.add_tree(x, r.z0 + 150.0, Tree::Bubbly, true);
                        }
                        x += 900.0;
                    }
                }
                _ => {}
            }
        }
        // Gardens between the villas, pines up the switchbacks and the hill's edges, palms in the harbor.
        let mut tries = 0;
        let mut planted = 0;
        while tries < 6000 && planted < 260 {
            tries += 1;
            let x = rng.range(-14000.0, 12800.0);
            let z = rng.range(-12600.0, 9000.0);
            let d = district(x, z);
            let (kind, keep) = match d {
                District::Hillside => (if x < -8000.0 || z < -9600.0 { Tree::Pine } else { Tree::Bubbly }, 0.55),
                District::Cliffs => (Tree::Pine, 0.35),
                District::OldTown => (Tree::Bubbly, 0.12),
                District::Downtown => (Tree::Bubbly, 0.06),
                District::Harbor => (Tree::Palm, 0.08),
                _ => continue,
            };
            if rng.f() > keep || !self.tree_room(x, z, 250.0) {
                continue;
            }
            if self.trees.iter().any(|(p, _)| (p[0] - x).hypot(p[2] - z) < 450.0) {
                continue;
            }
            self.add_tree(x, z, kind, true);
            planted += 1;
        }
        // Grand Boulevard is lined with trees.
        let blvd = self.road("Grand Boulevard").clone();
        let len = blvd.length();
        let mut s = 300.0;
        while s < len {
            let (p, d) = blvd.at(s);
            for side in [-1.0, 1.0] {
                let off = blvd.width / 2.0 + 230.0;
                let (x, z) = (p[0] - d[1] * off * side, p[1] + d[0] * off * side);
                if self.tree_room(x, z, 180.0) {
                    self.add_tree(x, z, Tree::Bubbly, true);
                }
            }
            s += 1100.0;
        }
    }

    fn add_lamps(&mut self) {
        let roads = self.roads.clone();
        for r in &roads {
            let len = r.length();
            let mut s = 400.0;
            let mut side = 1.0;
            while s < len {
                let (p, d) = r.at(s);
                let off = r.width / 2.0 + 70.0;
                let (x, z) = (p[0] - d[1] * off * side, p[1] + d[0] * off * side);
                let clear = !self.on_road(x, z) && shore(x, z).0 > 100.0 && !TUNNEL.contains(x, z) && !self.decks.iter().any(|dk| dk.obb().contains(x, z, 60.0)) && !self.buildings.iter().any(|b| b.obb.contains(x, z, 30.0));
                if clear {
                    self.lamps.push([x, self.floor(x, z), z]);
                }
                side = -side;
                s += if r.pave == Pave::Cobble { 900.0 } else { 1200.0 };
            }
        }
    }

    fn add_beach(&mut self, rng: &mut Rng) {
        // Palms and umbrellas along the sand, between Shore Drive and the water.
        let mut x = -13600.0;
        while x < 3800.0 {
            let zc = coast_z(x);
            let palm = [x + rng.range(-200.0, 200.0), zc - 1150.0 + rng.range(-100.0, 100.0)];
            if self.tree_room(palm[0], palm[1], 200.0) && (x - ISLAND[0]).abs() > 1400.0 {
                self.add_tree(palm[0], palm[1], Tree::Palm, true);
            }
            let u = [x + 500.0, zc - 600.0 + rng.range(-120.0, 120.0)];
            if self.tree_room(u[0], u[1], 200.0) && (u[0] - ISLAND[0]).abs() > 1400.0 && rng.f() < 0.7 {
                let y = self.terrain.at(u[0], u[1]);
                self.umbrellas.push(([u[0], y, u[1]], rng.pick(&AWNINGS)));
            }
            x += 1100.0;
        }
        // Beach huts behind the sand.
        let mut x = -9000.0;
        while x < 2600.0 {
            let z = coast_z(x) - 1050.0;
            let o = Obb { c: [x, z], u: [1.0, 0.0], hu: 220.0, hv: 200.0 };
            if self.tree_room(x, z, 300.0) && !self.buildings.iter().any(|b| b.obb.overlaps(&o, 300.0)) && self.ramps.iter().all(|r| (r.at[0] - x).abs() > 1200.0) {
                let (lo, hi) = self.terrain.range_pts(&o.ring());
                let tint = rng.pick(&PASTELS);
                self.buildings.push(Building { obb: o, base: lo - 60.0, top: hi + 320.0, facade: Facade::Planks, tint, roof: Roof::Gable(true), roof_tint: rng.pick(&AWNINGS), awning: None, balconies: false, sign: None, district: District::Beach });
            }
            x += 2300.0;
        }
    }

    fn ground(&self, p: [f64; 2]) -> f64 {
        self.terrain.at(p[0], p[1])
    }

    fn add_landmarks(&mut self) {
        let lms = self.landmarks.clone();
        for l in &lms {
            let g = self.ground(l.at);
            let a = l.at;
            let deco = |model: &'static str, pos: V3, yaw: f64, scale: f64| Decor { model, pos, yaw, scale, billboard: false };
            match l.kind {
                Kind::Lighthouse => {
                    self.solids.push(Solid { ring: octagon(a, 360.0, 12), y0: g - 50.0, y1: g + 3000.0 });
                }
                Kind::Clocktower => {
                    // The stepped plaza: a ramp up to the top level, the tower on it, steps down to Tide Street.
                    let top = 300.0;
                    self.terraces.push((Rect::new(-3050.0, 4250.0, -950.0, 5000.0), top));
                    self.terraces.push((Rect::new(-3050.0, 5000.0, -950.0, 5200.0), 200.0));
                    self.terraces.push((Rect::new(-3050.0, 5200.0, -950.0, 5400.0), 100.0));
                    for (r, y) in self.terraces.clone() {
                        self.solids.push(Solid { ring: r.ring(), y0: -60.0, y1: y });
                    }
                    let s = 350.0;
                    self.solids.push(Solid { ring: Rect::new(a[0] - s, a[1] - s, a[0] + s, a[1] + s).ring(), y0: top - 20.0, y1: top + 3300.0 });
                    self.decor.push(deco("actors/star/star_geo.glb", [a[0], top + 4000.0, a[1]], 0.0, 4.0));
                }
                Kind::Market => {
                    // An arcade to drive through: two long walls, a roof on top, stalls along the west wall.
                    let (x0, x1, z0, z1) = (6050.0, 7150.0, 3300.0, 5300.0);
                    for (wx0, wx1) in [(x0, x0 + 100.0), (x1 - 100.0, x1)] {
                        let r = Rect::new(wx0, z0, wx1, z1);
                        let (lo, hi) = self.terrain.range(&r);
                        self.solids.push(Solid { ring: r.ring(), y0: lo - 60.0, y1: hi + 520.0 });
                    }
                    let roof = Rect::new(x0, z0, x1, z1);
                    let hi = self.terrain.range(&roof).1;
                    self.solids.push(Solid { ring: roof.ring(), y0: hi + 520.0, y1: hi + 600.0 });
                    let mut z = z0 + 250.0;
                    while z < z1 - 300.0 {
                        let r = Rect::new(x0 + 120.0, z, x0 + 330.0, z + 380.0);
                        let (lo, hi) = self.terrain.range(&r);
                        self.stalls.push((r, hi + 260.0));
                        self.solids.push(Solid { ring: r.ring(), y0: lo, y1: hi + 260.0 });
                        z += 500.0;
                    }
                }
                Kind::Observatory => {
                    self.solids.push(Solid { ring: octagon(a, 680.0, 16), y0: g - 60.0, y1: g + 1500.0 });
                }
                Kind::Station => {
                    let hall = station_hall(a);
                    let (lo, hi) = self.terrain.range(&hall);
                    self.solids.push(Solid { ring: hall.ring(), y0: lo - 60.0, y1: hi + 1000.0 });
                    let p = station_pipe(a);
                    let pg = self.ground(p);
                    self.solids.push(Solid { ring: octagon(p, 380.0, 12), y0: pg - 40.0, y1: pg + 490.0 });
                    self.decor.push(deco("actors/warp_pipe/warp_pipe_geo.glb", [p[0], pg, p[1]], 0.0, 2.4));
                }
                Kind::Stadium => {
                    let ring = stadium_ring(a);
                    self.solids.push(Solid { ring, y0: g - 40.0, y1: g + 900.0 });
                }
                Kind::Fountain => {
                    self.solids.push(Solid { ring: octagon(a, 460.0, 16), y0: g - 60.0, y1: g + 130.0 });
                    self.solids.push(Solid { ring: octagon(a, 110.0, 8), y0: g, y1: g + 650.0 });
                    self.decor.push(deco("actors/star/star_geo.glb", [a[0], g + 900.0, a[1]], 0.0, 2.5));
                }
                Kind::Pier => {
                    self.pier = vec![Rect::new(7200.0, 9600.0, 8000.0, 14600.0), Rect::new(6600.0, 14600.0, 8600.0, 15600.0)];
                    let (y0, y1) = (PIER_Y - 10.0, PIER_Y + 160.0);
                    let w = |a: [f64; 2], b: [f64; 2]| Wall { a, b, y0, y1 };
                    self.rails.extend([
                        w([7200.0, 9900.0], [7200.0, 14600.0]),
                        w([8000.0, 9900.0], [8000.0, 14600.0]),
                        w([6600.0, 14600.0], [7200.0, 14600.0]),
                        w([8000.0, 14600.0], [8600.0, 14600.0]),
                        w([6600.0, 14600.0], [6600.0, 15600.0]),
                        w([8600.0, 14600.0], [8600.0, 15600.0]),
                        w([6600.0, 15600.0], [8600.0, 15600.0]),
                    ]);
                    self.decor.push(deco("actors/cannon_base/cannon_base_geo.glb", [a[0], PIER_Y + 100.0, a[1]], 0.0, 1.6));
                    self.decor.push(deco("actors/cannon_barrel/cannon_barrel_geo.glb", [a[0], PIER_Y + 150.0, a[1]], 0.0, 1.6));
                    self.solids.push(Solid { ring: octagon(a, 190.0, 8), y0: PIER_Y - 10.0, y1: PIER_Y + 300.0 });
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
                _ => self.floor(s[0], s[1]),
            };
            self.decor.push(Decor { model: "actors/wooden_signpost/wooden_signpost_geo.glb", pos: [s[0], sy, s[1]], yaw: 0.0, scale: 1.4, billboard: false });
        }
        // The Star Circle's island: a column with a star.
        let c = STAR_CIRCLE;
        let g = self.ground(c);
        self.solids.push(Solid { ring: octagon(c, 420.0, 12), y0: g - 40.0, y1: g + 160.0 });
        self.solids.push(Solid { ring: octagon(c, 130.0, 8), y0: g, y1: g + 1500.0 });
        self.decor.push(Decor { model: "actors/star/star_geo.glb", pos: [c[0], g + 1750.0, c[1]], yaw: 0.0, scale: 2.5, billboard: false });
    }

    /// The harbor: cranes along the quays, the crate yard, containers, the Mole's warehouse row with its drivable roofs.
    fn add_harbor(&mut self, rng: &mut Rng) {
        // Cranes on the west quay, legs either side of the quay edge, booms over the basin.
        for z in [6400.0, 7700.0, 8900.0] {
            let o = Obb { c: [8300.0, z], u: [0.0, 1.0], hu: 260.0, hv: 90.0 };
            self.add_crane(o, [1.0, 0.0]);
        }
        // Cranes straddling Mole Road.
        for z in [6600.0, 8300.0] {
            let o = Obb { c: [11560.0, z], u: [0.0, 1.0], hu: 260.0, hv: 480.0 };
            self.add_crane(o, [-1.0, 0.0]);
        }
        // The crate yard: stacks with gaps to weave through.
        let mut z = 3800.0;
        while z < 5300.0 {
            let mut x = 9700.0;
            while x < 10900.0 {
                let in_run = self.ramps.iter().any(|r| Obb { c: [r.at[0] + r.dir[0] * 450.0, r.at[1] + r.dir[1] * 450.0], u: r.dir, hu: r.length / 2.0 + 700.0, hv: r.width / 2.0 + 150.0 }.contains(x, z, 0.0));
                if rng.f() < 0.55 && !in_run {
                    let o = Obb { c: [x + rng.range(-60.0, 60.0), z + rng.range(-60.0, 60.0)], u: [1.0, 0.0], hu: 110.0, hv: 110.0 };
                    let g = self.terrain.at(o.c[0], o.c[1]);
                    let h = if rng.f() < 0.4 { 440.0 } else { 220.0 };
                    self.crates.push((o, g, g + h, None));
                }
                x += 420.0;
            }
            z += 420.0;
        }
        // Shipping containers on the Mole and by the quay.
        for (c, u) in [([12650.0, 4300.0], [1.0, 0.0]), ([12600.0, 4850.0], [1.0, 0.0]), ([9800.0, 1500.0], [0.0, 1.0]), ([6200.0, 7450.0], [1.0, 0.0])] {
            let o = Obb { c, u, hu: 480.0, hv: 130.0 };
            let g = self.terrain.at(c[0], c[1]);
            let col = rng.pick(&CONTAINERS);
            self.crates.push((o, g, g + 260.0, Some(col)));
            if rng.f() < 0.5 {
                self.crates.push((o, g + 260.0, g + 520.0, Some(rng.pick(&CONTAINERS))));
            }
        }
        let crates = self.crates.clone();
        for (o, y0, y1, _) in &crates {
            self.solids.push(Solid { ring: o.ring(), y0: y0 - 40.0, y1: *y1 });
        }
        // The Mole's warehouse row: one long run of roofs at a ramp's height, split into four sheds.
        let (x0, x1) = (12100.0, 12900.0);
        let mut z = 6200.0;
        for k in 0..3 {
            let o = Obb { c: [(x0 + x1) / 2.0, z + 433.0], u: [0.0, 1.0], hu: 433.0, hv: (x1 - x0) / 2.0 };
            let (lo, _) = self.terrain.range_pts(&o.ring());
            let facade = [Facade::Siding, Facade::Metal, Facade::Siding][k];
            let tint = [[0.95, 0.85, 0.75], [0.8, 0.9, 1.0], [0.85, 1.0, 0.85]][k];
            self.buildings.push(Building { obb: o, base: lo - 60.0, top: 300.0, facade, tint, roof: Roof::Deck, roof_tint: [0.7, 0.7, 0.75], awning: None, balconies: false, sign: Some(AWNINGS[k]), district: District::Harbor });
            z += 866.0;
        }
    }

    fn add_crane(&mut self, o: Obb, reach: [f64; 2]) {
        let y = self.terrain.at(o.c[0], o.c[1]).max(0.0);
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let v = o.v();
            let p = [o.c[0] + o.u[0] * o.hu * a + v[0] * o.hv * b, o.c[1] + o.u[1] * o.hu * a + v[1] * o.hv * b];
            self.solids.push(Solid { ring: octagon(p, 45.0, 6), y0: y - 40.0, y1: y + 1300.0 });
        }
        self.cranes.push(Crane { obb: o, y, reach });
    }

    fn add_walls(&mut self) {
        let t = &self.terrain;
        let seg = |a: [f64; 2], b: [f64; 2], below: f64, above: f64| {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for k in 0..=8 {
                let f = k as f64 / 8.0;
                let h = t.at(a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f);
                lo = lo.min(h);
                hi = hi.max(h);
            }
            Wall { a, b, y0: lo - below, y1: hi + above }
        };
        let mut walls = vec![];
        // Hidden walls just inside the mountains' foot, north and west.
        let mut z = edge_n(-14400.0) + 200.0;
        let mut prev: Option<[f64; 2]> = None;
        while z < 11000.0 {
            let p = [edge_w(z) - 150.0, z];
            if let Some(q) = prev {
                walls.push(seg(q, p, 600.0, 900.0));
            }
            prev = Some(p);
            z += 600.0;
        }
        let mut x = edge_w(edge_n(-14400.0)) - 300.0;
        let mut prev: Option<[f64; 2]> = None;
        while x < 14500.0 {
            let p = [x, edge_n(x) - 150.0];
            if let Some(q) = prev {
                walls.push(seg(q, p, 600.0, 900.0));
            }
            prev = Some(p);
            x += 600.0;
        }
        // The Spine's faces (cut where the tunnel goes through).
        for x in [SPINE[0] + 80.0, SPINE[3] - 80.0] {
            let mut z = 900.0;
            while z > -9600.0 {
                let z2 = z - 500.0;
                let (za, zb) = (z, z2);
                if !(za > TUNNEL.z0 && zb < TUNNEL.z1) {
                    walls.push(seg([x, za], [x, zb], 200.0, SPINE_H + 300.0));
                } else {
                    for (p, q) in [(za, TUNNEL.z1), (TUNNEL.z0, zb)] {
                        if p > q {
                            walls.push(seg([x, p], [x, q], 200.0, SPINE_H + 300.0));
                        }
                    }
                }
                z = z2;
            }
        }
        walls.push(seg([SPINE[0] + 80.0, 900.0], [SPINE[3] - 80.0, 900.0], 200.0, SPINE_H + 300.0));
        self.walls = walls;
        // The tunnel's own walls and its portal faces.
        let tun_wall = |a: [f64; 2], b: [f64; 2]| Wall { a, b, y0: TUNNEL.floor - 60.0, y1: TUNNEL.floor + SPINE_H + 40.0 };
        self.walls.push(tun_wall([TUNNEL.x0, TUNNEL.z0], [TUNNEL.x1, TUNNEL.z0]));
        self.walls.push(tun_wall([TUNNEL.x0, TUNNEL.z1], [TUNNEL.x1, TUNNEL.z1]));
        for x in [TUNNEL.p0, TUNNEL.p1] {
            self.walls.push(Wall { a: [x, TUNNEL.z0], b: [x, TUNNEL.z1], y0: TUNNEL.ceil, y1: TUNNEL.floor + SPINE_H + 20.0 });
        }
        // Low sea walls along the causeway's sides (it is wide and flat between them; the sea is beyond).
        for side in [-1.0, 1.0] {
            let x = ISLAND[0] + side * 840.0;
            let mut z: f64 = 9800.0;
            while z < 12150.0 {
                let z2 = (z + 470.0).min(12150.0);
                let (a, b) = ([x, z], [x, z2]);
                let (ya, yb) = (self.terrain.at(a[0], a[1]), self.terrain.at(b[0], b[1]));
                self.rails.push(Wall { a, b, y0: ya.min(yb) - 40.0, y1: ya.max(yb) + 110.0 });
                z = z2;
            }
        }
        // A parapet along the sea cliffs by Cliff Drive.
        let mut z: f64 = -11400.0;
        while z < 1300.0 {
            let z2 = (z + 700.0).min(1300.0);
            let (a, b) = ([coast_x(z) - 220.0, z], [coast_x(z2) - 220.0, z2]);
            let y = self.terrain.at(a[0], a[1]).min(self.terrain.at(b[0], b[1]));
            self.rails.push(Wall { a, b, y0: y - 30.0, y1: self.terrain.at(a[0], a[1]).max(self.terrain.at(b[0], b[1])) + 150.0 });
            z = z2;
        }
        // Railings along the canal, open at the bridges and where Tide Street jumps it.
        for side in [-1.0, 1.0] {
            let mut z = CANAL_N;
            loop {
                let z2 = z + 400.0;
                let end = coast_z(canal_x(z2)) - 100.0;
                if z2 > end {
                    break;
                }
                let a = [canal_x(z) + side * (CANAL_HALF + 230.0), z];
                let b = [canal_x(z2) + side * (CANAL_HALF + 230.0), z2];
                let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                let open = self.decks.iter().any(|d| d.obb().contains(a[0], a[1], 120.0) || d.obb().contains(b[0], b[1], 120.0) || d.obb().contains(m[0], m[1], 120.0)) || (z2 > 5500.0 && z < 6500.0);
                if !open {
                    let ya = self.terrain.at(a[0], a[1]).max(0.0);
                    let yb = self.terrain.at(b[0], b[1]).max(0.0);
                    self.rails.push(Wall { a, b, y0: ya.min(yb) - 30.0, y1: ya.max(yb) + 150.0 });
                }
                z = z2;
            }
        }
        let n = [canal_x(CANAL_N) - CANAL_HALF - 230.0, CANAL_N - 100.0];
        let m = [canal_x(CANAL_N) + CANAL_HALF + 230.0, CANAL_N - 100.0];
        self.rails.push(Wall { a: n, b: m, y0: -30.0, y1: 150.0 });
    }

    fn add_traffic_routes(&mut self) {
        // Turn around before the two junctions, leaving the through traffic room to clear them.
        let shore: Vec<_> = self.road("Shore Drive").pts.iter().copied().filter(|p| (-8200.0..6500.0).contains(&p[0])).collect();
        let high: Vec<[f64; 2]> = self.road("High Lane").pts.clone();
        let there_and_back = |pts: Vec<[f64; 2]>| {
            let mut v = pts.clone();
            v.extend(pts.iter().rev().skip(1).take(pts.len().saturating_sub(2)));
            v
        };
        let d = diag_dir();
        let c = STAR_CIRCLE;
        let ring: Vec<[f64; 2]> = (0..24).map(|k| {
            let a = -(k as f64) * TAU / 24.0;
            [c[0] + 1080.0 * a.cos(), c[1] + 1080.0 * a.sin()]
        }).collect();
        self.loops = vec![
            Loop { pts: vec![[-3600.0, FOOTHILL_Z], [2800.0, FOOTHILL_Z], [2800.0, 6000.0], [-3600.0, 6000.0]], lane: 280.0, both: true, cars: 2 },
            Loop { pts: there_and_back(shore), lane: 320.0, both: false, cars: 3 },
            Loop { pts: vec![[0.0, FOOTHILL_Z], [0.0, TERRACE_Z[1]], [5000.0, TERRACE_Z[1]], [5000.0, FOOTHILL_Z]], lane: 360.0, both: true, cars: 2 },
            Loop { pts: there_and_back(vec![[7700.0, 9000.0], [7700.0, 3000.0], [7900.0, 2600.0], [11900.0, 2600.0], [11900.0, TERRACE_Z[0]]]), lane: 300.0, both: false, cars: 3 },
            Loop { pts: there_and_back(high), lane: 210.0, both: false, cars: 2 },
            Loop { pts: there_and_back(vec![[-4100.0, TERRACE_Z[0]], [11200.0, TERRACE_Z[0]]]), lane: 220.0, both: false, cars: 2 },
            Loop { pts: ring, lane: 0.0, both: false, cars: 2 },
            Loop { pts: there_and_back(vec![[-7300.0, -1600.0 + 400.0 * d[1] / d[0]], [c[0] - d[0] * 1600.0, c[1] - d[1] * 1600.0]]), lane: 330.0, both: false, cars: 1 },
            Loop { pts: there_and_back(vec![[c[0] + d[0] * 1600.0, c[1] + d[1] * 1600.0], [7100.0, c[1] + 7100.0 * d[1] / d[0]]]), lane: 330.0, both: false, cars: 1 },
            Loop { pts: there_and_back(vec![[-3600.0, 6000.0], [-3600.0, 8470.0]]), lane: 260.0, both: false, cars: 1 },
        ];
    }

    fn add_walks(&mut self) {
        // Pedestrians walk a stretch of sidewalk and back, on these streets.
        let picks: [(&str, f64, f64); 16] = [
            ("Lantern Street", 0.1, 0.6),
            ("Grand Boulevard", 0.05, 0.3),
            ("Mint Street", 0.2, 0.8),
            ("Market Row", 0.0, 0.3),
            ("Market Row", 0.4, 0.7),
            ("Tide Street", 0.0, 0.8),
            ("Chandler Lane", 0.1, 0.5),
            ("Chandler Lane", 0.5, 0.95),
            ("High Lane", 0.3, 0.8),
            ("Quay Street", 0.1, 0.5),
            ("First Terrace", 0.2, 0.5),
            ("High Terrace", 0.3, 0.7),
            ("Shore Drive", 0.2, 0.45),
            ("Shore Drive", 0.5, 0.75),
            ("Foothill Road", 0.4, 0.7),
            ("Smithy Lane", 0.3, 0.9),
        ];
        for (k, (name, f0, f1)) in picks.iter().enumerate() {
            let r = self.road(name).clone();
            let len = r.length();
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let off = r.width / 2.0 + if r.pave == Pave::Cobble { 120.0 } else { 170.0 };
            let mut line = vec![];
            let mut s = len * f0;
            while s <= len * f1 {
                let (p, d) = r.at(s);
                let q = [p[0] - d[1] * off * side, p[1] + d[0] * off * side];
                if !self.buildings.iter().any(|b| b.obb.contains(q[0], q[1], 20.0)) && shore(q[0], q[1]).0 > 150.0 && !TUNNEL.contains(q[0], q[1]) {
                    line.push(q);
                } else if line.len() >= 2 {
                    break;
                }
                s += 200.0;
            }
            if line.len() >= 3 {
                let mut v = line.clone();
                v.extend(line.iter().rev().skip(1).take(line.len() - 2));
                self.walks.push(v);
            }
        }
        // Strollers on the beach.
        let mut line = vec![];
        let mut x = -9600.0;
        while x < 1600.0 {
            line.push([x, coast_z(x) - 450.0]);
            x += 400.0;
        }
        let mut v = line.clone();
        v.extend(line.iter().rev().skip(1).take(line.len() - 2));
        self.walks.push(v);
    }
}

/// The smallest axis box round a ring (for clearance checks).
fn ring_box(ring: &[[f64; 2]]) -> Obb {
    let (mut x0, mut z0, mut x1, mut z1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in ring {
        x0 = x0.min(p[0]);
        z0 = z0.min(p[1]);
        x1 = x1.max(p[0]);
        z1 = z1.max(p[1]);
    }
    Obb::rect(&Rect::new(x0, z0, x1, z1))
}

/// The Star Circle roundabout (Grand Boulevard x Market Row x the Diagonal) and the Lighthouse roundabout.
pub const STAR_CIRCLE: [f64; 2] = [0.0, 2600.0];
pub const LIGHT_CIRCLE: [f64; 2] = [-11000.0, 8200.0];

/// The Breeze Diagonal's direction (north-west to south-east).
pub fn diag_dir() -> [f64; 2] {
    let (dx, dz) = (11000.0f64, 6000.0f64);
    let l = dx.hypot(dz);
    [dx / l, dz / l]
}

/// The station hall in front of which the pipe stands.
pub fn station_hall(a: [f64; 2]) -> Rect {
    Rect::new(a[0] - 1200.0, a[1] - 400.0, a[0] + 1200.0, a[1] + 400.0)
}
pub fn station_pipe(a: [f64; 2]) -> [f64; 2] {
    [a[0], a[1] + 700.0]
}

/// The Stadium's oval wall.
pub fn stadium_ring(c: [f64; 2]) -> Vec<[f64; 2]> {
    (0..24).map(|k| {
        let t = (k as f64 + 0.5) * TAU / 24.0;
        [c[0] + 1000.0 * t.cos(), c[1] + 850.0 * t.sin()]
    }).collect()
}

/// A wavy lane through `pts`, sampled finely so it reads as a curve.
fn wavy(pts: &[[f64; 2]], step: f64) -> Vec<[f64; 2]> {
    // Catmull-Rom through the points.
    let n = pts.len();
    let mut out = vec![];
    for k in 0..n - 1 {
        let p0 = pts[k.saturating_sub(1)];
        let (p1, p2) = (pts[k], pts[k + 1]);
        let p3 = pts[(k + 2).min(n - 1)];
        let l = (p2[0] - p1[0]).hypot(p2[1] - p1[1]);
        let m = (l / step).ceil().max(1.0) as usize;
        for i in 0..m {
            let t = i as f64 / m as f64;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f64, b: f64, c: f64, d: f64| 0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3);
            out.push([f(p0[0], p1[0], p2[0], p3[0]), f(p0[1], p1[1], p2[1], p3[1])]);
        }
    }
    out.push(pts[n - 1]);
    out
}

/// Every street in town.
pub fn roads() -> Vec<Road> {
    let d = diag_dir();
    let c = STAR_CIRCLE;
    let into = 750.0;
    let mut v = vec![];
    // Downtown.
    v.push(Road::new("Grand Boulevard", vec![[0.0, coast_z(0.0) - 2000.0], [0.0, c[1] + into]], 1400.0, Pave::Asphalt));
    v.push(Road::new("Grand Boulevard North", vec![[0.0, c[1] - into], [0.0, -11500.0]], 1300.0, Pave::Asphalt));
    v.push(Road::new("Breeze Diagonal", vec![[-7700.0, FOOTHILL_Z], [c[0] - d[0] * into, c[1] - d[1] * into]], 1200.0, Pave::Asphalt));
    v.push(Road::new("Breeze Diagonal East", vec![[c[0] + d[0] * into, c[1] + d[1] * into], [7300.0, c[1] + 7300.0 * d[1] / d[0]]], 1200.0, Pave::Asphalt));
    v.push(Road::new("Market Row", vec![[-4100.0, c[1]], [c[0] - into, c[1]]], 1000.0, Pave::Asphalt));
    v.push(Road::new("Market Row East", vec![[c[0] + into, c[1]], [11900.0, c[1]]], 1000.0, Pave::Asphalt));
    v.push(Road::new("Foothill Road", vec![[-12600.0, FOOTHILL_Z], [8700.0, FOOTHILL_Z]], 1000.0, Pave::Asphalt));
    v.push(Road::new("Lantern Street", vec![[-3600.0, FOOTHILL_Z], [-3600.0, coast_z(-3600.0) - 2000.0]], 900.0, Pave::Asphalt));
    v.push(Road::new("Mint Street", vec![[2800.0, FOOTHILL_Z], [2800.0, 6000.0]], 900.0, Pave::Asphalt));
    // Tide Street ends at the canal (a ramp to jump it) and carries on beyond.
    let tz = 6000.0;
    v.push(Road::new("Tide Street", vec![[-3600.0, tz], [canal_x(tz) - CANAL_HALF - 220.0, tz]], 900.0, Pave::Asphalt));
    v.push(Road::new("Tide Street East", vec![[canal_x(tz) + CANAL_HALF + 230.0, tz], [6500.0, tz]], 1000.0, Pave::Asphalt));
    // The coast road: along the beach, over the canal's mouth to the harbor.
    let mut shore = vec![];
    let mut x = -14000.0;
    while x <= 2400.0 {
        shore.push([x, coast_z(x) - 2000.0]);
        x += 800.0;
    }
    shore.extend([[3200.0, 8600.0], [3900.0, 8300.0], [5800.0, 8300.0], [7700.0, 8300.0]]);
    let mut sd = Road::new("Shore Drive", wavy(&shore, 300.0), 1200.0, Pave::Asphalt);
    sd.walk = 300.0;
    v.push(sd);
    // The causeway to the lighthouse.
    let mut cw = Road::new("Causeway", vec![[LIGHT_CIRCLE[0], LIGHT_CIRCLE[1] + 800.0], [ISLAND[0], ISLAND[1] - ISLAND_R + 300.0]], 1000.0, Pave::Flagstone);
    cw.lots = false;
    v.push(cw);
    // Harbor.
    v.push(Road::new("Quay Street", wavy(&[[7700.0, 9300.0], [7700.0, 3000.0], [8500.0, 1800.0], [8700.0, 800.0], [8700.0, FOOTHILL_Z]], 300.0), 1000.0, Pave::Asphalt));
    let mut mole = Road::new("Mole Road", wavy(&[[11900.0, c[1]], [11600.0, 4000.0], [11500.0, 5200.0], [11500.0, 10000.0]], 300.0), 800.0, Pave::Asphalt);
    mole.lots = false;
    v.push(mole);
    let mut cliff = Road::new("Cliff Drive", vec![[11900.0, TERRACE_Z[2]], [11900.0, c[1]]], 1000.0, Pave::Asphalt);
    cliff.lots = false;
    v.push(cliff);
    // Hillside.
    v.push(Road::new("First Terrace", vec![[-11000.0, TERRACE_Z[0]], [11900.0, TERRACE_Z[0]]], 1000.0, Pave::Asphalt));
    v.push(Road::new("High Terrace", vec![[-9000.0, TERRACE_Z[1]], [9200.0, TERRACE_Z[1]]], 1000.0, Pave::Asphalt));
    v.push(Road::new("Summit Road", vec![[-7000.0, TERRACE_Z[2]], [11900.0, TERRACE_Z[2]]], 1000.0, Pave::Asphalt));
    v.push(Road::new("Vine Street", vec![[-5000.0, FOOTHILL_Z], [-5000.0, TERRACE_Z[2]]], 1000.0, Pave::Asphalt));
    v.push(Road::new("Orchard Street", vec![[5000.0, FOOTHILL_Z], [5000.0, TERRACE_Z[2]]], 1000.0, Pave::Asphalt));
    let mut zz = Road::new("Zigzag Road", ZIGZAG.to_vec(), 800.0, Pave::Asphalt);
    zz.lots = false;
    v.push(zz);
    // Old Town's lanes.
    let lane = |name, pts: &[[f64; 2]]| {
        let mut r = Road::new(name, wavy(pts, 250.0), 800.0, Pave::Cobble);
        r.walk = 220.0;
        r
    };
    v.push(lane("High Lane", &[[-10200.0, FOOTHILL_Z], [-9900.0, -400.0], [-8500.0, 700.0], [-8150.0, 2000.0], [-8500.0, 3300.0], [-9600.0, 4500.0], [-10200.0, 6000.0], [-9700.0, 7500.0], [-9400.0, coast_z(-9400.0) - 2000.0]]));
    v.push(lane("Chandler Lane", &[[-13600.0, 3700.0], [-12600.0, 4000.0], [-11000.0, 3500.0], [-9600.0, 3900.0], [-8400.0, 4300.0], [-7200.0, 4300.0], [-5800.0, 3900.0], [-4700.0, 3000.0], [-4100.0, c[1]]]));
    v.push(lane("Smithy Lane", &[[-12600.0, FOOTHILL_Z], [-12300.0, 500.0], [-12900.0, 2300.0], [-12400.0, 4200.0], [-12900.0, 6200.0], [-12400.0, coast_z(-12400.0) - 2000.0]]));
    v.push(lane("Guild Lane", &[[-11000.0, 2100.0], [-11300.0, 1500.0], [-12350.0, 1300.0]]));
    v.push(lane("Keep Steps Lane", &[[-9600.0, 1000.0], [-9300.0, -300.0], [-8700.0, -1000.0], [-7900.0, FOOTHILL_Z]]));
    v
}

/// Areas kept from the lots.
fn zones() -> Vec<Zone> {
    let r = |kind, x0, z0, x1, z1| Zone { kind, shape: Shape::Rect(Rect::new(x0, z0, x1, z1)) };
    let o = |kind, c: [f64; 2], rad| Zone { kind, shape: Shape::Circle(c, rad) };
    vec![
        r(ZoneKind::Park, -7600.0, 4700.0, -4800.0, 6600.0),
        r(ZoneKind::Park, 1000.0, -7300.0, 4200.0, -5500.0),
        r(ZoneKind::Park, -3000.0, -1000.0, -800.0, 1300.0),
        r(ZoneKind::Plaza, -3050.0, 3250.0, -950.0, 5450.0),
        r(ZoneKind::Plaza, 5900.0, -700.0, 8150.0, 1950.0),
        r(ZoneKind::Plaza, 5950.0, 3200.0, 7250.0, 5400.0),
        r(ZoneKind::Plaza, -8100.0, -7100.0, -5500.0, -5450.0),
        r(ZoneKind::Field, 10200.0, -12700.0, 12500.0, -11400.0),
        r(ZoneKind::Yard, 9400.0, 3300.0, 11100.0, 5500.0),
        r(ZoneKind::Yard, 11950.0, 4000.0, 13400.0, 10300.0),
        r(ZoneKind::Clear, 3300.0, 600.0, 4600.0, 1400.0),
        o(ZoneKind::Plaza, KEEP_HILL, 1150.0),
        o(ZoneKind::Plaza, [-11500.0, 6100.0], 850.0),
        o(ZoneKind::Plaza, [0.0, -12000.0], 1100.0),
    ]
}

/// The eleven destinations.
pub fn landmarks() -> Vec<Landmark> {
    let l = |name, the, kind, at: [f64; 2], stop: [f64; 2], color| Landmark { name, the, kind, at, stop, color };
    vec![
        l("Lighthouse", true, Kind::Lighthouse, [ISLAND[0], ISLAND[1] + 50.0], [ISLAND[0], ISLAND[1] - ISLAND_R + 200.0], [1.0, 0.45, 0.4]),
        l("Clocktower Plaza", false, Kind::Clocktower, [-2650.0, 4625.0], [-1900.0, 3000.0], [1.0, 0.85, 0.4]),
        l("Harbor Market", false, Kind::Market, [6600.0, 4300.0], [6600.0, 2950.0], [1.0, 0.6, 0.3]),
        l("Observatory", true, Kind::Observatory, [0.0, -12000.0], [600.0, -10900.0], [0.75, 0.8, 1.0]),
        l("Pipe Station", false, Kind::Station, [-6800.0, -6500.0], [-6800.0, -4800.0], [0.4, 0.95, 0.45]),
        l("Stadium", true, Kind::Stadium, [7000.0, 400.0], [7000.0, 1700.0], [0.95, 0.4, 0.95]),
        l("Fountain Park", false, Kind::Fountain, [-6300.0, 5500.0], [-6300.0, 4250.0], [0.45, 0.85, 1.0]),
        l("Pier", true, Kind::Pier, [7600.0, 15100.0], [7600.0, 14300.0], [0.8, 0.6, 0.35]),
        l("Windmill", true, Kind::Windmill, [11200.0, -12000.0], [11200.0, -10900.0], [0.95, 0.95, 0.6]),
        l("Chomp Square", false, Kind::Chomp, [-11500.0, 6100.0], [-11500.0, 5150.0], [0.75, 0.75, 0.8]),
        l("Old Keep", true, Kind::Keep, [KEEP_HILL[0], KEEP_HILL[1]], [KEEP_HILL[0], KEEP_HILL[1] + 1150.0], [0.85, 0.7, 0.55]),
    ]
}

// ---------------------------------------------------------------------------------------------
// Collision
// ---------------------------------------------------------------------------------------------

/// Add a floor quad over grid square `(i, j)` at the given corner heights, wound to face up.
fn floor_quad(world: &mut CollisionWorld, a: V3, b: V3, c: V3, d: V3, o: &SurfaceOptions) {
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
pub fn wall_solid(w: &Wall, t: f64) -> Solid {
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

/// Whether the ground square with low corner `(x, z)` gets the surface floor: not deep in the mountains, not the
/// ridge's face where the tunnel goes in.
pub fn surface_square(x: f64, z: f64) -> bool {
    let (cx, cz) = (x + G / 2.0, z + G / 2.0);
    if beyond(cx, cz) > 900.0 {
        return false;
    }
    !(TUNNEL.contains(cx, cz) && !TUNNEL.roofed(cx, cz))
}

pub fn collision(city: &City) -> CollisionWorld {
    use crate::experiments::geometry::add_face;
    let mut world = CollisionWorld::new(jumpman_sim::collision::CELL_SIZE, BOUNDARY);
    // One sea everywhere: the land stands above it, the canal and the basin are cut down into it.
    // The sea runs out to the horizon (the far seabed is drawn by the view).
    world.water_boxes = vec![WaterBox(1.0, -80000.0, -80000.0, 80000.0, 80000.0, SEA_LEVEL)];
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
    // Bridge decks, in slices along their arch.
    for d in &city.decks {
        let ob = d.obb();
        let v = ob.v();
        let n = if d.arch > 0.0 { 12 } else { 1 };
        for k in 0..n {
            let (t0, t1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
            let p = |t: f64, s: f64| [d.a[0] + (d.b[0] - d.a[0]) * t + v[0] * s * ob.hv, d.height(t), d.a[1] + (d.b[1] - d.a[1]) * t + v[1] * s * ob.hv];
            add_face(&mut world, &[p(t0, -1.0), p(t1, -1.0), p(t1, 1.0), p(t0, 1.0)], [0.0, 1.0, 0.0], &mut into, &o);
        }
    }
    let t = &city.terrain;
    for j in 0..t.nz - 1 {
        for i in 0..t.nx - 1 {
            let (x, z) = (X0 + i as f64 * G, Z0 + j as f64 * G);
            let p = |i: usize, j: usize, y: Option<f64>| [X0 + i as f64 * G, y.unwrap_or_else(|| t.grid(i, j)), Z0 + j as f64 * G];
            if surface_square(x, z) {
                floor_quad(&mut world, p(i, j, None), p(i + 1, j, None), p(i + 1, j + 1, None), p(i, j + 1, None), &o);
            }
            if TUNNEL.contains(x + G / 2.0, z + G / 2.0) {
                let f = Some(TUNNEL.floor);
                floor_quad(&mut world, p(i, j, f), p(i + 1, j, f), p(i + 1, j + 1, f), p(i, j + 1, f), &o);
            }
        }
    }
    let ceiling: Vec<_> = GARAGE.ring().into_iter().map(|[x, z]| [x, CEILING, z]).collect();
    add_face(&mut world, &ceiling, [0., -1., 0.], &mut into, &o);
    // The tunnel's ceiling (keeps the camera inside).
    let (tx0, tx1, tz0, tz1, cy) = (TUNNEL.p0, TUNNEL.p1, TUNNEL.z0, TUNNEL.z1, TUNNEL.ceil);
    add_face(&mut world, &[[tx0, cy, tz0], [tx1, cy, tz0], [tx1, cy, tz1], [tx0, cy, tz1]], [0.0, -1.0, 0.0], &mut into, &o);
    for s in &city.solids {
        add_solid(&mut world, s, &o);
    }
    for w in city.walls.iter() {
        add_solid(&mut world, &wall_solid(w, 160.0), &o);
    }
    for w in city.rails.iter() {
        add_solid(&mut world, &wall_solid(w, 40.0), &o);
    }
    world
}

/// The course the shell loads: the town's collision, its spawn on Market Row, the sea, and the decorations from the
/// player's own import (trees, signposts, the station's pipe...), skipped where the import lacks them.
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
    /// The lane of a closed loop of road centres driven in order (or reversed), `offset` to the right.
    pub fn new(center: &[[f64; 2]], reverse: bool, offset: f64) -> Lane {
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
            // The mitre: as far out as both lanes meet (straight on, just the offset).
            let k = 1.0 + r1[0] * r2[0] + r1[1] * r2[1];
            let m = offset / k.max(0.6);
            pts.push([a[0] + (r1[0] + r2[0]) * m, a[1] + (r1[1] + r2[1]) * m]);
        }
        Self::from_points(pts)
    }

    fn from_points(pts: Vec<[f64; 2]>) -> Self {
        let n = pts.len();
        let len = (0..n).map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % n]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        }).sum();
        Lane { pts, len }
    }

    /// Round the driving line itself so rendering and collisions follow the same path.
    /// At a dead end the two offset lanes meet through a half circle, even on two-point roads.
    fn for_cars(route: &Loop, reverse: bool) -> Self {
        let mut center = route.pts.clone();
        if reverse {
            center.reverse();
        }
        let offset = Self::new(&center, false, route.lane);
        let n = center.len();
        let mut pts = Vec::new();
        let unit = |a: [f64; 2], b: [f64; 2]| {
            let (x, z) = (b[0] - a[0], b[1] - a[1]);
            let len = x.hypot(z).max(1e-6);
            ([x / len, z / len], len)
        };
        for i in 0..n {
            let (prev, next) = ((i + n - 1) % n, (i + 1) % n);
            let p = offset.pts[i];
            if center[prev] == center[next] {
                let ([dx, dz], len) = unit(center[prev], center[i]);
                let r = route.lane;
                for k in 0..=16 {
                    let a = PI * k as f64 / 16.0;
                    let forward = r * a.sin() - r.min(0.4 * len);
                    let side = r * a.cos();
                    pts.push([p[0] + dx * forward - dz * side, p[1] + dz * forward + dx * side]);
                }
            } else {
                let (incoming, l1) = unit(offset.pts[prev], p);
                let (outgoing, l2) = unit(p, offset.pts[next]);
                let r = (0.4 * l1.min(l2)).min(420.0);
                // Quadratic Bezier tangent to both straights.
                for k in 0..=6 {
                    let t = k as f64 / 6.0;
                    pts.push(std::array::from_fn(|axis| p[axis] + r * (outgoing[axis] * t * t - incoming[axis] * (1.0 - t).powi(2))));
                }
            }
        }
        Self::from_points(pts)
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

/// Distance from the vehicle's center to either axle, in world units.
pub const HALF_WHEELBASE: f64 = 135.0;

#[derive(Clone, Copy, Debug)]
pub struct CarPose {
    pub pos: V3,
    pub yaw: f64,
    pub pitch: f64,
    pub steer: f64,
    /// Unwrapped distance so interpolation across a lap never spins wheels backwards.
    pub travel: f64,
}

fn angle_delta(from: f64, to: f64) -> f64 {
    (to - from + PI).rem_euclid(TAU) - PI
}

impl CarPose {
    fn on_lane(city: &City, lane: &Lane, s: f64) -> Self {
        let [x, z] = lane.at(s);
        let a = lane.at(s - HALF_WHEELBASE);
        let b = lane.at(s + HALF_WHEELBASE);
        let yaw = (b[0] - a[0]).atan2(b[1] - a[1]);
        let incoming = (x - a[0]).atan2(z - a[1]);
        let outgoing = (b[0] - x).atan2(b[1] - z);
        let steer = (2.0 * angle_delta(incoming, outgoing)).atan().clamp(-0.60, 0.60);
        let y = city.road_y(x, z);
        let h = |p: [f64; 2]| city.road_y(p[0], p[1]).clamp(y - 80.0, y + 80.0);
        let pitch = (h(b) - h(a)).atan2(2.0 * HALF_WHEELBASE);
        Self { pos: [x, y, z], yaw, pitch, steer, travel: s }
    }

    fn interpolate(self, next: Self, alpha: f64) -> Self {
        let mix = |a: f64, b: f64| a + alpha * (b - a);
        Self {
            pos: std::array::from_fn(|i| mix(self.pos[i], next.pos[i])),
            yaw: self.yaw + alpha * angle_delta(self.yaw, next.yaw),
            pitch: mix(self.pitch, next.pitch),
            steer: mix(self.steer, next.steer),
            travel: mix(self.travel, next.travel),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Car {
    pub lane: usize,
    pub s: f64,
    pub speed: f64,
    prev: CarPose,
    pub pose: CarPose,
    pub braking: bool,
    pub color: usize,
    /// Distance along the unwrapped lane to the next scheduled stop, buses only.
    pub stop: Option<f64>,
    offset: f64,
    near: bool,
    missed: bool,
    /// Seconds stopped after a bump.
    pub pause: f64,
    /// Seconds before this car can bump the kart again.
    pub cool: f64,
}

impl Car {
    pub fn bus(&self) -> bool {
        self.stop.is_some()
    }

    fn clearance(&self, kart: V3) -> f64 {
        let (dx, dz) = (kart[0] - self.pose.pos[0], kart[2] - self.pose.pos[2]);
        if !self.bus() {
            return dx.hypot(dz);
        }
        let (fx, fz) = self.pose.yaw.sin_cos();
        let along = dx * fx + dz * fz;
        (dx * fz - dz * fx).hypot((along.abs() - 110.).max(0.))
    }

    pub fn render_pose(&self, alpha: f64) -> CarPose {
        self.prev.interpolate(self.pose, alpha)
    }
}

#[derive(Clone, Debug)]
pub struct Traffic {
    pub lanes: Vec<Lane>,
    pub cars: Vec<Car>,
    horn_delay: f64,
}

#[derive(Default)]
pub struct TrafficEvents {
    pub honk: bool,
    pub close_pass: bool,
}

impl Traffic {
    pub fn new(city: &City) -> Traffic {
        let mut lanes = vec![];
        let mut per = vec![];
        for l in &city.loops {
            lanes.push(Lane::for_cars(l, false));
            per.push(l.cars);
            if l.both {
                lanes.push(Lane::for_cars(l, true));
                per.push(l.cars);
            }
        }
        // Cars per lane, spread out along it.
        let mut cars = vec![];
        for (li, lane) in lanes.iter().enumerate() {
            let n = per[li];
            for k in 0..n {
                let s = lane.len * (k as f64 + 0.3 * li as f64) / n as f64;
                let pose = CarPose::on_lane(city, lane, s);
                let stop = match cars.len() {
                    0 => Some(s + 2100.),
                    4 => Some(s + 2300.),
                    7 => Some(s + 2700.),
                    _ => None,
                };
                cars.push(Car {
                    stop,
                    offset: 0.,
                    near: false,
                    missed: false,
                    lane: li,
                    s,
                    speed: CAR_SPEED,
                    prev: pose,
                    pose,
                    braking: false,
                    color: cars.len(),
                    pause: 0.0,
                    cool: 0.0,
                });
            }
        }
        Traffic { lanes, cars, horn_delay: 0. }
    }

    #[cfg(test)]
    pub fn step(&mut self, city: &City, kart: V3, dt: f64) {
        self.drive(city, kart, 0., &[], dt);
    }

    pub fn drive(&mut self, city: &City, kart: V3, speed: f64, walkers: &[V3], dt: f64) -> TrafficEvents {
        let mut events = TrafficEvents::default();
        self.horn_delay = (self.horn_delay - dt).max(0.);
        // Read a consistent snapshot, so a queue responds the same way in either iteration order.
        let mut waiting_on = vec![Vec::new(); self.cars.len()];
        let mut clear = vec![true; self.cars.len()];
        // Compare the next few positions along the actual turning paths, including the
        // extra length of a bus. Whichever vehicle reaches shared space first goes first.
        // Resolve each pair only once, with fleet order breaking exact ties.
        let paths: Vec<[[f64; 2]; 9]> = self.cars.iter().map(|c| std::array::from_fn(|i| self.lanes[c.lane].at(c.s + 95. * i as f64))).collect();
        for (i, car) in self.cars.iter().enumerate() {
            for (j, other) in self.cars[..i].iter().enumerate() {
                let p = car.pose.pos;
                let q = other.pose.pos;
                if (p[1] - q[1]).abs() > 220. || (p[0] - q[0]).hypot(p[2] - q[2]) > 1600. {
                    continue;
                }
                clear[i] = false;
                clear[j] = false;
                let reach = |c: &Car| if c.bus() { 3 } else { 2 };
                let mut conflict = None;
                for a in 0..9 {
                    for b in 0..9 {
                        let [x, z] = paths[i][a];
                        let [u, v] = paths[j][b];
                        if (x - u).powi(2) + (z - v).powi(2) < 305. * 305. {
                            let (ta, tb) = (a.saturating_sub(reach(car)), b.saturating_sub(reach(other)));
                            let key = (ta.max(tb), ta + tb, a + b, a, b);
                            if conflict.is_none_or(|old| key < old) {
                                conflict = Some(key);
                            }
                        }
                    }
                }
                if let Some((time, _, _, a, b)) = conflict {
                    if time <= 5 {
                        let (wait, go) = if a >= b { (i, j) } else { (j, i) };
                        waiting_on[wait].push(go);
                    }
                }
            }
        }
        // At a fully occupied four-way junction each driver can be waiting for the
        // next one. Break only cycles, giving the first vehicle in a cycle priority.
        let mut seen = vec![usize::MAX; self.cars.len()];
        let mut queue = Vec::new();
        for i in 0..self.cars.len() {
            queue.extend_from_slice(&waiting_on[i]);
            while let Some(j) = queue.pop() {
                if seen[j] == i {
                    continue;
                }
                seen[j] = i;
                if i == j {
                    waiting_on[i].clear();
                    queue.clear();
                    break;
                }
                queue.extend_from_slice(&waiting_on[j]);
            }
        }
        for (i, car) in self.cars.iter_mut().enumerate() {
            let lane = &self.lanes[car.lane];
            let bus = car.bus();
            car.pause = (car.pause - dt).max(0.0);
            car.cool = (car.cool - dt).max(0.0);
            let (fx, fz) = car.pose.yaw.sin_cos();
            let relative = |p: V3| {
                let (x, z) = (p[0] - car.pose.pos[0], p[2] - car.pose.pos[2]);
                (x * fx + z * fz, x * fz - z * fx, (p[1] - car.pose.pos[1]).abs())
            };
            let (ahead, side, height) = relative(kart);
            let blocked = height < 250. && ahead > 0. && ahead < if bus { 830. } else { 700. } && side.abs() < 265.;
            if blocked && !car.braking && car.speed > 300. && self.horn_delay == 0. {
                events.honk = true;
                self.horn_delay = 2.5;
            }
            let yield_to = !waiting_on[i].is_empty()
                || walkers.iter().any(|&p| {
                    let (a, b, h) = relative(p);
                    h < 180. && a > 0. && a < 820. && b.abs() < 245.
                });
            // Ease away from the kart on a clear straight. Keep the wheels on the road.
            let mut target = 0.;
            if !bus && clear[i] && !yield_to && height < 200. && (-100.0..850.).contains(&ahead) && (135.0..380.).contains(&side.abs()) && car.pose.steer.abs() < 0.12 {
                let d = -side.signum() * 95.;
                let [x, z] = lane.at(car.s + 230.);
                if city.on_road(x + fz * d * 2., z - fx * d * 2.) {
                    target = d;
                }
            }
            let shift = (target - car.offset) * (1. - (-dt * 6.).exp());
            let remaining = car.stop.map_or(f64::INFINITY, |s| s - car.s);
            let cruise = if bus { 670. } else { CAR_SPEED };
            let want = if car.pause > 0. || blocked || yield_to { 0. } else { (cruise * (1. - 0.5 * car.pose.steer.abs())).min((remaining.max(0.) * 2100.).sqrt()) };
            car.braking = want < car.speed - 15. || want == 0.;
            car.speed += (want - car.speed).clamp(-2400. * dt, 900. * dt);
            car.prev = car.pose;
            let travel = (car.speed * dt).min(remaining);
            if travel >= remaining {
                car.pause = 2.8;
                car.speed = 0.;
                car.braking = true;
                car.stop = Some(car.s + remaining + lane.len);
            }
            car.s += travel;
            car.pose = CarPose::on_lane(city, lane, car.s);
            if car.offset != 0. || shift != 0. {
                car.offset += shift.clamp(-travel * 0.24, travel * 0.24);
                let (sin, cos) = car.pose.yaw.sin_cos();
                car.pose.pos[0] += cos * car.offset;
                car.pose.pos[2] -= sin * car.offset;
                car.pose.pos[1] = city.road_y(car.pose.pos[0], car.pose.pos[2]);
                car.pose.steer += (car.offset - target) * -0.002;
            }
            let dy = car.pose.pos[1] - car.prev.pos[1];
            car.pose.travel = car.prev.travel + travel.hypot(dy);
            // Pay only after a clean exit. Contact invalidates this entire encounter.
            let distance = car.clearance(kart);
            if height > 250. || distance < BUMP_RADIUS || car.cool > 0. {
                car.near = false;
                car.missed = true;
            } else if distance > 510. {
                events.close_pass |= car.near && !car.missed && speed > 20.;
                car.near = false;
                car.missed = false;
            } else if distance < 410. && speed > 30. {
                car.near = true;
            }
        }
        events
    }

    /// The kart at `kart` touching a car: the direction to push it away (x, z), once per car a second.
    pub fn bump(&mut self, kart: V3) -> Option<[f64; 2]> {
        for car in &mut self.cars {
            let (dx, dz) = (kart[0] - car.pose.pos[0], kart[2] - car.pose.pos[2]);
            let d = dx.hypot(dz);
            if car.clearance(kart) < BUMP_RADIUS && (kart[1] - car.pose.pos[1]).abs() < 250.0 && car.cool <= 0.0 {
                car.pause = 1.2;
                car.cool = 1.0;
                return Some(if d > 1.0 { [dx / d, dz / d] } else { [car.pose.yaw.sin(), car.pose.yaw.cos()] });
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
            assert_eq!(x.obb, y.obb);
            assert_eq!(x.top, y.top);
            assert_eq!(x.facade, y.facade);
        }
        assert_eq!(a.trees.len(), b.trees.len());
        assert_eq!(a.solids.len(), b.solids.len());
        assert_eq!(a.terrain.h, b.terrain.h);
        assert!(a.buildings.len() > 90, "{} buildings", a.buildings.len());
        assert_eq!(a.landmarks.len(), 11);
    }

    #[test]
    fn every_district_has_its_own_buildings() {
        let c = city();
        for (d, least) in [(District::OldTown, 30), (District::Downtown, 12), (District::Hillside, 30), (District::Harbor, 3), (District::Beach, 5)] {
            let n = c.buildings.iter().filter(|b| b.district == d).count();
            assert!(n >= least, "{d:?}: {n} buildings");
        }
        let facades: std::collections::HashSet<_> = c.buildings.iter().map(|b| format!("{:?}", b.facade)).collect();
        assert!(facades.len() >= 9, "{facades:?}");
        // Towers downtown, low houses in Old Town and up the hill.
        let tallest = |d: District| c.buildings.iter().filter(|b| b.district == d).map(|b| b.top - b.base).fold(0.0, f64::max);
        assert!(tallest(District::Downtown) > 3000.0);
        assert!(tallest(District::OldTown) < 1700.0);
        // Not a grid: the Diagonal and the curving lanes have buildings along them at angles.
        let skew = c.buildings.iter().filter(|b| b.obb.u[0].abs() > 0.2 && b.obb.u[1].abs() > 0.2).count();
        assert!(skew >= 12, "{skew} buildings off the grid");
    }

    #[test]
    fn no_building_stands_on_a_road_or_in_the_water() {
        let c = city();
        for b in &c.buildings {
            for p in b.obb.ring().iter().chain([b.obb.c].iter()) {
                assert!(!c.on_road(p[0], p[1]) || b.roof == Roof::Deck, "building on {:?} at {p:?}", c.road_at(p[0], p[1]).map(|r| r.name));
                assert!(shore(p[0], p[1]).0 > 0.0, "building in the water at {p:?}");
            }
        }
        for l in &c.landmarks {
            assert!(!c.buildings.iter().any(|b| b.obb.contains(l.stop[0], l.stop[1], 150.0)), "{}'s drop-off is in a building", l.name);
        }
    }

    #[test]
    fn the_collision_has_floor_everywhere_on_the_roads() {
        let c = city();
        let world = collision(c);
        let mut checked = 0;
        for r in &c.roads {
            let len = r.length();
            let mut s = 50.0;
            while s < len {
                let (p, _) = r.at(s);
                s += 100.0;
                if c.ramps.iter().any(|m| Obb { c: m.at, u: m.dir, hu: m.length / 2.0 + 100.0, hv: m.width / 2.0 + 100.0 }.contains(p[0], p[1], 0.0)) {
                    continue;
                }
                let want = c.road_y(p[0], p[1]);
                let hit = world.find_floor(p[0], want + 50.0, p[1]);
                assert!(hit.surface.is_some() && (hit.height - want).abs() < 3.0, "{}: hole at {p:?}: {} vs {want}", r.name, hit.height);
                assert!(world.water_level(p[0], p[1]) < hit.height, "{}: under water at {p:?}", r.name);
                checked += 1;
            }
        }
        assert!(checked > 2500, "{checked}");
        // In the tunnel the floor is the tunnel's, with the ridge overhead.
        let (x, z) = ((TUNNEL.p0 + TUNNEL.p1) / 2.0, (TUNNEL.z0 + TUNNEL.z1) / 2.0);
        assert!((world.find_floor(x, TUNNEL.floor + 50.0, z).height - TUNNEL.floor).abs() < 1.0);
        assert!(world.find_floor(x, 5000.0, z).height > TUNNEL.floor + 900.0, "the ridge over the tunnel");
        // The bridges carry the roads over the canal, which is deep.
        for d in &c.decks {
            let m = [(d.a[0] + d.b[0]) / 2.0, (d.a[1] + d.b[1]) / 2.0];
            let top = d.height(0.5);
            assert!((world.find_floor(m[0], top + 50.0, m[1]).height - top).abs() < 2.0);
            assert!(world.water_level(m[0], m[1]) > c.terrain.at(m[0], m[1]) + 200.0, "deep water under the bridge");
        }
        assert!((world.find_floor(7600.0, 500.0, 12000.0).height - PIER_Y).abs() < 1.0);
        assert!(world.water_level(7600.0, 16200.0) > world.find_floor(7600.0, 0.0, 16200.0).height + 300.0, "deep sea off the pier");
    }

    #[test]
    fn the_hill_climbs_north_and_levels_off_on_the_terraces() {
        let c = city();
        let h = |z: f64| c.terrain.at(0.0, z);
        assert!(h(5000.0).abs() < 1.0);
        assert!(h(-11000.0) > 1700.0);
        for tz in TERRACE_Z {
            assert!((h(tz - 400.0) - h(tz + 400.0)).abs() < 20.0, "terrace at {tz} is level");
        }
        // Steep but drivable down Grand Boulevard.
        let mut z = 1400.0;
        let mut steepest: f64 = 0.0;
        while z > -11000.0 {
            let slope = (h(z - 200.0) - h(z)).abs() / 200.0;
            steepest = steepest.max(slope);
            z -= 200.0;
        }
        assert!(steepest > 0.3 && steepest < 0.45, "steepest {steepest}");
        // The switchbacks are level across.
        let (_, d) = along(&ZIGZAG, 1500.0);
        let (p, _) = along(&ZIGZAG, 1500.0);
        let across = c.terrain.at(p[0] - d[1] * 300.0, p[1] + d[0] * 300.0) - c.terrain.at(p[0] + d[1] * 300.0, p[1] - d[0] * 300.0);
        assert!(across.abs() < 30.0, "across the switchback: {across}");
    }

    #[test]
    fn the_edges_are_sea_and_mountains() {
        let c = city();
        // Sea to the south and the east, mountains to the north and the west.
        assert!(c.terrain.at(0.0, 13500.0) < SEA_LEVEL - 200.0);
        assert!(c.terrain.at(15000.0, -4000.0) < SEA_LEVEL - 200.0);
        assert!(c.terrain.at(0.0, -15500.0) > 3500.0);
        assert!(c.terrain.at(-16000.0, 0.0) > 1500.0);
        // The beach is sand you can drive on, just above the water.
        let x = -5000.0;
        let z = coast_z(x) - 400.0;
        assert_eq!(district(x, z), District::Beach);
        assert!(c.terrain.at(x, z) > SEA_LEVEL && c.terrain.at(x, z) < 0.0);
    }

    #[test]
    fn traffic_moves_smoothly_between_ticks_and_across_turns() {
        let city = city();
        let mut traffic = Traffic::new(city);
        let mut wrapped = false;
        for _ in 0..1800 {
            traffic.step(city, [1e6; 3], 1.0 / 30.0);
            for car in &traffic.cars {
                let prev = car.render_pose(0.0);
                let next = car.render_pose(1.0);
                wrapped |= (car.pose.yaw - prev.yaw).abs() > PI;
                assert!((next.yaw - prev.yaw).abs() < 0.2, "heading jumped on lane {}", car.lane);
                assert!(angle_delta(next.yaw, car.pose.yaw).abs() < 1e-9);
                let distance = next.travel - prev.travel;
                assert!((distance > 0.0 || car.braking) && distance < 32.0);
                // Four 120 Hz subframes per simulation tick, also covering the 60 Hz midpoint.
                let mut last = prev;
                for frame in 1..=4 {
                    let pose = car.render_pose(frame as f64 * 0.25);
                    let step = (pose.pos[0] - last.pos[0]).hypot(pose.pos[2] - last.pos[2]);
                    assert!((step > 0.0 || car.braking) && step < 7.0);
                    assert!((pose.travel - last.travel - distance * 0.25).abs() < 1e-8);
                    assert!((pose.yaw - last.yaw).abs() < 0.05);
                    last = pose;
                }
            }
        }
        assert!(wrapped);
    }

    #[test]
    fn junctions_clear_over_multiple_laps() {
        let c = city();
        let mut t = Traffic::new(c);
        let mut idle = vec![0; t.cars.len()];
        for _ in 0..6000 {
            t.step(c, [1e6; 3], 1. / 30.);
            for (k, car) in t.cars.iter().enumerate() {
                idle[k] = if car.speed < 1. { idle[k] + 1 } else { 0 };
                assert!(idle[k] < 180, "car {k} trapped at {:?}", car.pose.pos);
            }
        }
    }

    #[test]
    fn buses_dwell_then_leave_and_cars_respect_crossings() {
        let city = city();
        let mut t = Traffic::new(city);
        let stop = t.cars[0].stop.unwrap();
        let dt = 1. / 30.;
        for _ in 0..150 {
            t.step(city, [1e6; 3], dt);
        }
        assert_eq!(t.cars[0].s, stop);
        assert_eq!(t.cars[0].speed, 0.);
        for _ in 0..90 {
            t.step(city, [1e6; 3], dt);
        }
        assert!(t.cars[0].s > stop + 100.);
        let p = t.cars[0].pose;
        let walker = [p.pos[0] + 500. * p.yaw.sin(), p.pos[1], p.pos[2] + 500. * p.yaw.cos()];
        for _ in 0..18 {
            t.drive(city, [1e6; 3], 0., &[walker], dt);
        }
        assert!(t.cars[0].braking && t.cars[0].speed == 0.);
    }

    #[test]
    fn only_clean_passes_score_and_the_horn_has_a_cooldown() {
        let city = city();
        for (side, speed, score) in [(330., 44., true), (200., 44., false), (330., 5., false)] {
            let mut t = Traffic::new(city);
            let mut passes = 0;
            let mut horns = 0;
            for ahead in (0..30).map(|k| 620. - k as f64 * 45.) {
                let p = t.cars[0].pose;
                let kart = [p.pos[0] + ahead * p.yaw.sin() + side * p.yaw.cos(), p.pos[1], p.pos[2] + ahead * p.yaw.cos() - side * p.yaw.sin()];
                let e = t.drive(city, kart, speed, &[], 1. / 30.);
                passes += e.close_pass as i32;
                horns += e.honk as i32;
            }
            assert_eq!(passes, score as i32);
            assert_eq!(horns, (side < 250.) as i32);
        }
    }

    #[test]
    fn cars_follow_their_lanes_and_stop_for_the_kart() {
        let c = city();
        let mut t = Traffic::new(c);
        assert!(t.cars.len() >= 18, "{} cars", t.cars.len());
        let start: Vec<V3> = t.cars.iter().map(|c| c.pose.pos).collect();
        for _ in 0..60 {
            t.step(c, [1e6, 0.0, 1e6], 1.0 / 30.0);
        }
        for (car, s) in t.cars.iter().zip(&start) {
            let moved = (car.pose.pos[0] - s[0]).hypot(car.pose.pos[2] - s[2]);
            assert!(moved > 400.0, "car moved {moved}");
            assert!(!c.buildings.iter().any(|b| b.obb.contains(car.pose.pos[0], car.pose.pos[2], 0.0)), "car in a building at {:?}", car.pose.pos);
        }
        // Every lane keeps to the streets.
        for lane in &t.lanes {
            let mut s = 0.0;
            while s < lane.len {
                let p = lane.at(s);
                assert!(c.on_road(p[0], p[1]) || c.roads.iter().any(|r| r.dist(p[0], p[1]) < r.width / 2.0 + 120.0), "lane off the road at {p:?}");
                s += 150.0;
            }
        }
        // The tunnel's cars drive the tunnel floor, not the ridge.
        for _ in 0..600 {
            t.step(c, [1e6, 0.0, 1e6], 1.0 / 30.0);
            for car in &t.cars {
                if TUNNEL.roofed(car.pose.pos[0], car.pose.pos[2]) {
                    assert!((car.pose.pos[1] - TUNNEL.floor).abs() < 1.0, "car on the ridge at {:?}", car.pose.pos);
                }
            }
        }
        // A kart parked just ahead of a car: it stops, and touching it bumps.
        let car = t.cars[0].clone();
        let kart = [car.pose.pos[0] + car.pose.yaw.sin() * 400.0, car.pose.pos[1], car.pose.pos[2] + car.pose.yaw.cos() * 400.0];
        for _ in 0..60 {
            t.step(c, kart, 1.0 / 30.0);
        }
        let stopped = &t.cars[0];
        assert!(stopped.speed < 1.0 && stopped.braking);
        assert_eq!(stopped.render_pose(0.0).travel, stopped.render_pose(1.0).travel);
        assert!(t.bump([t.cars[0].pose.pos[0] + 100.0, t.cars[0].pose.pos[1], t.cars[0].pose.pos[2]]).is_some());
        assert!(t.bump([t.cars[0].pose.pos[0] + 100.0, t.cars[0].pose.pos[1], t.cars[0].pose.pos[2]]).is_none(), "once a second");
    }
}
