//! How Breezeport looks (`game::courier_city` is the layout and collision): chunky low-poly meshes built in code from
//! the same layout, skinned with SM64 textures from the player's own import (asphalt, cobbles, plaster, glass,
//! corrugated siding, rock...) and original tiled patterns for the trim and missing surfaces; the landmarks; the ambient cars; the pedestrians (SM64
//! characters from the import, simple figures without it) who scatter from the kart; the windmill's sails.
//!
//! Each district has its own look: cobbled lanes and brick in Old Town, glass and panel towers downtown, siding and
//! riveted sheds in the harbor, plastered villas with tiled hip roofs up the hill, sand and palms on the beach, rock
//! for the mountains, the cliffs and the ridge.
//!
//! Static geometry is merged per material and per map chunk (a 3 x 3 grid) so the whole town is a few dozen draws that
//! the camera's frustum culls chunk by chunk; vertex colours tint one textured material for many buildings.
use super::textures;
use super::Host;
use crate::game::courier_city::{self as cc, City, Coast, District, Facade, Kind, Pave, Roof, Tree, ZoneKind, G, PIER_Y, TUNNEL, X0, X1, Z0, Z1};
use crate::render::{to_bevy, SCALE};
use bevy::asset::RenderAssetUsages;
use bevy::math::DVec2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f64::consts::{PI, TAU};

type V3 = [f64; 3];

/// The materials of the town. Each is one SM64 texture (or none) tinted per vertex.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mat {
    Road,
    Cobble,
    Walk,
    OldPave,
    Concrete,
    Plaza,
    Grass,
    Path,
    Sand,
    Seabed,
    Rock,
    RedRock,
    Quay,
    Curb,
    WinBrick,
    RedBrick,
    WhiteBrick,
    Sandstone,
    StoneBrick,
    Plaster,
    Glass,
    Panel,
    Siding,
    Metal,
    Planks,
    Roof,
    RoofFlat,
    Wood,
    Flowers,
    Crate,
    Pane,
    Door,
    Shutter,
    Tread,
    Canvas,
    Sign,
    /// Painted trim, traffic and props.
    Paint,
    /// Unlit glowing colour (lamps, the lighthouse lantern).
    Glow,
    /// Unlit road paint.
    Mark,
}

const MATS: [Mat; 39] = [
    Mat::Road,
    Mat::Cobble,
    Mat::Walk,
    Mat::OldPave,
    Mat::Concrete,
    Mat::Plaza,
    Mat::Grass,
    Mat::Path,
    Mat::Sand,
    Mat::Seabed,
    Mat::Rock,
    Mat::RedRock,
    Mat::Quay,
    Mat::Curb,
    Mat::WinBrick,
    Mat::RedBrick,
    Mat::WhiteBrick,
    Mat::Sandstone,
    Mat::StoneBrick,
    Mat::Plaster,
    Mat::Glass,
    Mat::Panel,
    Mat::Siding,
    Mat::Metal,
    Mat::Planks,
    Mat::Roof,
    Mat::RoofFlat,
    Mat::Wood,
    Mat::Flowers,
    Mat::Crate,
    Mat::Pane,
    Mat::Door,
    Mat::Shutter,
    Mat::Tread,
    Mat::Canvas,
    Mat::Sign,
    Mat::Paint,
    Mat::Glow,
    Mat::Mark,
];

impl Mat {
    /// (texture name, world units per repeat across, per repeat up, tint).
    fn look(self) -> (Option<&'static str>, f64, f64, [f32; 3]) {
        match self {
            Mat::Road => (Some("asphalt"), 520.0, 520.0, [0.62, 0.62, 0.68]),
            Mat::Cobble => (Some("cobbles"), 240.0, 240.0, [0.85, 0.82, 0.78]),
            Mat::Walk => (None, 430.0, 430.0, WHITE),
            Mat::OldPave => (Some("stone"), 260.0, 260.0, [1.0, 0.95, 0.9]),
            Mat::Concrete => (Some("concrete"), 300.0, 300.0, [0.92, 0.93, 0.95]),
            Mat::Plaza => (Some("hexPave"), 260.0, 260.0, [1.0, 0.97, 0.92]),
            Mat::Grass => (Some("grassTop"), 420.0, 420.0, [1.0, 1.0, 1.0]),
            Mat::Path => (Some("flagstone"), 300.0, 300.0, [1.0, 1.0, 1.0]),
            Mat::Sand => (Some("sand"), 500.0, 500.0, [1.0, 1.0, 1.0]),
            Mat::Seabed => (Some("sand"), 900.0, 900.0, [0.55, 0.65, 0.7]),
            Mat::Rock => (Some("rock"), 600.0, 600.0, [1.0, 1.0, 1.0]),
            Mat::RedRock => (Some("redRock"), 600.0, 600.0, [1.0, 1.0, 1.0]),
            Mat::Quay => (Some("stoneBrick"), 320.0, 320.0, [0.95, 0.92, 0.88]),
            Mat::Curb => (Some("whiteStone"), 160.0, 160.0, [0.9, 0.9, 0.9]),
            Mat::WinBrick => (Some("windowBrick"), 280.0, 300.0, [1.0, 1.0, 1.0]),
            Mat::RedBrick => (Some("redBrick"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::WhiteBrick => (Some("whiteBrick"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::Sandstone => (Some("sandstone"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::StoneBrick => (Some("stoneBrick"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::Plaster => (None, 620.0, 620.0, WHITE),
            Mat::Glass => (Some("glassGrid"), 300.0, 300.0, [1.0, 1.0, 1.0]),
            Mat::Panel => (Some("panelGrid"), 280.0, 300.0, [1.0, 1.0, 1.0]),
            Mat::Siding => (Some("siding"), 300.0, 300.0, [1.0, 1.0, 1.0]),
            Mat::Metal => (Some("metalPlate"), 300.0, 300.0, [1.0, 1.0, 1.0]),
            Mat::Planks => (Some("darkPlanks"), 260.0, 260.0, [1.0, 1.0, 1.0]),
            Mat::Roof => (Some("roofTiles"), 260.0, 260.0, [1.0, 1.0, 1.0]),
            Mat::RoofFlat => (Some("slabs"), 300.0, 300.0, [0.75, 0.75, 0.78]),
            Mat::Wood => (Some("woodDeck"), 260.0, 260.0, [1.0, 1.0, 1.0]),
            Mat::Flowers => (Some("flowers"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::Crate => (Some("crate"), 220.0, 220.0, [1.0, 1.0, 1.0]),
            Mat::Pane | Mat::Door | Mat::Shutter | Mat::Sign => (None, 1.0, 1.0, WHITE),
            Mat::Paint => (None, 270., 270., WHITE),
            Mat::Canvas => (None, 165., 165., WHITE),
            Mat::Tread => (None, 290., 290., WHITE),
            Mat::Glow | Mat::Mark => (None, 100.0, 100.0, [1.0, 1.0, 1.0]),
        }
    }
    fn fitted(self) -> bool {
        matches!(self, Mat::Pane | Mat::Door | Mat::Shutter | Mat::Sign)
    }
    fn index(self) -> usize {
        MATS.iter().position(|m| *m == self).unwrap_or(0)
    }
    /// Ground-hugging surfaces neither cast shadows nor need to.
    fn flat(self) -> bool {
        matches!(self, Mat::Road | Mat::Cobble | Mat::Walk | Mat::OldPave | Mat::Concrete | Mat::Plaza | Mat::Grass | Mat::Path | Mat::Sand | Mat::Seabed | Mat::Curb | Mat::Flowers | Mat::Mark)
    }
    /// Spread over the whole town (merged per map chunk so the camera culls it piece by piece); the rest are few
    /// enough triangles to be one draw each.
    fn chunked(self) -> bool {
        matches!(self, Mat::Road | Mat::Cobble | Mat::Walk | Mat::OldPave | Mat::Concrete | Mat::Grass | Mat::Sand | Mat::Seabed | Mat::Rock | Mat::Paint | Mat::WinBrick | Mat::RedBrick | Mat::StoneBrick | Mat::Plaster | Mat::Roof)
    }
}

/// Map chunks per side (static geometry is merged per chunk so the camera culls the town piece by piece).
const CHUNKS: usize = 3;

fn chunk_of(x: f64, z: f64) -> usize {
    let cx = (((x - X0) / (X1 - X0)) * CHUNKS as f64).floor().clamp(0.0, CHUNKS as f64 - 1.0) as usize;
    let cz = (((z - Z0) / (Z1 - Z0)) * CHUNKS as f64).floor().clamp(0.0, CHUNKS as f64 - 1.0) as usize;
    cx + cz * CHUNKS
}

/// One mesh being built.
#[derive(Default)]
struct Mb {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Mb {
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> V3 {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// All the static geometry: one builder per (material, chunk).
struct Geo {
    parts: Vec<Mb>,
}

impl Geo {
    fn new() -> Geo {
        Geo { parts: (0..MATS.len() * CHUNKS * CHUNKS).map(|_| Mb::default()).collect() }
    }

    /// A convex planar polygon facing roughly `facing`, textured by world position: horizontal-ish faces by (x, z),
    /// upright ones by (distance along the face, height).
    fn face(&mut self, mat: Mat, pts: &[V3], facing: V3, color: [f32; 3]) {
        if pts.len() < 3 {
            return;
        }
        let mut pts = pts.to_vec();
        let mut n = norm(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])));
        let reverse = n[0] * facing[0] + n[1] * facing[1] + n[2] * facing[2] < 0.0;
        if reverse {
            pts.reverse();
            n = [-n[0], -n[1], -n[2]];
        }
        let (_, tu, tv, tint) = mat.look();
        let c = [color[0] * tint[0], color[1] * tint[1], color[2] * tint[2], 1.0];
        let n_cnt = pts.len() as f64;
        let mid = [pts.iter().map(|p| p[0]).sum::<f64>() / n_cnt, pts.iter().map(|p| p[2]).sum::<f64>() / n_cnt];
        let b = &mut self.parts[mat.index() * CHUNKS * CHUNKS + if mat.chunked() { chunk_of(mid[0], mid[1]) } else { 0 }];
        let base = b.pos.len() as u32;
        let flat = n[1].abs() > 0.6;
        // Upright faces: u runs along the face's horizontal direction.
        let along = norm([-n[2], 0.0, n[0]]);
        // Fit doors and window artwork to the local quad, independent of its street angle.
        // For shop signs preserve left-to-right reading even when winding was reversed.
        let fitted = mat.fitted() && pts.len() == 4 && !flat;
        let row = if mat == Mat::Sign { (hash(mid[0], mid[1]) * 4.).floor() as f32 } else { 0. };
        let (bottom, top) = if !flat && mat == Mat::Paint { pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p[1]), b.max(p[1]))) } else { (0., 0.) };
        for (i, p) in pts.iter().enumerate() {
            let uv = if fitted {
                let [mut u, mut v] = [[0., 1.], [1., 1.], [1., 0.], [0., 0.]][if reverse { 3 - i } else { i }];
                if reverse {
                    u = 1. - u;
                }
                if mat == Mat::Sign {
                    v = (row * 16. + 0.5 + 15. * v) / 64.;
                }
                [u, v]
            } else if flat {
                [(p[0] / tu) as f32, (p[2] / tu) as f32]
            } else {
                [((p[0] * along[0] + p[2] * along[2]) / tu) as f32, (-p[1] / tv) as f32]
            };
            b.pos.push(to_bevy(*p).to_array());
            b.nor.push([n[0] as f32, n[1] as f32, n[2] as f32]);
            b.uv.push(uv);
            let shade = if top - bottom > 12. {
                (0.68 + 0.4 * (p[1] - bottom) / (top - bottom)) as f32
            } else if mat == Mat::Road {
                // Broad, continuous variations across the tessellated asphalt.
                (0.97 + 0.09 * (p[0] * 0.004 + p[2] * 0.001).sin() * (p[2] * 0.005).cos()) as f32
            } else {
                1.
            };
            b.col.push([c[0] * shade, c[1] * shade, c[2] * shade, 1.]);
        }
        for k in 1..pts.len() as u32 - 1 {
            b.idx.extend([base, base + k, base + k + 1]);
        }
    }

    /// Both sides of a thin surface.
    fn sheet(&mut self, mat: Mat, pts: &[V3], facing: V3, color: [f32; 3]) {
        self.face(mat, pts, facing, color);
        self.face(mat, pts, [-facing[0], -facing[1], -facing[2]], color);
    }

    /// An axis-aligned box (sides and top; the bottom is never seen).
    fn cuboid(&mut self, mat: Mat, lo: V3, hi: V3, color: [f32; 3]) {
        self.cuboid2(mat, mat, lo, hi, color);
    }

    fn cuboid2(&mut self, side: Mat, top: Mat, lo: V3, hi: V3, color: [f32; 3]) {
        let (x0, y0, z0, x1, y1, z1) = (lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]);
        self.face(top, &[[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], [0.0, 1.0, 0.0], color);
        self.face(side, &[[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]], [0.0, 0.0, -1.0], color);
        self.face(side, &[[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], [0.0, 0.0, 1.0], color);
        self.face(side, &[[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]], [-1.0, 0.0, 0.0], color);
        self.face(side, &[[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]], [1.0, 0.0, 0.0], color);
    }

    /// An upright prism over a convex ring, optionally tapering to `top_scale` of its footprint (about its centre).
    fn prism(&mut self, side: Mat, top: Option<Mat>, ring: &[[f64; 2]], y0: f64, y1: f64, top_scale: f64, color: [f32; 3]) {
        let n = ring.len() as f64;
        let c = [ring.iter().map(|p| p[0]).sum::<f64>() / n, ring.iter().map(|p| p[1]).sum::<f64>() / n];
        let up = |p: [f64; 2]| [c[0] + (p[0] - c[0]) * top_scale, y1, c[1] + (p[1] - c[1]) * top_scale];
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let out = [(a[0] + b[0]) / 2.0 - c[0], 0.0, (a[1] + b[1]) / 2.0 - c[1]];
            self.face(side, &[[a[0], y0, a[1]], [b[0], y0, b[1]], up(b), up(a)], out, color);
        }
        if let Some(t) = top {
            let pts: Vec<V3> = ring.iter().map(|p| up(*p)).collect();
            self.face(t, &pts, [0.0, 1.0, 0.0], color);
        }
    }

    /// A box along a segment from `a` to `b` (`w` wide), from `y0` to `y1`.
    fn bar(&mut self, mat: Mat, a: [f64; 2], b: [f64; 2], w: f64, y0: f64, y1: f64, color: [f32; 3]) {
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dz).max(1e-6);
        let (nx, nz) = (-dz / l * w / 2.0, dx / l * w / 2.0);
        self.prism(mat, Some(mat), &[[a[0] + nx, a[1] + nz], [b[0] + nx, b[1] + nz], [b[0] - nx, b[1] - nz], [a[0] - nx, a[1] - nz]], y0, y1, 1.0, color);
    }

    /// A cone (or pyramid) from a ring at `y0` to an apex.
    fn cone(&mut self, mat: Mat, ring: &[[f64; 2]], y0: f64, apex: V3, color: [f32; 3]) {
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let out = [(a[0] + b[0]) / 2.0 - apex[0], 0.3, (a[1] + b[1]) / 2.0 - apex[2]];
            self.face(mat, &[[a[0], y0, a[1]], [b[0], y0, b[1]], apex], out, color);
        }
    }
}

fn circle(c: [f64; 2], r: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n).map(|k| {
        let a = (k as f64 + 0.5) * TAU / n as f64;
        [c[0] + r * a.cos(), c[1] + r * a.sin()]
    }).collect()
}

fn rect_ring(x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<[f64; 2]> {
    vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]]
}

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

/// Rough deterministic noise in 0..1 for texture variety.
fn hash(x: f64, z: f64) -> f64 {
    ((x * 0.0123 + z * 0.0371).sin() * 43758.5453).fract().abs()
}

// ---------------------------------------------------------------------------------------------
// The ground
// ---------------------------------------------------------------------------------------------

/// What the ground is at `(x, z)` (height `h`, upward normal `ny`), and its tint.
fn ground_mat(city: &City, x: f64, z: f64, h: f64, ny: f64) -> (Mat, [f32; 3]) {
    let (d, coast) = cc::shore(x, z);
    let r_island = (x - cc::ISLAND[0]).hypot(z - cc::ISLAND[1]);
    if r_island < cc::ISLAND_R + 150.0 {
        return if r_island < cc::ISLAND_R - 250.0 && ny > 0.9 { (Mat::Grass, WHITE) } else { (Mat::Rock, WHITE) };
    }
    if z > cc::coast_z(x) - 300.0 && (x - cc::ISLAND[0]).abs() < 900.0 && z < cc::ISLAND[1] && h > cc::SEA_LEVEL - 40.0 {
        return (if (x - cc::ISLAND[0]).abs() < 650.0 { Mat::Path } else { Mat::Rock }, WHITE);
    }
    if h < cc::SEA_LEVEL - 60.0 {
        return if coast == Coast::Quay && d > -400.0 { (Mat::Quay, [0.8, 0.8, 0.8]) } else { (Mat::Seabed, WHITE) };
    }
    if cc::beyond(x, z) > 0.0 || cc::spine(x, z) > 30.0 {
        // Rock where it is steep, grass where it lies back, snow on the high peaks.
        if h > 3900.0 {
            return (Mat::Rock, [1.25, 1.25, 1.3]);
        }
        if ny > 0.82 && h < 3200.0 {
            return (Mat::Grass, [0.7, 0.85, 0.62]);
        }
        return (if hash(x * 0.3, z * 0.3) > 0.55 { Mat::RedRock } else { Mat::Rock }, WHITE);
    }
    if coast == Coast::Quay && d < 260.0 {
        return (Mat::Quay, WHITE);
    }
    if coast == Coast::Cliff && d < 220.0 {
        return (Mat::Rock, WHITE);
    }
    if ny < 0.72 {
        return (Mat::Rock, WHITE);
    }
    for zn in &city.zones {
        if zn.contains(x, z, 0.0) {
            return match zn.kind {
                ZoneKind::Park => (Mat::Grass, WHITE),
                ZoneKind::Field => (if hash(x, z) > 0.6 { Mat::Flowers } else { Mat::Grass }, WHITE),
                ZoneKind::Plaza => (Mat::Plaza, WHITE),
                ZoneKind::Yard => (Mat::Concrete, [0.85, 0.85, 0.85]),
                ZoneKind::Clear => (Mat::Walk, WHITE),
            };
        }
    }
    match cc::district(x, z) {
        District::Beach => (Mat::Sand, WHITE),
        District::OldTown => (Mat::OldPave, WHITE),
        District::Downtown => (Mat::Walk, WHITE),
        District::Harbor => (Mat::Concrete, WHITE),
        District::Hillside | District::Cliffs => (Mat::Grass, [0.92, 1.0, 0.9]),
        District::Wilds => (Mat::Rock, WHITE),
    }
}

fn build_ground(g: &mut Geo, city: &City) {
    let t = &city.terrain;
    for j in 0..t.nz - 1 {
        for i in 0..t.nx - 1 {
            let (x, z) = (X0 + i as f64 * G, Z0 + j as f64 * G);
            if !cc::surface_square(x, z) && cc::beyond(x + G / 2.0, z + G / 2.0) <= 900.0 {
                // The ridge's face where the tunnel goes in (the portal is drawn instead).
                continue;
            }
            let p = |i: usize, j: usize| [X0 + i as f64 * G, t.grid(i, j), Z0 + j as f64 * G];
            let (a, b, c, d) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
            for tri in [[a, b, c], [a, c, d]] {
                let n = norm(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])));
                let ny = n[1].abs();
                let cx = (tri[0][0] + tri[1][0] + tri[2][0]) / 3.0;
                let cz = (tri[0][2] + tri[1][2] + tri[2][2]) / 3.0;
                let ch = (tri[0][1] + tri[1][1] + tri[2][1]) / 3.0;
                let (mat, tint) = ground_mat(city, cx, cz, ch, ny);
                g.face(mat, &tri, [0.0, 1.0, 0.0], tint);
            }
        }
    }
}

/// The ground beyond the map's edges: skirts from each edge out to a far seabed (under the sea) or down the far side
/// of the mountains, so the town never ends in a cliff into nothing.
fn build_apron(g: &mut Geo, city: &City) {
    let t = &city.terrain;
    let far = 70000.0;
    let deep = -1400.0;
    let mut edge = |pts: Vec<V3>, out: [f64; 2]| {
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (fa, fb) = ([a[0] + out[0] * far, deep, a[2] + out[1] * far], [b[0] + out[0] * far, deep, b[2] + out[1] * far]);
            let land = a[1].max(b[1]) > cc::SEA_LEVEL;
            g.face(if land { Mat::Rock } else { Mat::Seabed }, &[a, b, fb, fa], [0.0, 1.0, 0.0], if land { [0.8, 0.8, 0.85] } else { WHITE });
        }
    };
    let xs: Vec<V3> = (0..t.nx).map(|i| [X0 + i as f64 * G, t.grid(i, 0), Z0]).collect();
    edge(xs, [0.0, -1.0]);
    let xs: Vec<V3> = (0..t.nx).map(|i| [X0 + i as f64 * G, t.grid(i, t.nz - 1), Z0 + (t.nz - 1) as f64 * G]).collect();
    edge(xs, [0.0, 1.0]);
    let zs: Vec<V3> = (0..t.nz).map(|j| [X0, t.grid(0, j), Z0 + j as f64 * G]).collect();
    edge(zs, [-1.0, 0.0]);
    let zs: Vec<V3> = (0..t.nz).map(|j| [X0 + (t.nx - 1) as f64 * G, t.grid(t.nx - 1, j), Z0 + j as f64 * G]).collect();
    edge(zs, [1.0, 0.0]);
    // The corners.
    let (x1, z1) = (X0 + (t.nx - 1) as f64 * G, Z0 + (t.nz - 1) as f64 * G);
    for (c, h, dx, dz) in [([X0, Z0], t.grid(0, 0), -1.0, -1.0), ([x1, Z0], t.grid(t.nx - 1, 0), 1.0, -1.0), ([x1, z1], t.grid(t.nx - 1, t.nz - 1), 1.0, 1.0), ([X0, z1], t.grid(0, t.nz - 1), -1.0, 1.0)] {
        let m = if h > cc::SEA_LEVEL { Mat::Rock } else { Mat::Seabed };
        g.face(m, &[[c[0], h, c[1]], [c[0] + dx * far, deep, c[1]], [c[0] + dx * far, deep, c[1] + dz * far], [c[0], deep, c[1] + dz * far]], [0.0, 1.0, 0.0], WHITE);
    }
}

// ---------------------------------------------------------------------------------------------
// Streets
// ---------------------------------------------------------------------------------------------

/// Stations along a polyline at most `step` apart: (point, unit direction).
fn stations(pts: &[[f64; 2]], step: f64) -> Vec<([f64; 2], [f64; 2])> {
    let len: f64 = pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
    let n = (len / step).ceil().max(1.0) as usize;
    (0..=n).map(|k| {
        let s = len * k as f64 / n as f64;
        let (p, _) = cc::along(pts, s);
        // A smoothed direction (the average over a short stretch either side).
        let (a, _) = cc::along(pts, (s - 60.0).max(0.0));
        let (b, _) = cc::along(pts, (s + 60.0).min(len));
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dz).max(1e-6);
        (p, [dx / l, dz / l])
    }).collect()
}

/// A street and its paint must follow the same triangles as the terrain. Sampling only
/// the corners of a strip lets the ground cut through it on hills. Split at the grid
/// edges and their x-z diagonals before lifting each layer. All coordinates are in world units.
fn pave(g: &mut Geo, city: &City, mat: Mat, pts: &[[f64; 2]], lift: f64, color: [f32; 3]) {
    // Most downtown blocks are level. Keep those quads intact instead of multiplying
    // the vertex count on mobile. Check all terrain samples under the polygon, not just its corners.
    let index = |[x, z]: [f64; 2]| [((x - X0) / G).floor() as usize, ((z - Z0) / G).floor() as usize];
    let [mut x0, mut z0] = index(pts[0]);
    let (mut x1, mut z1) = (x0, z0);
    for &p in &pts[1..] {
        let [i, j] = index(p);
        x0 = x0.min(i);
        x1 = x1.max(i);
        z0 = z0.min(j);
        z1 = z1.max(j);
    }
    let y = city.terrain.grid(x0, z0);
    if (z0..=z1 + 1).all(|j| (x0..=x1 + 1).all(|i| city.terrain.grid(i, j) == y)) && pts.iter().all(|&[x, z]| city.road_y(x, z) == y) {
        let face: Vec<_> = pts.iter().map(|&[x, z]| [x, y + lift, z]).collect();
        g.face(mat, &face, [0.0, 1.0, 0.0], color);
        return;
    }
    pave_slope(g, city, mat, pts, lift, color);
}

fn pave_slope(g: &mut Geo, city: &City, mat: Mat, pts: &[[f64; 2]], lift: f64, color: [f32; 3]) {
    const EPS: f64 = 1e-6;
    for axis in 0..3 {
        let coord = |[x, z]: [f64; 2]| match axis {
            0 => x - X0,
            1 => z - Z0,
            _ => (x - X0) - (z - Z0),
        };
        let lo = pts.iter().copied().map(coord).fold(f64::INFINITY, f64::min);
        let cut = (((lo + EPS) / G).floor() + 1.0) * G;
        if !pts.iter().any(|&p| coord(p) > cut + EPS) {
            continue;
        }
        let mut left = Vec::with_capacity(6);
        let mut right = Vec::with_capacity(6);
        let mut a = pts[pts.len() - 1];
        for &b in pts {
            let (da, db) = (coord(a) - cut, coord(b) - cut);
            if (da < -EPS && db > EPS) || (da > EPS && db < -EPS) {
                let t = da / (da - db);
                let hit = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                left.push(hit);
                right.push(hit);
            }
            if db <= EPS {
                left.push(b);
            }
            if db >= -EPS {
                right.push(b);
            }
            a = b;
        }
        pave_slope(g, city, mat, &left, lift, color);
        pave_slope(g, city, mat, &right, lift, color);
        return;
    }
    let face: Vec<_> = pts.iter().map(|&[x, z]| [x, city.road_y(x, z) + lift, z]).collect();
    g.face(mat, &face, [0.0, 1.0, 0.0], color);
}

/// A strip `w` wide centred `off` to the left of a polyline, laid on the road's floor `lift` above it.
fn ribbon(g: &mut Geo, city: &City, mat: Mat, pts: &[[f64; 2]], off: f64, w: f64, lift: f64, color: [f32; 3]) {
    let st = stations(pts, 200.0);
    let across = (w / 200.0).ceil().max(1.0) as usize;
    let row = |p: [f64; 2], d: [f64; 2]| -> Vec<[f64; 2]> {
        let n = [-d[1], d[0]];
        (0..=across).map(|i| {
            let o = off - w / 2.0 + w * i as f64 / across as f64;
            let (x, z) = (p[0] + n[0] * o, p[1] + n[1] * o);
            [x, z]
        }).collect()
    };
    let mut prev = row(st[0].0, st[0].1);
    for (p, d) in st.iter().skip(1) {
        let cur = row(*p, *d);
        for i in 0..across {
            pave(g, city, mat, &[prev[i], prev[i + 1], cur[i + 1], cur[i]], lift, color);
        }
        prev = cur;
    }
}

fn in_other_road(city: &City, me: usize, x: f64, z: f64) -> bool {
    city.roads.iter().enumerate().any(|(k, r)| k != me && r.covers(x, z)) || city.roundabouts.iter().any(|r| (x - r.c[0]).hypot(z - r.c[1]) <= r.r_out + 40.0)
}

fn build_roads(g: &mut Geo, city: &City) {
    let yellow = [1.0, 0.82, 0.25];
    let white = [0.95, 0.95, 0.92];
    for (k, r) in city.roads.iter().enumerate() {
        // Give intersections a deterministic surface order, even with depth bias disabled.
        let (mat, lift) = match r.pave {
            Pave::Asphalt => (Mat::Road, 8.0),
            Pave::Cobble => (Mat::Cobble, 6.0),
            Pave::Flagstone => (Mat::Path, 4.0),
        };
        ribbon(g, city, mat, &r.pts, 0.0, r.width, lift, WHITE);
        // Sidewalks up the hill and in the harbor (the ground there is lawn and yard).
        let (m, _) = r.at(r.length() / 2.0);
        let side_walks = matches!(cc::district(m[0], m[1]), District::Hillside | District::Harbor | District::Cliffs) && r.pave == Pave::Asphalt;
        if side_walks {
            for s in [-1.0, 1.0] {
                ribbon(g, city, Mat::Walk, &r.pts, s * (r.width / 2.0 + 140.0), 280.0, 2.0, WHITE);
            }
        }
        // Curbs along the edges, where no other street carries on.
        let st = stations(&r.pts, 200.0);
        for side in [-1.0, 1.0] {
            for w in st.windows(2) {
                let ((p0, d0), (p1, d1)) = (w[0], w[1]);
                let e = |p: [f64; 2], d: [f64; 2], o: f64| [p[0] - d[1] * o * side, p[1] + d[0] * o * side];
                let (a, b) = (e(p0, d0, r.width / 2.0), e(p1, d1, r.width / 2.0));
                let (qa, qb) = (e(p0, d0, r.width / 2.0 + 70.0), e(p1, d1, r.width / 2.0 + 70.0));
                if city.on_road(qa[0], qa[1]) || city.on_road(qb[0], qb[1]) || TUNNEL.contains(a[0], a[1]) || cc::shore(qa[0], qa[1]).0 < 0.0 {
                    continue;
                }
                if city.decks.iter().any(|dk| dk.obb().contains(a[0], a[1], 50.0)) {
                    continue;
                }
                let (ya, yb) = (city.road_y(a[0], a[1]), city.road_y(b[0], b[1]));
                let out = [-(d0[1]) * side, 0.0, d0[0] * side];
                let (ia, ib) = (e(p0, d0, r.width / 2.0 + 30.0), e(p1, d1, r.width / 2.0 + 30.0));
                g.face(Mat::Curb, &[[a[0], ya - 10.0, a[1]], [b[0], yb - 10.0, b[1]], [b[0], yb + 18.0, b[1]], [a[0], ya + 18.0, a[1]]], [-out[0], 0.0, -out[2]], WHITE);
                g.face(Mat::Curb, &[[a[0], ya + 18.0, a[1]], [b[0], yb + 18.0, b[1]], [ib[0], yb + 18.0, ib[1]], [ia[0], ya + 18.0, ia[1]]], [0.0, 1.0, 0.0], WHITE);
            }
        }
        if r.pave != Pave::Asphalt {
            continue;
        }
        // Centre lines, and zebra crossings where the street meets another.
        let dash = |g: &mut Geo, p: [f64; 2], along: [f64; 2], len: f64, w: f64, lift: f64, color: [f32; 3]| {
            let (ax, az) = (along[0] * len / 2.0, along[1] * len / 2.0);
            let (sx, sz) = (-along[1] * w / 2.0, along[0] * w / 2.0);
            let corners = [[p[0] - ax - sx, p[1] - az - sz], [p[0] + ax - sx, p[1] + az - sz], [p[0] + ax + sx, p[1] + az + sz], [p[0] - ax + sx, p[1] - az + sz]];
            pave(g, city, Mat::Mark, &corners, lift, color);
        };
        let ramp_near = |x: f64, z: f64| city.ramps.iter().any(|m| (m.at[0] - x).hypot(m.at[1] - z) < m.length / 2.0 + m.width / 2.0 + 100.0);
        let mut was_clear = None;
        for (i, (p, d)) in st.iter().enumerate() {
            let other = in_other_road(city, k, p[0], p[1]);
            if !other && !ramp_near(p[0], p[1]) {
                if r.wide {
                    let n = [-d[1], d[0]];
                    for o in [-30.0, 30.0] {
                        dash(g, [p[0] + n[0] * o, p[1] + n[1] * o], *d, 200.0, 22.0, 12.0, yellow);
                    }
                } else if i % 3 == 0 {
                    dash(g, *p, *d, 260.0, 26.0, 12.0, white);
                }
            }
            if let Some(prev) = was_clear {
                if prev != !other {
                    // Just before the crossing, on the clear side.
                    let back = if other { -1.0 } else { 1.0 };
                    let c = [p[0] + d[0] * back * 160.0, p[1] + d[1] * back * 160.0];
                    if !in_other_road(city, k, c[0], c[1]) && !TUNNEL.contains(c[0], c[1]) {
                        let n = [-d[1], d[0]];
                        let stripes = ((r.width - 200.0) / 160.0) as i32;
                        for s in 0..stripes {
                            let o = -r.width / 2.0 + 140.0 + s as f64 * 160.0;
                            dash(g, [c[0] + n[0] * o, c[1] + n[1] * o], *d, 180.0, 80.0, 14.0, white);
                        }
                    }
                }
            }
            was_clear = Some(!other);
        }
    }
    // The roundabouts: the ring, a curbed island with grass.
    for rb in &city.roundabouts {
        let n = 48;
        let rings = 4;
        for k in 0..n {
            let (a0, a1) = (k as f64 * TAU / n as f64, (k + 1) as f64 * TAU / n as f64);
            for i in 0..rings {
                let (r0, r1) = (rb.r_in + (rb.r_out - rb.r_in) * i as f64 / rings as f64, rb.r_in + (rb.r_out - rb.r_in) * (i + 1) as f64 / rings as f64);
                let p = |a: f64, r: f64| {
                    let (x, z) = (rb.c[0] + r * a.cos(), rb.c[1] + r * a.sin());
                    [x, z]
                };
                pave(g, city, Mat::Road, &[p(a0, r0), p(a1, r0), p(a1, r1), p(a0, r1)], 10.0, WHITE);
            }
            let p = |a: f64, r: f64, dy: f64| {
                let (x, z) = (rb.c[0] + r * a.cos(), rb.c[1] + r * a.sin());
                [x, city.terrain.at(x, z) + dy, z]
            };
            g.face(Mat::Curb, &[p(a0, rb.r_in, 0.0), p(a1, rb.r_in, 0.0), p(a1, rb.r_in, 40.0), p(a0, rb.r_in, 40.0)], [-(a0.cos()), 0.0, -(a0.sin())], WHITE);
            g.face(Mat::Grass, &[[rb.c[0], city.terrain.at(rb.c[0], rb.c[1]) + 40.0, rb.c[1]], p(a0, rb.r_in, 40.0), p(a1, rb.r_in, 40.0)], [0.0, 1.0, 0.0], WHITE);
            // Dashed lane line round the ring.
            if k % 2 == 0 {
                let m = (rb.r_in + rb.r_out) / 2.0;
                let stripe = |a: f64, r: f64| [rb.c[0] + r * a.cos(), rb.c[1] + r * a.sin()];
                pave(g, city, Mat::Mark, &[stripe(a0, m - 13.0), stripe(a1, m - 13.0), stripe(a1, m + 13.0), stripe(a0, m + 13.0)], 14.0, white);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Buildings
// ---------------------------------------------------------------------------------------------

fn facade_mat(f: Facade) -> Mat {
    match f {
        Facade::WinBrick => Mat::WinBrick,
        Facade::RedBrick => Mat::RedBrick,
        Facade::WhiteBrick => Mat::WhiteBrick,
        Facade::Sandstone => Mat::Sandstone,
        Facade::StoneBrick => Mat::StoneBrick,
        Facade::Plaster => Mat::Plaster,
        Facade::Glass => Mat::Glass,
        Facade::Panel => Mat::Panel,
        Facade::Siding => Mat::Siding,
        Facade::Metal => Mat::Metal,
        Facade::Planks => Mat::Planks,
    }
}

/// Facades whose texture has no windows get painted ones.
fn needs_windows(f: Facade) -> bool {
    matches!(f, Facade::RedBrick | Facade::WhiteBrick | Facade::Sandstone | Facade::StoneBrick | Facade::Plaster)
}

fn build_buildings(g: &mut Geo, city: &City) {
    for b in &city.buildings {
        let mat = facade_mat(b.facade);
        let o = b.obb;
        let ring = o.ring();
        let (u, v) = (o.u, o.v());
        let ground = city.terrain.range_pts(&ring).0;
        // Split the wall at the stone footing, avoiding overlapping faces.
        let sill = (ground + 64.).max(b.base).min(b.top);
        if b.base < sill && needs_windows(b.facade) {
            g.prism(Mat::StoneBrick, None, &ring, b.base, sill, 1., [0.77, 0.75, 0.78]);
            g.prism(mat, None, &ring, sill, b.top, 1., b.tint);
        } else {
            g.prism(mat, None, &ring, b.base, b.top, 1., b.tint);
        }
        let at = |a: f64, bb: f64| [o.c[0] + u[0] * a + v[0] * bb, o.c[1] + u[1] * a + v[1] * bb];
        let y = b.top;
        match b.roof {
            Roof::Flat | Roof::Deck => {
                let top: Vec<V3> = ring.iter().map(|p| [p[0], y, p[1]]).collect();
                g.face(if b.roof == Roof::Deck { Mat::Concrete } else { Mat::RoofFlat }, &top, [0.0, 1.0, 0.0], WHITE);
                if b.roof == Roof::Flat {
                    // A parapet round the roof.
                    let c = [b.tint[0] * 0.85, b.tint[1] * 0.85, b.tint[2] * 0.85];
                    for k in 0..4 {
                        g.bar(Mat::Paint, ring[k], ring[(k + 1) % 4], 50.0, y, y + 70.0, c);
                    }
                    // Water tanks and roof huts on the bigger roofs, aerials on the towers.
                    if o.hu > 450.0 && o.hv > 450.0 {
                        let c = at(o.hu * 0.4, -o.hv * 0.3);
                        g.prism(Mat::Wood, Some(Mat::Wood), &circle(c, 130.0, 8), y, y + 260.0, 1.0, WHITE);
                        g.cone(Mat::Roof, &circle(c, 150.0, 8), y + 260.0, [c[0], y + 360.0, c[1]], [0.7, 0.7, 0.75]);
                        let h = at(-o.hu * 0.4, o.hv * 0.2);
                        g.prism(Mat::Paint, Some(Mat::Paint), &rect_ring(h[0] - 120.0, h[1] - 120.0, h[0] + 120.0, h[1] + 120.0), y, y + 200.0, 1.0, [0.8, 0.8, 0.82]);
                    }
                    if y - ground > 2600.0 {
                        let c = o.c;
                        g.cuboid(Mat::Paint, [c[0] - 12.0, y, c[1] - 12.0], [c[0] + 12.0, y + 700.0, c[1] + 12.0], [0.75, 0.75, 0.78]);
                        g.cuboid(Mat::Glow, [c[0] - 25.0, y + 700.0, c[1] - 25.0], [c[0] + 25.0, y + 750.0, c[1] + 25.0], [1.0, 0.25, 0.2]);
                    }
                } else {
                    // Driving lines on the Mole's roofs.
                    for k in 0..3 {
                        let a = -o.hu + o.hu * 2.0 * (k as f64 + 0.5) / 3.0;
                        let p = [at(a - 120.0, -40.0), at(a + 120.0, -40.0), at(a + 120.0, 40.0), at(a - 120.0, 40.0)];
                        g.face(Mat::Mark, &p.map(|q| [q[0], y + 3.0, q[1]]), [0.0, 1.0, 0.0], [1.0, 0.82, 0.25]);
                    }
                }
            }
            Roof::Gable(along_u) => {
                let (au, av) = if along_u { (u, v) } else { (v, [-u[0], -u[1]]) };
                let (hu, hv) = if along_u { (o.hu, o.hv) } else { (o.hv, o.hu) };
                let ridge = hv * if b.district == District::Harbor { 0.45 } else { 0.8 };
                let p = |a: f64, bb: f64, dy: f64| [o.c[0] + au[0] * a + av[0] * bb, y + dy, o.c[1] + au[1] * a + av[1] * bb];
                for s in [-1.0, 1.0] {
                    let eave = s * (hv + 40.0);
                    g.face(Mat::Roof, &[p(-hu - 30.0, eave, -20.0), p(hu + 30.0, eave, -20.0), p(hu + 30.0, 0.0, ridge), p(-hu - 30.0, 0.0, ridge)], [av[0] * s, 1.0, av[1] * s], b.roof_tint);
                    g.face(mat, &[p(s * hu, -hv, 0.0), p(s * hu, hv, 0.0), p(s * hu, 0.0, ridge)], [au[0] * s, 0.0, au[1] * s], b.tint);
                }
            }
            Roof::Hip => {
                let eaves = [at(-o.hu - 40.0, -o.hv - 40.0), at(o.hu + 40.0, -o.hv - 40.0), at(o.hu + 40.0, o.hv + 40.0), at(-o.hu - 40.0, o.hv + 40.0)];
                let apex = [o.c[0], y + o.hu.min(o.hv) * 0.75, o.c[1]];
                g.cone(Mat::Roof, &eaves, y - 20.0, apex, b.roof_tint);
            }
        }
        // The street front (the +v side).
        let (fa, fb) = (at(-o.hu, o.hv), at(o.hu, o.hv));
        let out = [v[0], v[1]];
        let len = o.hu * 2.0;
        let fp = |f: f64, push: f64, yy: f64| [fa[0] + u[0] * f + out[0] * push, yy, fa[1] + u[1] * f + out[1] * push];
        let gf = city.terrain.at((fa[0] + fb[0]) / 2.0, (fa[1] + fb[1]) / 2.0).max(b.base);
        // Fit panes to the front, back and exposed end walls.
        if needs_windows(b.facade) && y - ground < 2400.0 {
            let glass = [0.54, 0.75, 0.95];
            let frame = [0.96, 0.94, 0.88];
            for (start, dir, pushv, len) in [
                (fa, u, out, len),
                (at(o.hu, -o.hv), [-u[0], -u[1]], [-out[0], -out[1]], len),
                (at(o.hu, o.hv), [-v[0], -v[1]], u, o.hv * 2.),
                (at(-o.hu, -o.hv), v, [-u[0], -u[1]], o.hv * 2.),
            ] {
                let fl = |f: f64, yy: f64, extra: f64| [start[0] + dir[0] * f + pushv[0] * (3.0 + extra), yy, start[1] + dir[1] * f + pushv[1] * (3.0 + extra)];
                let n_cols = ((len - 200.0) / 300.0).floor().max(1.0) as usize;
                let mut yy = gf.max(ground) + 380.0;
                while yy + 200.0 < y - 60.0 {
                    for c in 0..n_cols {
                        let f = (len - (n_cols as f64 - 1.0) * 300.0) / 2.0 + c as f64 * 300.0;
                        g.face(Mat::Paint, &[fl(f - 80.0, yy - 15.0, 0.0), fl(f + 80.0, yy - 15.0, 0.0), fl(f + 80.0, yy + 195.0, 0.0), fl(f - 80.0, yy + 195.0, 0.0)], [pushv[0], 0.0, pushv[1]], frame);
                        g.face(Mat::Pane, &[fl(f - 62.0, yy, 2.0), fl(f + 62.0, yy, 2.0), fl(f + 62.0, yy + 180.0, 2.0), fl(f - 62.0, yy + 180.0, 2.0)], [pushv[0], 0.0, pushv[1]], glass);
                    }
                    yy += 330.0;
                }
            }
        }
        // Balconies with railings on the upper floors.
        if b.balconies {
            let mut yy = gf + 360.0;
            let w = (len * 0.45).min(500.0);
            let m = len / 2.0;
            while yy + 250.0 < y {
                let left = m - w / 2.;
                let right = m + w / 2.;
                let deck = [fp(left - 10., 2., yy), fp(right + 10., 2., yy), fp(right + 10., 120., yy), fp(left - 10., 120., yy)];
                let ring = deck.map(|[x, _, z]| [x, z]);
                g.prism(Mat::Curb, Some(Mat::Concrete), &ring, yy - 24., yy, 1., WHITE);
                g.face(Mat::Concrete, &deck.map(|[x, _, z]| [x, yy - 24., z]), [0., -1., 0.], [0.62, 0.62, 0.64]);
                let railing = [0.16, 0.21, 0.26];
                let slats = (w / 58.).ceil() as usize;
                for i in 0..=slats {
                    let x = left + w * i as f64 / slats as f64;
                    let slat = [fp(x - 5., 110., yy), fp(x + 5., 110., yy), fp(x + 5., 110., yy + 78.), fp(x - 5., 110., yy + 78.)];
                    g.sheet(Mat::Paint, &slat, [out[0], 0., out[1]], railing);
                }
                g.sheet(
                    Mat::Paint,
                    &[fp(m - w / 2., 110., yy + 78.), fp(m + w / 2., 110., yy + 78.), fp(m + w / 2., 110., yy + 93.), fp(m - w / 2., 110., yy + 93.)],
                    [out[0], 0., out[1]],
                    railing,
                );
                yy += 330.0;
            }
        }
        // A door, and for shops an awning over the sidewalk with shop windows.
        let m = len / 2.0;
        let door = if b.district == District::Harbor { (220.0, 360.0) } else { (70.0, 230.0) };
        g.face(
            if b.district == District::Harbor { Mat::Shutter } else { Mat::Door },
            &[fp(m - door.0, 3.0, gf), fp(m + door.0, 3.0, gf), fp(m + door.0, 3.0, gf + door.1), fp(m - door.0, 3.0, gf + door.1)],
            [out[0], 0.0, out[1]],
            if b.district == District::Harbor { [0.6, 0.68, 0.75] } else { WHITE },
        );
        if let Some(col) = b.awning {
            let (y_hi, y_lo, reach) = (gf + 360.0, gf + 270.0, 260.0);
            let stripes = ((len - 160.0) / 110.0).max(1.0) as usize;
            for s in 0..stripes {
                let (f0, f1) = (80.0 + s as f64 * 110.0, 80.0 + (s + 1) as f64 * 110.0);
                let c = if s % 2 == 0 { col } else { [0.97, 0.95, 0.9] };
                g.sheet(Mat::Canvas, &[fp(f0, 4.0, y_hi), fp(f1, 4.0, y_hi), fp(f1, reach, y_lo), fp(f0, reach, y_lo)], [out[0], 1.0, out[1]], c);
            }
            for (a0, a1) in [(m - 330.0, m - 130.0), (m + 130.0, m + 330.0)] {
                if a0 < 40.0 || a1 > len - 40.0 {
                    continue;
                }
                g.face(Mat::Pane, &[fp(a0, 5.0, gf + 60.0), fp(a1, 5.0, gf + 60.0), fp(a1, 5.0, gf + 220.0), fp(a0, 5.0, gf + 220.0)], [out[0], 0.0, out[1]], [0.62, 0.82, 1.0]);
            }
        }
        if let Some(col) = b.sign {
            let (sy0, sy1) = if b.district == District::Harbor { (y - 220.0, y - 80.0) } else { (gf + 400.0, gf + 520.0) };
            let w = (len * 0.6).min(640.0);
            g.face(Mat::Paint, &[fp(m - w / 2.0 - 15.0, 6.0, sy0 - 15.0), fp(m + w / 2.0 + 15.0, 6.0, sy0 - 15.0), fp(m + w / 2.0 + 15.0, 6.0, sy1 + 15.0), fp(m - w / 2.0 - 15.0, 6.0, sy1 + 15.0)], [out[0], 0.0, out[1]], [0.97, 0.96, 0.9]);
            g.face(Mat::Sign, &[fp(m - w / 2.0, 9.0, sy0), fp(m + w / 2.0, 9.0, sy0), fp(m + w / 2.0, 9.0, sy1), fp(m - w / 2.0, 9.0, sy1)], [out[0], 0.0, out[1]], col.map(|c|0.23+0.77*c));
        }
    }
}

fn build_lamps(g: &mut Geo, city: &City) {
    let post = [0.18, 0.3, 0.22];
    for p in &city.lamps {
        g.cuboid(Mat::Paint, [p[0] - 14.0, p[1], p[2] - 14.0], [p[0] + 14.0, p[1] + 430.0, p[2] + 14.0], post);
        g.cuboid(Mat::Paint, [p[0] - 30.0, p[1] + 400.0, p[2] - 30.0], [p[0] + 30.0, p[1] + 420.0, p[2] + 30.0], post);
        g.cuboid(Mat::Glow, [p[0] - 24.0, p[1] + 420.0, p[2] - 24.0], [p[0] + 24.0, p[1] + 480.0, p[2] + 24.0], [1.0, 0.92, 0.6]);
        g.cone(Mat::Paint, &circle([p[0], p[2]], 40.0, 4), p[1] + 480.0, [p[0], p[1] + 520.0, p[2]], post);
    }
}

/// The railings and parapets: white rails on the pier, stone parapets elsewhere.
fn build_rails(g: &mut Geo, city: &City) {
    for w in &city.rails {
        let (dx, dz) = (w.b[0] - w.a[0], w.b[1] - w.a[1]);
        let len = dx.hypot(dz);
        if len < 1.0 {
            continue;
        }
        let on_pier = city.pier.iter().any(|r| r.contains(w.a[0], w.a[1]) || r.contains(w.b[0], w.b[1]));
        if on_pier {
            let (ux, uz) = (dx / len, dz / len);
            g.bar(Mat::Paint, w.a, w.b, 40.0, w.y1 - 30.0, w.y1, [0.95, 0.95, 0.95]);
            let mut f = 0.0;
            while f <= len {
                let c = [w.a[0] + ux * f, w.a[1] + uz * f];
                g.cuboid(Mat::Paint, [c[0] - 20.0, PIER_Y, c[1] - 20.0], [c[0] + 20.0, w.y1, c[1] + 20.0], [0.95, 0.95, 0.95]);
                f += 300.0;
            }
        } else {
            g.bar(Mat::StoneBrick, w.a, w.b, 70.0, w.y0, w.y1, [0.95, 0.92, 0.85]);
        }
    }
}

fn build_ramps_pier_decks(g: &mut Geo, city: &City) {
    for r in &city.ramps {
        let (lo_l, lo_r, top_l, top_r, back_l, back_r) = cc::ramp_corners(r);
        // Chevrons up the slope.
        let n = 6;
        for s in 0..n {
            let (f0, f1) = (s as f64 / n as f64, (s + 1) as f64 / n as f64);
            let lerp = |a: V3, b: V3, f: f64| [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f + 2.0, a[2] + (b[2] - a[2]) * f];
            let c = if s % 2 == 0 { [1.0, 0.82, 0.15] } else { [0.9, 0.2, 0.15] };
            g.face(Mat::Tread, &[lerp(lo_l, top_l, f0), lerp(lo_r, top_r, f0), lerp(lo_r, top_r, f1), lerp(lo_l, top_l, f1)], [0.0, 1.0, 0.0], c);
        }
        g.face(Mat::Metal, &[top_l, top_r, back_r, back_l], [r.dir[0], 0.0, r.dir[1]], [0.3, 0.3, 0.35]);
        g.face(Mat::Metal, &[lo_l, top_l, back_l], [-r.dir[1], 0.0, r.dir[0]], [0.3, 0.3, 0.35]);
        g.face(Mat::Metal, &[lo_r, top_r, back_r], [r.dir[1], 0.0, -r.dir[0]], [0.3, 0.3, 0.35]);
    }
    for r in &city.pier {
        g.face(Mat::Wood, &[[r.x0, PIER_Y, r.z0], [r.x1, PIER_Y, r.z0], [r.x1, PIER_Y, r.z1], [r.x0, PIER_Y, r.z1]], [0.0, 1.0, 0.0], WHITE);
        g.face(Mat::Wood, &[[r.x0, PIER_Y - 40.0, r.z1], [r.x1, PIER_Y - 40.0, r.z1], [r.x1, PIER_Y, r.z1], [r.x0, PIER_Y, r.z1]], [0.0, 0.0, 1.0], [0.8, 0.8, 0.8]);
        // Piles down to the sea floor.
        let mut z = r.z0 + 200.0;
        while z < r.z1 {
            for x in [r.x0 + 60.0, r.x1 - 60.0] {
                let floor = city.terrain.at(x, z);
                g.prism(Mat::Wood, None, &circle([x, z], 45.0, 6), floor, PIER_Y, 1.0, [0.7, 0.6, 0.5]);
            }
            z += 700.0;
        }
    }
    // Bridges: the deck's edge and its arch underneath (the road is laid on top).
    for d in &city.decks {
        let o = d.obb();
        let v = o.v();
        let n = 12;
        for k in 0..n {
            let (t0, t1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
            let p = |t: f64, s: f64, dy: f64| [d.a[0] + (d.b[0] - d.a[0]) * t + v[0] * s * o.hv, d.height(t) + dy, d.a[1] + (d.b[1] - d.a[1]) * t + v[1] * s * o.hv];
            // The underside follows a deeper arch.
            let under = |t: f64| -60.0 - 220.0 * (1.0 - (PI * t).sin()).powf(0.6);
            for s in [-1.0, 1.0] {
                g.face(Mat::StoneBrick, &[p(t0, s, under(t0)), p(t1, s, under(t1)), p(t1, s, 5.0), p(t0, s, 5.0)], [v[0] * s, 0.0, v[1] * s], [0.95, 0.9, 0.82]);
            }
            g.face(Mat::StoneBrick, &[p(t0, -1.0, under(t0)), p(t1, -1.0, under(t1)), p(t1, 1.0, under(t1)), p(t0, 1.0, under(t0))], [0.0, -1.0, 0.0], [0.7, 0.68, 0.62]);
        }
    }
    // The stepped plaza and the hillside staircase.
    for (r, top) in &city.terraces {
        if r.z0 < 0. {
            g.prism(Mat::StoneBrick, Some(Mat::Concrete), &r.ring(), top - 90., *top, 1., WHITE);
            g.face(Mat::Mark, &rect_ring(r.x0, r.z1 - 14., r.x1, r.z1).iter().map(|p| [p[0], top + 3., p[1]]).collect::<Vec<_>>(), [0., 1., 0.], [0.95, 0.78, 0.25]);
        } else {
            g.prism(Mat::StoneBrick, Some(Mat::Plaza), &r.ring(), -60.0, *top, 1.0, [1.0, 0.95, 0.88]);
        }
    }
}

/// Procedural trees where the import has no tree models.
fn build_fallback_trees(g: &mut Geo, city: &City, models: [bool; 3]) {
    for (p, kind) in &city.trees {
        let have = match kind {
            Tree::Bubbly => models[0],
            Tree::Palm => models[1],
            Tree::Pine => models[2],
        };
        if have {
            continue;
        }
        g.prism(Mat::Paint, None, &circle([p[0], p[2]], 45.0, 6), p[1], p[1] + 260.0, 0.8, [0.45, 0.3, 0.2]);
        let green = match kind {
            Tree::Pine => [0.2, 0.5, 0.3],
            Tree::Palm => [0.35, 0.7, 0.3],
            Tree::Bubbly => [0.3, 0.68, 0.28],
        };
        g.cone(Mat::Paint, &circle([p[0], p[2]], 260.0, 7), p[1] + 220.0, [p[0], p[1] + 820.0, p[2]], green);
    }
}

/// The tunnel through the ridge: its walls, ceiling lights, portals with stone arches.
fn build_tunnel(g: &mut Geo, city: &City) {
    let t = TUNNEL;
    let stone = [0.92, 0.88, 0.8];
    for z in [t.z0, t.z1] {
        let inward = if z == t.z0 { 1.0 } else { -1.0 };
        g.face(Mat::StoneBrick, &[[t.p0, t.floor - 20.0, z], [t.p1, t.floor - 20.0, z], [t.p1, t.ceil, z], [t.p0, t.ceil, z]], [0.0, 0.0, inward], stone);
        // The cut walls of the approaches: from the floor up to the ridge's face.
        for (xa, xb) in [(t.x0, t.p0), (t.p1, t.x1)] {
            let top = |x: f64| city.terrain.at(x, z - inward * 5.0).max(t.floor);
            g.face(Mat::Rock, &[[xa, t.floor - 20.0, z], [xb, t.floor - 20.0, z], [xb, top(xb), z], [xa, top(xa), z]], [0.0, 0.0, inward], WHITE);
        }
    }
    g.face(Mat::Paint, &[[t.p0, t.ceil, t.z0], [t.p1, t.ceil, t.z0], [t.p1, t.ceil, t.z1], [t.p0, t.ceil, t.z1]], [0.0, -1.0, 0.0], [0.25, 0.24, 0.26]);
    let mut x = t.p0 + 150.0;
    let zc = (t.z0 + t.z1) / 2.0;
    while x < t.p1 {
        g.face(Mat::Glow, &[[x - 60.0, t.ceil - 4.0, zc - 25.0], [x + 60.0, t.ceil - 4.0, zc - 25.0], [x + 60.0, t.ceil - 4.0, zc + 25.0], [x - 60.0, t.ceil - 4.0, zc + 25.0]], [0.0, -1.0, 0.0], [1.0, 0.85, 0.5]);
        x += 300.0;
    }
    for (px, out) in [(t.p0, -1.0), (t.p1, 1.0)] {
        let roof = city.terrain.at(px - out * 30.0, zc);
        g.face(Mat::Rock, &[[px, t.ceil, t.z0], [px, t.ceil, t.z1], [px, roof, t.z1], [px, roof, t.z0]], [out, 0.0, 0.0], WHITE);
        // A stone frame round the mouth: a lintel and two jambs.
        let f = px + out * 8.0;
        let (fx0, fx1) = (f.min(f + out * 60.0), f.max(f + out * 60.0));
        g.cuboid(Mat::StoneBrick, [fx0, t.ceil - 60.0, t.z0 - 40.0], [fx1, t.ceil + 160.0, t.z1 + 40.0], stone);
        g.cuboid(Mat::StoneBrick, [fx0, t.floor, t.z0 - 40.0], [fx1, t.ceil, t.z0 + 80.0], stone);
        g.cuboid(Mat::StoneBrick, [fx0, t.floor, t.z1 - 80.0], [fx1, t.ceil, t.z1 + 40.0], stone);
    }
}

/// The Old Town arches over the lanes.
fn build_arches(g: &mut Geo, city: &City) {
    let stone = [0.95, 0.9, 0.82];
    for a in &city.arches {
        let (dx, dz) = (a.right[0] - a.left[0], a.right[1] - a.left[1]);
        let l = dx.hypot(dz).max(1.0);
        let u = [dx / l, dz / l];
        let d = [-u[1], u[0]];
        for q in [a.left, a.right] {
            let g0 = city.terrain.at(q[0], q[1]);
            let ring = [[q[0] - u[0] * 100.0 - d[0] * 100.0, q[1] - u[1] * 100.0 - d[1] * 100.0], [q[0] + u[0] * 100.0 - d[0] * 100.0, q[1] + u[1] * 100.0 - d[1] * 100.0], [q[0] + u[0] * 100.0 + d[0] * 100.0, q[1] + u[1] * 100.0 + d[1] * 100.0], [q[0] - u[0] * 100.0 + d[0] * 100.0, q[1] - u[1] * 100.0 + d[1] * 100.0]];
            g.prism(Mat::StoneBrick, Some(Mat::StoneBrick), &ring, g0 - 60.0, a.y + 900.0, 1.0, stone);
        }
        // The lintel with a curved underside.
        let n = 8;
        for k in 0..n {
            let (f0, f1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
            let p = |f: f64| [a.left[0] + dx * f, a.left[1] + dz * f];
            let under = |f: f64| a.y + 680.0 - 120.0 * (1.0 - (PI * f).sin());
            let (p0, p1) = (p(f0), p(f1));
            for s in [-1.0, 1.0] {
                let o = |q: [f64; 2]| [q[0] + d[0] * 100.0 * s, q[1] + d[1] * 100.0 * s];
                let (a0, a1) = (o(p0), o(p1));
                g.face(Mat::StoneBrick, &[[a0[0], under(f0), a0[1]], [a1[0], under(f1), a1[1]], [a1[0], a.y + 900.0, a1[1]], [a0[0], a.y + 900.0, a0[1]]], [d[0] * s, 0.0, d[1] * s], stone);
            }
            let (l0, l1, r0, r1) = ([p0[0] - d[0] * 100.0, p0[1] - d[1] * 100.0], [p1[0] - d[0] * 100.0, p1[1] - d[1] * 100.0], [p0[0] + d[0] * 100.0, p0[1] + d[1] * 100.0], [p1[0] + d[0] * 100.0, p1[1] + d[1] * 100.0]);
            g.face(Mat::StoneBrick, &[[l0[0], under(f0), l0[1]], [l1[0], under(f1), l1[1]], [r1[0], under(f1), r1[1]], [r0[0], under(f0), r0[1]]], [0.0, -1.0, 0.0], [0.8, 0.76, 0.7]);
            g.face(Mat::Roof, &[[l0[0], a.y + 900.0, l0[1]], [l1[0], a.y + 900.0, l1[1]], [r1[0], a.y + 900.0, r1[1]], [r0[0], a.y + 900.0, r0[1]]], [0.0, 1.0, 0.0], [0.9, 0.6, 0.5]);
        }
    }
}

/// The harbor's cranes, crates and containers; the beach's umbrellas.
fn build_harbor_and_beach(g: &mut Geo, city: &City) {
    let yellow = [0.95, 0.75, 0.15];
    let red = [0.85, 0.25, 0.2];
    for c in &city.cranes {
        let o = c.obb;
        let v = o.v();
        let at = |a: f64, b: f64| [o.c[0] + o.u[0] * a + v[0] * b, o.c[1] + o.u[1] * a + v[1] * b];
        let (y0, top) = (c.y, c.y + 1300.0);
        let legs = [at(-o.hu, -o.hv), at(o.hu, -o.hv), at(o.hu, o.hv), at(-o.hu, o.hv)];
        for l in legs {
            g.cuboid(Mat::Paint, [l[0] - 40.0, y0, l[1] - 40.0], [l[0] + 40.0, top, l[1] + 40.0], yellow);
        }
        for k in 0..4 {
            g.bar(Mat::Paint, legs[k], legs[(k + 1) % 4], 70.0, top - 80.0, top, yellow);
            g.bar(Mat::Paint, legs[k], legs[(k + 1) % 4], 40.0, y0 + 600.0, y0 + 650.0, yellow);
        }
        // The cab and the boom out over the water, with its counterweight behind.
        let m = o.c;
        g.cuboid(Mat::Paint, [m[0] - 160.0, top, m[1] - 160.0], [m[0] + 160.0, top + 260.0, m[1] + 160.0], red);
        let tip = [m[0] + c.reach[0] * 2200.0, m[1] + c.reach[1] * 2200.0];
        let back = [m[0] - c.reach[0] * 700.0, m[1] - c.reach[1] * 700.0];
        g.bar(Mat::Paint, back, tip, 90.0, top + 260.0, top + 350.0, yellow);
        g.cuboid(Mat::Paint, [back[0] - 120.0, top + 120.0, back[1] - 120.0], [back[0] + 120.0, top + 260.0, back[1] + 120.0], [0.4, 0.4, 0.45]);
        g.cuboid(Mat::Paint, [tip[0] - 7.0, top - 400.0, tip[1] - 7.0], [tip[0] + 7.0, top + 260.0, tip[1] + 7.0], [0.2, 0.2, 0.2]);
        g.cuboid(Mat::Paint, [tip[0] - 60.0, top - 460.0, tip[1] - 60.0], [tip[0] + 60.0, top - 400.0, tip[1] + 60.0], red);
    }
    for (o, y0, y1, col) in &city.crates {
        let ring = o.ring();
        match col {
            None => g.prism(Mat::Crate, Some(Mat::Crate), &ring, *y0, *y1, 1.0, WHITE),
            Some(c) => g.prism(Mat::Metal, Some(Mat::Metal), &ring, *y0, *y1 - 4.0, 1.0, [c[0] * 1.6, c[1] * 1.6, c[2] * 1.6]),
        }
    }
    for (p, col) in &city.umbrellas {
        g.cuboid(Mat::Paint, [p[0] - 10.0, p[1], p[2] - 10.0], [p[0] + 10.0, p[1] + 300.0, p[2] + 10.0], [0.9, 0.9, 0.9]);
        let ring = circle([p[0], p[2]], 230.0, 8);
        for k in 0..8 {
            let (a, b) = (ring[k], ring[(k + 1) % 8]);
            let c = if k % 2 == 0 { *col } else { WHITE };
            g.sheet(Mat::Canvas, &[[a[0], p[1] + 250.0, a[1]], [b[0], p[1] + 250.0, b[1]], [p[0], p[1] + 340.0, p[2]]], [0.0, 1.0, 0.0], c);
        }
        g.face(Mat::Paint, &[[p[0] + 60.0, p[1] + 8.0, p[2] + 40.0], [p[0] + 260.0, p[1] + 8.0, p[2] + 40.0], [p[0] + 260.0, p[1] + 8.0, p[2] + 140.0], [p[0] + 60.0, p[1] + 8.0, p[2] + 140.0]], [0.0, 1.0, 0.0], [col[0] * 0.8 + 0.2, col[1] * 0.8 + 0.2, col[2] * 0.8 + 0.2]);
    }
}

/// Far scenery: a ring of peaks behind the mountains, islands out at sea.
fn build_distance(g: &mut Geo) {
    let haze = [0.72, 0.78, 0.9];
    for k in 0..26 {
        let a = PI * (0.95 + 0.62 * k as f64 / 25.0);
        let r = 26000.0 + 3500.0 * (k as f64 * 1.7).sin();
        let c = [-1500.0 + r * a.cos(), -2000.0 + r * a.sin() * 0.9];
        let h = 6500.0 + 2500.0 * (k as f64 * 2.3).sin().abs();
        let w = 4200.0 + 1500.0 * (k as f64 * 0.9).cos().abs();
        g.cone(Mat::Rock, &circle(c, w, 7), -400.0, [c[0], h, c[1]], haze);
        g.cone(Mat::Rock, &circle(c, w * 0.28, 7), h * 0.72, [c[0], h + 10.0, c[1]], [1.3, 1.3, 1.35]);
    }
    for (c, r, h) in [([24000.0, 22000.0], 3000.0, 900.0), ([-8000.0, 30000.0], 4200.0, 1500.0), ([30000.0, 4000.0], 2600.0, 700.0), ([12000.0, 32000.0], 2000.0, 500.0)] {
        g.cone(Mat::Grass, &circle(c, r, 9), cc::SEA_LEVEL - 100.0, [c[0], h, c[1]], [0.65, 0.8, 0.65]);
    }
}

fn build_landmarks(g: &mut Geo, city: &City, have: &dyn Fn(&str) -> bool) {
    for l in &city.landmarks {
        let a = l.at;
        let gy = city.terrain.at(a[0], a[1]);
        match l.kind {
            Kind::Lighthouse => {
                // Red and white bands, tapering.
                let bands = 6;
                for k in 0..bands {
                    let (y0, y1) = (gy + 2700.0 * k as f64 / bands as f64, gy + 2700.0 * (k + 1) as f64 / bands as f64);
                    let (r0, r1) = (360.0 - 100.0 * k as f64 / bands as f64, 360.0 - 100.0 * (k + 1) as f64 / bands as f64);
                    let c = if k % 2 == 0 { [1.0, 1.0, 1.0] } else { [0.92, 0.22, 0.2] };
                    g.prism(Mat::WhiteBrick, None, &circle(a, r0, 14), y0, y1, r1 / r0, c);
                }
                g.prism(Mat::Paint, Some(Mat::Paint), &circle(a, 360.0, 14), gy + 2700.0, gy + 2760.0, 1.0, [0.2, 0.2, 0.25]);
                g.prism(Mat::Glow, None, &circle(a, 200.0, 10), gy + 2760.0, gy + 3020.0, 1.0, [1.0, 0.95, 0.55]);
                g.cone(Mat::Paint, &circle(a, 270.0, 10), gy + 3020.0, [a[0], gy + 3380.0, a[1]], [0.9, 0.2, 0.18]);
                // Boulders round the island's edge (none where the causeway comes in).
                for k in 0..12 {
                    let t = k as f64 / 12.0 * TAU;
                    let c = [cc::ISLAND[0] + 1150.0 * t.cos(), cc::ISLAND[1] + 1150.0 * t.sin()];
                    if c[1] < cc::ISLAND[1] - 700.0 && (c[0] - cc::ISLAND[0]).abs() < 900.0 {
                        continue;
                    }
                    g.cone(Mat::Rock, &circle(c, 280.0, 6), cc::SEA_LEVEL - 150.0, [c[0], 220.0, c[1]], [0.85, 0.85, 0.85]);
                }
            }
            Kind::Clocktower => {
                let gy = city.floor(a[0], a[1]);
                let s = 350.0;
                g.prism(Mat::Sandstone, None, &rect_ring(a[0] - s, a[1] - s, a[0] + s, a[1] + s), gy - 20.0, gy + 2900.0, 1.0, [1.0, 0.95, 0.85]);
                g.prism(Mat::WhiteBrick, Some(Mat::Paint), &rect_ring(a[0] - s - 40.0, a[1] - s - 40.0, a[0] + s + 40.0, a[1] + s + 40.0), gy + 2900.0, gy + 3500.0, 1.0, WHITE);
                // Clock faces on all four sides, showing ten past ten.
                for (n, u) in [([0.0, -1.0], [1.0, 0.0]), ([0.0, 1.0], [-1.0, 0.0]), ([1.0, 0.0], [0.0, 1.0]), ([-1.0, 0.0], [0.0, -1.0])] {
                    let c = [a[0] + n[0] * (s + 46.0), gy + 3200.0, a[1] + n[1] * (s + 46.0)];
                    let face: Vec<V3> = (0..16).map(|k| {
                        let t = k as f64 / 16.0 * TAU;
                        [c[0] + u[0] * 230.0 * t.cos(), c[1] + 230.0 * t.sin(), c[2] + u[1] * 230.0 * t.cos()]
                    }).collect();
                    g.face(Mat::Glow, &face, [n[0], 0.0, n[1]], [1.0, 0.97, 0.85]);
                    for (ang, len, w) in [(PI * 0.5 + PI / 3.0, 140.0, 22.0), (PI * 0.5 - PI / 3.0, 200.0, 14.0)] {
                        let (dx, dy) = (ang.cos(), ang.sin());
                        let p = |f: f64, side: f64| [c[0] + n[0] * 4.0 + u[0] * (dx * f - dy * side), c[1] + dy * f + dx * side, c[2] + n[1] * 4.0 + u[1] * (dx * f - dy * side)];
                        g.face(Mat::Paint, &[p(0.0, -w), p(len, -w), p(len, w), p(0.0, w)], [n[0], 0.0, n[1]], [0.1, 0.1, 0.12]);
                    }
                }
                g.cone(Mat::Roof, &rect_ring(a[0] - s - 80.0, a[1] - s - 80.0, a[0] + s + 80.0, a[1] + s + 80.0), gy + 3500.0, [a[0], gy + 4300.0, a[1]], [0.55, 0.85, 0.6]);
                if !have("actors/star/star_geo.glb") {
                    g.prism(Mat::Glow, None, &circle(a, 90.0, 5), gy + 4300.0, gy + 4500.0, 0.2, [1.0, 0.85, 0.2]);
                }
            }
            Kind::Market => {
                // The arcade: brick walls, a glass roof on beams, stalls along the west wall.
                let (x0, x1, z0, z1) = (6050.0, 7150.0, 3300.0, 5300.0);
                let hi = city.terrain.range(&cc::Rect::new(x0, z0, x1, z1)).1;
                for (wx0, wx1) in [(x0, x0 + 100.0), (x1 - 100.0, x1)] {
                    g.prism(Mat::RedBrick, Some(Mat::RedBrick), &rect_ring(wx0, z0, wx1, z1), gy - 60.0, hi + 520.0, 1.0, [1.0, 0.9, 0.85]);
                }
                g.prism(Mat::Paint, None, &rect_ring(x0 - 30.0, z0 - 30.0, x1 + 30.0, z1 + 30.0), hi + 520.0, hi + 600.0, 1.0, [0.3, 0.4, 0.35]);
                let xm = (x0 + x1) / 2.0;
                let mut z = z0;
                while z < z1 {
                    let za = (z + 250.0).min(z1);
                    g.face(Mat::Glass, &[[x0 - 30.0, hi + 600.0, z], [xm, hi + 820.0, z], [xm, hi + 820.0, za], [x0 - 30.0, hi + 600.0, za]], [-0.5, 1.0, 0.0], [0.7, 0.85, 1.0]);
                    g.face(Mat::Glass, &[[x1 + 30.0, hi + 600.0, z], [xm, hi + 820.0, z], [xm, hi + 820.0, za], [x1 + 30.0, hi + 600.0, za]], [0.5, 1.0, 0.0], [0.7, 0.85, 1.0]);
                    z = za;
                }
                for (gz, sign) in [(z0, -1.0), (z1, 1.0)] {
                    g.face(Mat::RedBrick, &[[x0 - 30.0, hi + 600.0, gz], [x1 + 30.0, hi + 600.0, gz], [xm, hi + 820.0, gz]], [0.0, 0.0, sign], WHITE);
                    // A banner over each entrance.
                    g.sheet(Mat::Paint, &[[x0 + 100.0, hi + 420.0, gz + sign * 10.0], [x1 - 100.0, hi + 420.0, gz + sign * 10.0], [x1 - 100.0, hi + 520.0, gz + sign * 10.0], [x0 + 100.0, hi + 520.0, gz + sign * 10.0]], [0.0, 0.0, sign], l.color);
                }
                for (r, top) in &city.stalls {
                    let lo = city.terrain.range(r).0;
                    g.cuboid2(Mat::Wood, Mat::Wood, [r.x0, lo, r.z0], [r.x1, top - 140.0, r.z1], WHITE);
                    let n = 4;
                    for s in 0..n {
                        let (za, zb) = (r.z0 + r.d() * s as f64 / n as f64, r.z0 + r.d() * (s + 1) as f64 / n as f64);
                        let c = if s % 2 == 0 { [0.95, 0.3, 0.25] } else { [1.0, 0.97, 0.9] };
                        g.sheet(Mat::Canvas, &[[r.x0, top + 40.0, za], [r.x0, top + 40.0, zb], [r.x1 + 90.0, *top - 30.0, zb], [r.x1 + 90.0, *top - 30.0, za]], [1.0, 1.0, 0.0], c);
                    }
                    let cy = top - 140.0;
                    for k in 0..3 {
                        let z = r.z0 + 70.0 + k as f64 * 110.0;
                        let c = [[1.0, 0.55, 0.1], [0.95, 0.2, 0.2], [0.5, 0.85, 0.2]][k];
                        g.cuboid(Mat::Paint, [r.x0 + 40.0, cy, z - 40.0], [r.x1 - 30.0, cy + 50.0, z + 40.0], c);
                    }
                }
            }
            Kind::Observatory => {
                g.prism(Mat::WhiteBrick, None, &circle(a, 680.0, 18), gy - 60.0, gy + 900.0, 1.0, WHITE);
                let rings = 6;
                for k in 0..rings {
                    let (t0, t1) = (k as f64 / rings as f64 * PI / 2.0, (k + 1) as f64 / rings as f64 * PI / 2.0);
                    let (r0, r1) = (700.0 * t0.cos(), 700.0 * t1.cos());
                    let (y0, y1) = (gy + 900.0 + 700.0 * t0.sin(), gy + 900.0 + 700.0 * t1.sin());
                    if k + 1 == rings {
                        g.cone(Mat::Paint, &circle(a, r0, 18), y0, [a[0], y1, a[1]], [0.82, 0.86, 0.92]);
                    } else {
                        g.prism(Mat::Paint, None, &circle(a, r0, 18), y0, y1, r1 / r0, [0.82, 0.86, 0.92]);
                    }
                }
                // The open slit and the telescope poking out of it (toward the sea).
                g.sheet(Mat::Paint, &[[a[0] - 90.0, gy + 1150.0, a[1] + 640.0], [a[0] + 90.0, gy + 1150.0, a[1] + 640.0], [a[0] + 90.0, gy + 1560.0, a[1] + 300.0], [a[0] - 90.0, gy + 1560.0, a[1] + 300.0]], [0.0, 0.6, 1.0], [0.1, 0.12, 0.2]);
                let tube: Vec<V3> = vec![[a[0] - 60.0, gy + 1350.0, a[1] + 420.0], [a[0] + 60.0, gy + 1350.0, a[1] + 420.0], [a[0] + 60.0, gy + 1600.0, a[1] + 800.0], [a[0] - 60.0, gy + 1600.0, a[1] + 800.0]];
                g.sheet(Mat::Paint, &tube, [0.0, 1.0, -0.6], [0.85, 0.75, 0.3]);
            }
            Kind::Station => {
                let hall = cc::station_hall(a);
                let (lo, hi) = city.terrain.range(&hall);
                let top = hi + 1000.0;
                g.prism(Mat::RedBrick, None, &hall.ring(), lo - 60.0, top, 1.0, WHITE);
                let zm = (hall.z0 + hall.z1) / 2.0;
                g.face(Mat::Roof, &[[hall.x0 - 60.0, top, hall.z0 - 60.0], [hall.x1 + 60.0, top, hall.z0 - 60.0], [hall.x1 + 60.0, top + 380.0, zm], [hall.x0 - 60.0, top + 380.0, zm]], [0.0, 1.0, -1.0], [0.6, 0.8, 0.6]);
                g.face(Mat::Roof, &[[hall.x0 - 60.0, top, hall.z1 + 60.0], [hall.x1 + 60.0, top, hall.z1 + 60.0], [hall.x1 + 60.0, top + 380.0, zm], [hall.x0 - 60.0, top + 380.0, zm]], [0.0, 1.0, 1.0], [0.6, 0.8, 0.6]);
                g.face(Mat::RedBrick, &[[hall.x0, top, hall.z0], [hall.x0, top, hall.z1], [hall.x0, top + 380.0, zm]], [-1.0, 0.0, 0.0], WHITE);
                g.face(Mat::RedBrick, &[[hall.x1, top, hall.z0], [hall.x1, top, hall.z1], [hall.x1, top + 380.0, zm]], [1.0, 0.0, 0.0], WHITE);
                // A clock over the doors and a canopy along the front.
                let fz = hall.z1 + 4.0;
                let fy = city.terrain.at(a[0], hall.z1);
                let face: Vec<V3> = (0..14).map(|k| {
                    let t = k as f64 / 14.0 * TAU;
                    [a[0] + 160.0 * t.cos(), fy + 760.0 + 160.0 * t.sin(), fz]
                }).collect();
                g.face(Mat::Glow, &face, [0.0, 0.0, 1.0], [1.0, 0.97, 0.85]);
                g.face(Mat::Paint, &[[a[0] - 100.0, fy, fz], [a[0] + 100.0, fy, fz], [a[0] + 100.0, fy + 330.0, fz], [a[0] - 100.0, fy + 330.0, fz]], [0.0, 0.0, 1.0], [0.3, 0.2, 0.12]);
                g.sheet(Mat::Paint, &[[hall.x0 + 100.0, fy + 420.0, hall.z1], [hall.x1 - 100.0, fy + 420.0, hall.z1], [hall.x1 - 100.0, fy + 360.0, hall.z1 + 300.0], [hall.x0 + 100.0, fy + 360.0, hall.z1 + 300.0]], [0.0, 1.0, 0.2], [0.3, 0.6, 0.35]);
                if !have("actors/warp_pipe/warp_pipe_geo.glb") {
                    let p = cc::station_pipe(a);
                    let py = city.terrain.at(p[0], p[1]);
                    g.prism(Mat::Paint, None, &circle(p, 340.0, 16), py, py + 380.0, 1.0, [0.2, 0.75, 0.25]);
                    g.prism(Mat::Paint, Some(Mat::Paint), &circle(p, 380.0, 16), py + 380.0, py + 490.0, 1.0, [0.25, 0.85, 0.3]);
                }
            }
            Kind::Stadium => {
                let ring = cc::stadium_ring(a);
                g.prism(Mat::WhiteBrick, None, &ring, gy - 40.0, gy + 760.0, 1.0, [0.95, 0.92, 1.0]);
                g.prism(Mat::Paint, None, &ring, gy + 760.0, gy + 900.0, 1.0, [0.85, 0.3, 0.85]);
                // Tiers inside and the pitch.
                let pitch: Vec<[f64; 2]> = ring.iter().map(|p| [a[0] + (p[0] - a[0]) * 0.62, a[1] + (p[1] - a[1]) * 0.62]).collect();
                for k in 0..ring.len() {
                    let (o0, o1, i0, i1) = (ring[k], ring[(k + 1) % ring.len()], pitch[k], pitch[(k + 1) % ring.len()]);
                    let col = if k % 2 == 0 { [0.35, 0.55, 0.95] } else { [0.95, 0.85, 0.3] };
                    g.face(Mat::Paint, &[[o0[0], gy + 880.0, o0[1]], [o1[0], gy + 880.0, o1[1]], [i1[0], gy + 120.0, i1[1]], [i0[0], gy + 120.0, i0[1]]], [a[0] - o0[0], 1.0, a[1] - o0[1]], col);
                }
                let pts: Vec<V3> = pitch.iter().map(|p| [p[0], gy + 120.0, p[1]]).collect();
                g.face(Mat::Grass, &pts, [0.0, 1.0, 0.0], [0.8, 1.0, 0.8]);
                // Floodlights at four corners.
                for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let p = [a[0] + dx * 1000.0, a[1] + dz * 850.0];
                    g.cuboid(Mat::Paint, [p[0] - 30.0, gy, p[1] - 30.0], [p[0] + 30.0, gy + 1500.0, p[1] + 30.0], [0.6, 0.6, 0.65]);
                    g.cuboid(Mat::Glow, [p[0] - 120.0, gy + 1500.0, p[1] - 40.0], [p[0] + 120.0, gy + 1640.0, p[1] + 40.0], [1.0, 1.0, 0.85]);
                }
            }
            Kind::Fountain => {
                let outer = circle(a, 460.0, 16);
                g.prism(Mat::Curb, Some(Mat::Curb), &outer, gy - 30.0, gy + 130.0, 1.0, WHITE);
                let water: Vec<V3> = circle(a, 400.0, 16).iter().map(|p| [p[0], gy + 132.0, p[1]]).collect();
                g.face(Mat::Glow, &water, [0.0, 1.0, 0.0], [0.45, 0.75, 1.0]);
                g.prism(Mat::WhiteBrick, None, &circle(a, 110.0, 8), gy + 130.0, gy + 650.0, 0.8, WHITE);
                g.prism(Mat::Curb, Some(Mat::Glow), &circle(a, 260.0, 12), gy + 520.0, gy + 580.0, 1.0, WHITE);
            }
            Kind::Windmill => {
                g.prism(Mat::WhiteBrick, None, &circle(a, 480.0, 8), gy - 60.0, gy + 1900.0, 0.7, [1.0, 0.97, 0.9]);
                g.cone(Mat::Roof, &circle(a, 380.0, 8), gy + 1900.0, [a[0], gy + 2450.0, a[1]], [0.85, 0.35, 0.25]);
                g.face(Mat::Paint, &[[a[0] - 110.0, gy, a[1] + 485.0], [a[0] + 110.0, gy, a[1] + 485.0], [a[0] + 110.0, gy + 300.0, a[1] + 470.0], [a[0] - 110.0, gy + 300.0, a[1] + 470.0]], [0.0, 0.0, 1.0], [0.4, 0.25, 0.15]);
            }
            Kind::Chomp => {
                g.prism(Mat::StoneBrick, Some(Mat::StoneBrick), &circle(a, 330.0, 12), gy - 60.0, gy + 220.0, 1.0, WHITE);
                if !have("actors/chain_chomp/chain_chomp_geo.glb") {
                    for k in 0..4 {
                        let (y0, y1) = (gy + 300.0 + k as f64 * 230.0, gy + 300.0 + (k + 1) as f64 * 230.0);
                        let r = 440.0 * (1.0 - ((k as f64 + 0.5) / 4.0 * 2.0 - 1.0).powi(2)).sqrt().max(0.3);
                        g.prism(Mat::Paint, Some(Mat::Paint), &circle(a, r, 12), y0, y1, 1.0, [0.1, 0.1, 0.12]);
                    }
                }
                if !have("actors/poundable_pole/wooden_post_geo.glb") {
                    g.prism(Mat::Wood, Some(Mat::Wood), &circle([a[0] + 520.0, a[1] - 200.0], 140.0, 8), gy, gy + 600.0, 1.0, WHITE);
                }
                // The chain from the post to the ball.
                for k in 0..5 {
                    let f = k as f64 / 5.0;
                    let p = [a[0] + 520.0 * (1.0 - f), gy + 550.0 + 200.0 * f, a[1] - 200.0 * (1.0 - f)];
                    g.prism(Mat::Paint, Some(Mat::Paint), &circle([p[0], p[2]], 45.0, 6), p[1] - 40.0, p[1] + 40.0, 1.0, [0.35, 0.35, 0.4]);
                }
            }
            Kind::Keep => {
                let s = 520.0;
                let top = gy + 2200.0;
                g.prism(Mat::StoneBrick, Some(Mat::StoneBrick), &rect_ring(a[0] - s, a[1] - s, a[0] + s, a[1] + s), gy - 60.0, top, 1.0, [0.95, 0.9, 0.85]);
                for k in 0..5 {
                    let f = -s + 60.0 + k as f64 * (2.0 * s - 120.0) / 4.0;
                    for (x, z) in [(a[0] + f, a[1] - s + 60.0), (a[0] + f, a[1] + s - 60.0), (a[0] - s + 60.0, a[1] + f), (a[0] + s - 60.0, a[1] + f)] {
                        g.cuboid(Mat::StoneBrick, [x - 60.0, top, z - 60.0], [x + 60.0, top + 160.0, z + 60.0], [0.95, 0.9, 0.85]);
                    }
                }
                for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let t = [a[0] + dx * 560.0, a[1] + dz * 560.0];
                    g.prism(Mat::StoneBrick, None, &circle(t, 200.0, 8), gy - 60.0, gy + 2600.0, 1.0, [0.95, 0.9, 0.85]);
                    g.cone(Mat::Roof, &circle(t, 250.0, 8), gy + 2600.0, [t[0], gy + 3100.0, t[1]], [0.9, 0.3, 0.3]);
                }
                // The flag on the roof.
                g.cuboid(Mat::Paint, [a[0] - 15.0, top, a[1] - 15.0], [a[0] + 15.0, top + 900.0, a[1] + 15.0], [0.85, 0.85, 0.85]);
                g.sheet(Mat::Paint, &[[a[0], top + 600.0, a[1]], [a[0] + 420.0, top + 700.0, a[1]], [a[0], top + 880.0, a[1]]], [0.0, 0.0, 1.0], [0.95, 0.25, 0.2]);
                if !have("actors/door/castle_door_geo.glb") {
                    g.face(Mat::Paint, &[[a[0] - 160.0, gy, a[1] + s + 3.0], [a[0] + 160.0, gy, a[1] + s + 3.0], [a[0] + 160.0, gy + 500.0, a[1] + s + 3.0], [a[0] - 160.0, gy + 500.0, a[1] + s + 3.0]], [0.0, 0.0, 1.0], [0.4, 0.25, 0.15]);
                }
            }
            Kind::Pier => {}
        }
    }
    // The Star Circle's column.
    let c = cc::STAR_CIRCLE;
    let gy = city.terrain.at(c[0], c[1]);
    g.prism(Mat::Curb, Some(Mat::Flowers), &circle(c, 420.0, 12), gy, gy + 160.0, 1.0, WHITE);
    g.prism(Mat::WhiteBrick, None, &circle(c, 130.0, 8), gy + 160.0, gy + 1500.0, 0.85, WHITE);
    g.prism(Mat::Paint, Some(Mat::Glow), &circle(c, 170.0, 8), gy + 1500.0, gy + 1560.0, 1.0, [0.9, 0.8, 0.4]);
    if !have("actors/star/star_geo.glb") {
        g.prism(Mat::Glow, None, &circle(c, 90.0, 5), gy + 1600.0, gy + 1800.0, 0.2, [1.0, 0.85, 0.2]);
    }
}

/// A landmark's flag beside its drop-off, in its colour, seen from down the street.
fn build_signs(g: &mut Geo, city: &City) {
    for l in &city.landmarks {
        let p = [l.stop[0] - 420.0, l.stop[1]];
        let y = city.floor(p[0], p[1]);
        g.cuboid(Mat::Paint, [p[0] - 18.0, y, p[1] - 18.0], [p[0] + 18.0, y + 900.0, p[1] + 18.0], [0.9, 0.9, 0.9]);
        g.sheet(Mat::Paint, &[[p[0], y + 620.0, p[1]], [p[0] + 360.0, y + 740.0, p[1]], [p[0], y + 880.0, p[1]]], [0.0, 0.0, 1.0], l.color);
    }
}

// ---------------------------------------------------------------------------------------------
// Moving parts
// ---------------------------------------------------------------------------------------------

mod festival;
pub(crate) mod footpaths;
mod finishes;
mod streets;
mod traffic;

fn merge(g: Geo) -> Mb {
    let mut all = Mb::default();
    for p in g.parts {
        let base = all.pos.len() as u32;
        all.pos.extend(p.pos);
        all.nor.extend(p.nor);
        all.uv.extend(p.uv);
        all.col.extend(p.col);
        all.idx.extend(p.idx.into_iter().map(|i| i + base));
    }
    all
}

/// Characters from the player's import who stroll the sidewalks.
const PEDS: [(&str, f32, [f32; 3]); 6] = [
    ("actors/toad/toad_geo.glb", 1.15, [1.0, 0.45, 0.4]),
    ("actors/goomba/goomba_geo.glb", 1.1, [0.6, 0.35, 0.2]),
    ("actors/bobomb/bobomb_buddy_geo.glb", 1.0, [1.0, 0.6, 0.8]),
    ("actors/koopa/koopa_with_shell_geo.glb", 1.1, [0.5, 0.9, 0.4]),
    ("actors/toad/toad_geo.glb", 1.0, [0.4, 0.6, 1.0]),
    ("actors/penguin/penguin_geo.glb", 0.9, [0.3, 0.3, 0.35]),
];

/// Imported walk cycles, in source frames at 30 Hz. The penguin starts with five
/// lead-in frames. Stride is the distance covered by a full left/right cycle.
#[derive(Clone, Copy)]
struct Gait {
    clip: usize,
    start: f64,
    end: f64,
    stride: f64,
}

fn gait(model: &str) -> Gait {
    let (clip, start, end, stride) = match model {
        "actors/koopa/koopa_with_shell_geo.glb" => (9, 0.0, 29.0, 120.0),
        "actors/penguin/penguin_geo.glb" => (3, 5.0, 19.0, 95.0),
        "actors/bobomb/bobomb_buddy_geo.glb" => (0, 0.0, 24.0, 95.0),
        "actors/goomba/goomba_geo.glb" => (0, 0.0, 29.0, 100.0),
        _ => (0, 0.0, 25.0, 105.0),
    };
    Gait { clip, start, end, stride }
}

const PED_SPACE: f64 = 165.0;

struct Ped {
    e: Entity,
    model: Entity,
    gait: Gait,
    phase: f64,
    lane: cc::Lane,
    detour:Vec<DVec2>,
    retry:f64,
    s: f64,
    speed: f64,
    scared: f64,
    pos: DVec2,
    prev: DVec2,
    yaw: f64,
}

impl Ped {
    fn new(city: &City, k: usize, count: usize, e: Entity, model: Entity) -> Self {
        // All paths double back. Keeping right gives the return leg its own lane.
        let n = city.walks.len();
        let walk = k % n;
        let lane = match city.walks[walk].as_slice() {
            // The two points of a crossing have no corner to offset. Give
            // each direction its own stripe or two walkers meet head-on.
            &[[x,z],[u,_]] => cc::Lane::new(&rect_ring(x,z-90.,u,z+90.),false,0.),
            line=>cc::Lane::new(line,false,PED_SPACE*0.55),
        };
        let people = (count - walk).div_ceil(n);
        let initial = lane.len * ((k / n) as f64 + 0.27) / people as f64;
        let s = (0..=(lane.len/20.).ceil() as usize).map(|i|initial+20.*i as f64).find(|&s|{
            let [x,z]=lane.at(s);
            footpaths::clear([x,city.road_y(x,z),z])
        }).unwrap_or(initial);
        let pos = DVec2::from(lane.at(s));
        let forward = DVec2::from(lane.at(s + 5.0)) - pos;
        let gait = gait(PEDS[k % PEDS.len()].0);
        Self { e, model, gait, detour:vec![], retry:0., phase: (k as f64 * 0.618).fract(), lane, s, speed: 110.0 + (k % 5) as f64 * 15.0, scared: 0.0, pos, prev: pos, yaw: forward.x.atan2(forward.y) }
    }
}

/// Step the crowd together so passing pedestrians share the correction. Keep avoidance
/// in world space across U-turns, then recover toward the sidewalk gradually.
fn walk_crowd(peds: &mut [Ped], city: &City, kart: V3, fares: &[V3], dt: f64) {
    let car = DVec2::new(kart[0], kart[2]);
    for p in &mut *peds {
        p.prev = p.pos;
        let y = city.road_y(p.pos.x, p.pos.y);
        let away = p.pos - car;
        let close = away.length() < 650.0 && (kart[1] - y).abs() < 300.0;
        p.scared = if close { 1.5 } else { (p.scared - dt).max(0.0) };
        let offset = p.pos - DVec2::from(p.lane.at(p.s));
        let stride=p.speed * if p.scared > 0.0 { 2.6 } else { 1.0 } * dt;
        p.retry=(p.retry-dt).max(0.);
        let [x,z]=p.lane.at(p.s+100.);
        if p.retry<=0. && (offset.length()>150. || !p.detour.is_empty() || !footpaths::clear([x,city.road_y(x,z),z])) {
            // Skip a blocked waypoint even when another walker occupies the
            // approach to it. Never keep retrying the same side of a doorway.
            if offset.length()>850. {
                let (_,_,s)=cc::nearest_on(&p.lane.pts,p.pos.to_array());
                p.s=s;
            }
            p.s+=if p.detour.is_empty(){320.}else{175.};
            p.detour=footpaths::space().detour(city,p.pos,DVec2::from(p.lane.at(p.s)));
            p.retry=2.5;
        }
        if let Some(&q)=p.detour.last(){
            let step=(q-p.pos).clamp_length_max(stride);
            p.pos+=step;
            if q.distance(p.pos)<1. {p.detour.pop();}
        }else{
            p.s+=stride;
            let want=DVec2::from(p.lane.at(p.s)) + offset * (-dt * 3.0).exp();
            p.pos+=(want-p.pos).clamp_length_max(stride*1.55);
        }
        if close {
            p.pos += away.normalize_or_zero() * (420.0 * dt);
        }
    }
    for _ in 0..5 {
        for i in 0..peds.len() {
            let (others, rest) = peds.split_at_mut(i);
            let p = &mut rest[0];
            for q in others {
                let d = p.pos - q.pos;
                let gap = PED_SPACE - d.length();
                if gap > 0.0 {
                    let push = d.try_normalize().unwrap_or(DVec2::X) * (gap * 0.5);
                    p.pos += push;
                    q.pos -= push;
                }
            }
            for f in fares {
                let d = p.pos - DVec2::new(f[0], f[2]);
                if d.length() < PED_SPACE && (city.road_y(p.pos.x, p.pos.y) - f[1]).abs() < 240.0 {
                    p.pos += d.try_normalize().unwrap_or(DVec2::X) * (PED_SPACE - d.length());
                }
            }
            p.pos=footpaths::space().slide(city,p.prev,p.pos);
        }
    }
    for p in peds {
        // Separation of a later walker can nudge an earlier one on the last pass.
        p.pos=footpaths::space().slide(city,p.prev,p.pos);
        let step = p.pos - p.prev;
        p.phase = (p.phase + step.length() / p.gait.stride).fract();
        if step.length() > 0.01 {
            let dy = (step.x.atan2(step.y) - p.yaw + PI).rem_euclid(TAU) - PI;
            p.yaw += dy * (1.0 - (-dt * 14.0).exp());
        }
    }
}

pub struct CityView {
    fair: festival::Fair,
    moving: streets::Moving,
    blades: Option<Entity>,
    blade_at: Vec3,
    cars: Vec<traffic::Vehicle>,
    peds: Vec<Ped>,
    pub walkers: Vec<V3>,
    t: f64,
}

impl CityView {
    pub fn spawn(host: &mut Host, city: &City, traffic: &cc::Traffic) -> CityView {
        let started = std::time::Instant::now();
        let tree_models = [Tree::Bubbly, Tree::Palm, Tree::Pine].map(|k| host.asset_root.exists(cc::tree_model(k).0));
        let model_ok: Vec<(&str, bool)> = ["actors/star/star_geo.glb", "actors/warp_pipe/warp_pipe_geo.glb", "actors/chain_chomp/chain_chomp_geo.glb", "actors/poundable_pole/wooden_post_geo.glb", "actors/door/castle_door_geo.glb"].iter().map(|p| (*p, host.asset_root.exists(p))).collect();
        let have_model = move |p: &str| model_ok.iter().any(|(m, ok)| *m == p && *ok);
        let mut g = Geo::new();
        build_ground(&mut g, city);
        build_apron(&mut g, city);
        build_roads(&mut g, city);
        build_buildings(&mut g, city);
        build_lamps(&mut g, city);
        build_rails(&mut g, city);
        build_ramps_pier_decks(&mut g, city);
        build_tunnel(&mut g, city);
        build_arches(&mut g, city);
        build_harbor_and_beach(&mut g, city);
        build_landmarks(&mut g, city, &have_model);
        festival::skyline(&mut g,city);
        build_signs(&mut g, city);
        let signs = streets::build(&mut g, city, traffic);
        build_fallback_trees(&mut g, city, tree_models);
        build_distance(&mut g);
        // One material per kind of surface.
        let mats: Vec<Handle<StandardMaterial>> = MATS.iter().map(|m| {
            let (tex, _, _, _) = m.look();
            // At grazing angles a single sample aliases as the chase camera moves.
            let image = tex.and_then(textures::texture_path).filter(|path| host.asset_root.exists(path)).map(|path| {
                use crate::button_marker::LoadWithSettings;
                use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
                host.assets.load_builder_with_settings(path.to_string(), |s: &mut ImageLoaderSettings| {
                    s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                        address_mode_u: ImageAddressMode::Repeat,
                        address_mode_v: ImageAddressMode::Repeat,
                        anisotropy_clamp: 8,
                        ..ImageSamplerDescriptor::linear()
                    });
                })
            });
            let base = match (tex, &image) {
                (Some(t), None) => textures::fallback(t, Color::WHITE),
                _ => Color::WHITE,
            };
            // Preserve untextured wayfinding and lamp light. All other surfaces have
            // an original tile if an older or incomplete import lacks the shared asset.
            let image=image.or_else(||(!matches!(m,Mat::Glow|Mat::Mark)).then(||host.assets.add(finishes::tile(*m))));
            let unlit = matches!(m, Mat::Glow | Mat::Mark | Mat::Sign);
            host.materials.add(StandardMaterial {
                base_color: base,
                base_color_texture: image,
                perceptual_roughness: if *m == Mat::Paint { 0.7 } else { 0.92 },
                unlit,
                emissive: if *m == Mat::Glow { LinearRgba::rgb(0.6, 0.55, 0.3) } else { LinearRgba::BLACK },
                ..default()
            })
        }).collect();
        let mut draws = 0;
        let mut tris = 0;
        for (k, mb) in g.parts.into_iter().enumerate() {
            if mb.idx.is_empty() {
                continue;
            }
            let mat = MATS[k / (CHUNKS * CHUNKS)];
            tris += mb.idx.len() / 3;
            draws += 1;
            let mesh = host.meshes.add(mb.mesh());
            let e = host.spawn((Mesh3d(mesh), MeshMaterial3d(mats[mat.index()].clone()), Transform::default()));
            if mat.flat() {
                host.commands.entity(e).insert(bevy::light::NotShadowCaster);
            }
        }
        // The windmill's sails turn.
        let mut blades = None;
        let mut blade_at = Vec3::ZERO;
        if let Some(l) = city.landmarks.iter().find(|l| l.kind == Kind::Windmill) {
            let hub = [l.at[0], city.terrain.at(l.at[0], l.at[1]) + 1650.0, l.at[1] + 430.0];
            let mut s = Geo::new();
            for k in 0..4 {
                let a = k as f64 * PI / 2.0;
                let (ux, uy) = (a.cos(), a.sin());
                let (vx, vy) = (-uy, ux);
                let p = |f: f64, w: f64| [ux * f + vx * w, uy * f + vy * w, 0.0];
                s.sheet(Mat::Paint, &[p(80.0, -20.0), p(1150.0, -20.0), p(1150.0, 20.0), p(80.0, 20.0)], [0.0, 0.0, 1.0], [0.45, 0.3, 0.2]);
                s.sheet(Mat::Paint, &[p(260.0, 20.0), p(1120.0, 20.0), p(1120.0, 230.0), p(260.0, 230.0)], [0.0, 0.0, 1.0], [0.97, 0.95, 0.9]);
            }
            s.prism(Mat::Paint, Some(Mat::Paint), &circle([0.0, 0.0], 90.0, 8), -60.0, 60.0, 1.0, [0.45, 0.3, 0.2]);
            let mesh = host.meshes.add(merge(s).mesh());
            blade_at = to_bevy(hub);
            blades = Some(host.spawn((Mesh3d(mesh), MeshMaterial3d(mats[Mat::Paint.index()].clone()), Transform::from_translation(blade_at))));
        }
        let cars = traffic::Vehicle::fleet(host, traffic, &mats[Mat::Paint.index()]);
        // Pedestrians.
        let body = host.meshes.add(Capsule3d::new(28.0 * SCALE, 60.0 * SCALE));
        let mut peds = vec![];
        let n = if city.walks.is_empty() { 0 } else { 40 };
        for k in 0..n {
            let (model, scale, color) = PEDS[k % PEDS.len()];
            let outer = host.spawn((Transform::default(), Visibility::Inherited));
            let inner = if host.asset_root.exists(model) {
                let e = crate::render::object_view::spawn_model(host.commands, host.assets, host.asset_root, model, true).insert(super::XpEntity).id();
                host.commands.entity(e).insert(Transform::from_scale(Vec3::splat(scale)));
                e
            } else {
                let m = host.lit(Color::srgb(color[0], color[1], color[2]));
                host.spawn((Mesh3d(body.clone()), MeshMaterial3d(m), Transform::from_xyz(0.0, 58.0 * SCALE, 0.0)))
            };
            host.commands.entity(outer).add_child(inner);
            peds.push(Ped::new(city, k, n, outer, inner));
        }
        if std::env::var_os("JUMPMAN_XP_LOG").is_some() {
            eprintln!("courier city: {draws} draws, {tris} triangles, {} buildings, {} trees, {} cars, {} pedestrians, built in {:?}", city.buildings.len(), city.trees.len(), traffic.cars.len(), peds.len(), started.elapsed());
        }
        CityView { fair:festival::Fair::spawn(host,city,traffic), moving: streets::Moving::new(host, signs, city), walkers: vec![], blades, blade_at, cars, peds, t: 0.0 }
    }

    pub fn street_events(&self,host:&mut Host,traffic:&cc::Traffic,event:Option<cc::StreetEvent>) {
        self.fair.sync(host,self.t as f32,traffic,event);
    }

    /// Place the moving parts for this frame: the cars where the traffic has them, the pedestrians (who scatter from
    /// the kart at `kart`), the windmill's sails.
    pub fn update(&mut self, host: &mut Host, city: &City, traffic: &cc::Traffic, kart: V3, fares: &[V3], dt: f64) {
        self.t += dt;
        self.moving.update(host, self.t as f32);
        if let Some(b) = self.blades {
            host.commands.entity(b).insert(Transform::from_translation(self.blade_at).with_rotation(Quat::from_rotation_z(-(self.t * 0.8) as f32)));
        }
        for (vehicle, car) in self.cars.iter().zip(&traffic.cars) {
            vehicle.sync(host, car);
        }
        let steps=(dt*30.).ceil().clamp(1.,8.) as usize;
        for _ in 0..steps { walk_crowd(&mut self.peds, city, kart, fares, dt.min(0.25)/steps as f64); }
        self.walkers.clear();
        for p in &self.peds {
            let (x, z) = (p.pos.x, p.pos.y);
            let pos = [x, city.road_y(x, z) + 4.0, z];
            self.walkers.push(pos);
            host.commands.entity(p.e).insert(Transform::from_translation(to_bevy(pos)).with_rotation(Quat::from_rotation_y(p.yaw as f32)));
            let gait = p.gait;
            let frame = gait.start + p.phase * (gait.end - gait.start);
            host.commands.entity(p.model).entry::<crate::render::object_view::AnimRig>().and_modify(move |mut rig| {
                rig.want = gait.clip;
                rig.seek = Some((frame / 30.0) as f32);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shop_signs_read_left_to_right_from_both_sides_of_the_road() {
        for z in [-1., 1.] {
            let mut g = Geo::new();
            g.face(Mat::Sign, &[[0., 0., 0.], [300., 0., 0.], [300., 100., 0.], [0., 100., 0.]], [0., 0., z], WHITE);
            let mb = &g.parts[Mat::Sign.index() * CHUNKS * CHUNKS];
            for (pos, [u, v]) in mb.pos.iter().zip(&mb.uv) {
                assert_eq!(*u == 1., (pos[0] > 0.) == (z > 0.));
                assert_eq!((4. * v).fract() < 0.5, pos[1] > 0.);
            }
        }
    }

    #[test]
    fn paint_tracks_the_terrain_across_the_terraces() {
        let city = cc::city();
        let mut geo = Geo::new();
        for z in (-11000..0).step_by(200) {
            let z = z as f64;
            let pts = [[-110.0, z + 35.0], [65.0, z - 70.0], [115.0, z + 30.0], [-60.0, z + 135.0]];
            pave(&mut geo, city, Mat::Mark, &pts, 12.0, WHITE);
        }
        let mut checked = 0;
        for mesh in &geo.parts {
            for tri in mesh.idx.chunks_exact(3) {
                let p = tri.iter().map(|&i| Vec3::from(mesh.pos[i as usize])).sum::<Vec3>() / (SCALE * 3.0);
                let gap = p.y as f64 - city.road_y(p.x as f64, p.z as f64);
                assert!((gap - 12.0).abs() < 0.01, "gap {gap} at {p}");
                checked += 1;
            }
        }
        assert!(checked > 110);
    }

    #[test]
    fn walkers_can_pass_and_turn_without_stacking() {
        let city = cc::city();
        for fps in [30, 60] {
            let mut peds: Vec<_> = (0..40).map(|i| Ped::new(city, i, 40, Entity::PLACEHOLDER, Entity::PLACEHOLDER)).collect();
            let start = peds[0].pos;
            let fare = [start.x, city.road_y(start.x, start.y), start.y];
            for frame in 0..fps * 30 {
                let car = [start.x + frame as f64 * 600.0 / fps as f64, fare[1], start.y + 80.0];
                walk_crowd(&mut peds, city, car, &[fare], 1.0 / fps as f64);
                for (i, p) in peds.iter().enumerate() {
                    assert!(footpaths::clear([p.pos.x, city.road_y(p.pos.x,p.pos.y), p.pos.y]), "walker {i} inside geometry on frame {frame} at {:?}",p.pos);
                    assert!(p.phase >= 0.0 && p.phase < 1.0 && p.yaw.is_finite());
                    assert!(p.pos.distance(start) > 145.0);
                    for q in &peds[..i] {
                        let d = p.pos.distance(q.pos);
                        assert!(d > 145.0, "walker {i}, frame {frame} at {fps} fps, gap {d}");
                    }
                }
            }
        }
    }

    #[test]
    fn walkers_dodge_without_entering_scenery_or_getting_stuck() {
        let city = cc::city();
        for fps in [30,60] {
        let mut peds: Vec<_> = (0..40).map(|i| Ped::new(city,i,40,Entity::PLACEHOLDER,Entity::PLACEHOLDER)).collect();
        let mut stuck = [0;40];
        let mut worst = [0;40];
        let mut gap = PED_SPACE;
        for tick in 0..fps*180 {
            let p = peds[tick/(4*fps)%40].pos;
            let kart = if tick%(4*fps)<4*fps/3 {[p.x+80.,city.road_y(p.x,p.y),p.y+45.]} else {[-19000.,-1000.,0.]};
            walk_crowd(&mut peds,city,kart,&[],1./fps as f64);
            for (i,p) in peds.iter().enumerate() {
                let pos=p.pos;
                assert!(footpaths::clear([pos.x,city.road_y(pos.x,pos.y),pos.y]),"walker {i} hit scenery at {pos:?}");
                if p.prev.distance(pos)<0.1 {stuck[i]+=1;}else{stuck[i]=0;}
                worst[i]=worst[i].max(stuck[i]);
                for q in &peds[..i] {gap=gap.min(pos.distance(q.pos));}
            }
        }
        assert!(worst.iter().all(|&n|n<4*fps));
        assert!(gap>140.);
        }
    }
}
