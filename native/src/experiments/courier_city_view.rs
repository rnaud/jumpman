//! How Breezeport looks (`game::courier_city` is the layout and collision): chunky low-poly meshes built in code from
//! the same layout, skinned with SM64 textures from the player's own import (asphalt, paving, windowed brick, roof
//! tiles, planks...) and flat colours without it; the landmarks; the ambient cars; the pedestrians (SM64 characters
//! from the import, simple figures without it) who scatter from the kart; the windmill's sails.
//!
//! Static geometry is merged per material and per map chunk (a 3 x 3 grid) so the whole town is a few dozen draws that
//! the camera's frustum culls chunk by chunk; vertex colours tint one textured material for every building.
use super::textures;
use super::Host;
use crate::game::courier_city::{self as cc, Block, City, Kind, Roof, Tree, Use, CURB, G, PIER_Y, X0, X1, Z0, Z1};
use crate::render::{to_bevy, SCALE};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f64::consts::{PI, TAU};

type V3 = [f64; 3];

/// The materials of the town. Each is one SM64 texture (or none) tinted per vertex.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mat {
    Road,
    Walk,
    Plaza,
    Grass,
    Path,
    Sand,
    Seabed,
    Rock,
    Curb,
    WinBrick,
    RedBrick,
    WhiteBrick,
    Sandstone,
    StoneBrick,
    Roof,
    RoofFlat,
    Wood,
    Flowers,
    /// Plain lit colour.
    Paint,
    /// Unlit glowing colour (lamps, the lighthouse lantern).
    Glow,
    /// Unlit road paint.
    Mark,
}

const MATS: [Mat; 21] = [Mat::Road, Mat::Walk, Mat::Plaza, Mat::Grass, Mat::Path, Mat::Sand, Mat::Seabed, Mat::Rock, Mat::Curb, Mat::WinBrick, Mat::RedBrick, Mat::WhiteBrick, Mat::Sandstone, Mat::StoneBrick, Mat::Roof, Mat::RoofFlat, Mat::Wood, Mat::Flowers, Mat::Paint, Mat::Glow, Mat::Mark];

impl Mat {
    /// (texture name, world units per repeat across, per repeat up, tint).
    fn look(self) -> (Option<&'static str>, f64, f64, [f32; 3]) {
        match self {
            Mat::Road => (Some("asphalt"), 520.0, 520.0, [0.62, 0.62, 0.68]),
            Mat::Walk => (Some("slabs"), 200.0, 200.0, [1.0, 1.0, 1.0]),
            Mat::Plaza => (Some("hexPave"), 260.0, 260.0, [1.0, 0.97, 0.92]),
            Mat::Grass => (Some("grassTop"), 420.0, 420.0, [1.0, 1.0, 1.0]),
            Mat::Path => (Some("flagstone"), 300.0, 300.0, [1.0, 1.0, 1.0]),
            Mat::Sand => (Some("sand"), 500.0, 500.0, [1.0, 1.0, 1.0]),
            Mat::Seabed => (Some("sand"), 900.0, 900.0, [0.55, 0.65, 0.7]),
            Mat::Rock => (Some("stone"), 400.0, 400.0, [1.0, 1.0, 1.0]),
            Mat::Curb => (Some("whiteStone"), 160.0, 160.0, [0.9, 0.9, 0.9]),
            Mat::WinBrick => (Some("windowBrick"), 280.0, 300.0, [1.0, 1.0, 1.0]),
            Mat::RedBrick => (Some("redBrick"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::WhiteBrick => (Some("whiteBrick"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::Sandstone => (Some("sandstone"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::StoneBrick => (Some("stoneBrick"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::Roof => (Some("roofTiles"), 260.0, 260.0, [1.0, 1.0, 1.0]),
            Mat::RoofFlat => (Some("slabs"), 300.0, 300.0, [0.75, 0.75, 0.78]),
            Mat::Wood => (Some("woodDeck"), 260.0, 260.0, [1.0, 1.0, 1.0]),
            Mat::Flowers => (Some("flowers"), 320.0, 320.0, [1.0, 1.0, 1.0]),
            Mat::Paint | Mat::Glow | Mat::Mark => (None, 100.0, 100.0, [1.0, 1.0, 1.0]),
        }
    }
    fn index(self) -> usize {
        MATS.iter().position(|m| *m == self).unwrap_or(0)
    }
    /// Ground-hugging surfaces neither cast shadows nor need to.
    fn flat(self) -> bool {
        matches!(self, Mat::Road | Mat::Walk | Mat::Plaza | Mat::Grass | Mat::Path | Mat::Sand | Mat::Seabed | Mat::Rock | Mat::Curb | Mat::Flowers | Mat::Mark)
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
        if n[0] * facing[0] + n[1] * facing[1] + n[2] * facing[2] < 0.0 {
            pts.reverse();
            n = [-n[0], -n[1], -n[2]];
        }
        let (_, tu, tv, tint) = mat.look();
        let c = [color[0] * tint[0], color[1] * tint[1], color[2] * tint[2], 1.0];
        let n_cnt = pts.len() as f64;
        let mid = [pts.iter().map(|p| p[0]).sum::<f64>() / n_cnt, 0.0, pts.iter().map(|p| p[2]).sum::<f64>() / n_cnt];
        let b = &mut self.parts[mat.index() * CHUNKS * CHUNKS + chunk_of(mid[0], mid[2])];
        let base = b.pos.len() as u32;
        let flat = n[1].abs() > 0.6;
        // Upright faces: u runs along the face's horizontal direction.
        let along = norm([-n[2], 0.0, n[0]]);
        for p in &pts {
            let uv = if flat { [(p[0] / tu) as f32, (p[2] / tu) as f32] } else { [((p[0] * along[0] + p[2] * along[2]) / tu) as f32, (-p[1] / tv) as f32] };
            b.pos.push(to_bevy(*p).to_array());
            b.nor.push([n[0] as f32, n[1] as f32, n[2] as f32]);
            b.uv.push(uv);
            b.col.push(c);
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

// ---------------------------------------------------------------------------------------------
// The static town
// ---------------------------------------------------------------------------------------------

/// What the ground is at a road-level square.
fn ground_mat(x: f64, z: f64, h: f64) -> Mat {
    let inside = x > cc::WALL_W - 300.0 && x < cc::WALL_E + 300.0 && z > cc::WALL_N - 300.0;
    if z > cc::SHORE {
        let dx = (x - cc::ISLAND[0]).abs();
        let r = (x - cc::ISLAND[0]).hypot(z - cc::ISLAND[1]);
        if r < cc::ISLAND_R + 100.0 {
            return if r < cc::ISLAND_R - 200.0 { Mat::Grass } else { Mat::Rock };
        }
        if dx < 400.0 && z < cc::ISLAND[1] {
            return Mat::Path;
        }
        if dx < 760.0 && z < cc::ISLAND[1] && h > -300.0 {
            return Mat::Rock;
        }
        return if h > cc::SEA_LEVEL - 60.0 { Mat::Sand } else { Mat::Seabed };
    }
    if !inside {
        return Mat::Grass;
    }
    Mat::Road
}

/// What a raised block's surface is at `(x, z)`.
fn block_mat(b: &Block, x: f64, z: f64) -> Mat {
    let c = b.rect.center();
    match b.kind {
        Use::Buildings | Use::Strip => Mat::Walk,
        Use::Plaza => Mat::Plaza,
        Use::Park => {
            if (x - c[0]).abs() < 400.0 || (z - c[1]).abs() < 400.0 {
                Mat::Path
            } else {
                Mat::Grass
            }
        }
        Use::Woods => {
            let track = c[1] + 500.0 * ((x - c[0]) / 900.0).sin();
            if (z - track).abs() < 300.0 {
                Mat::Path
            } else {
                Mat::Grass
            }
        }
        Use::Field => {
            let k = ((x / 800.0).floor() + (z / 800.0).floor()) as i64;
            if k.rem_euclid(3) == 0 {
                Mat::Flowers
            } else {
                Mat::Grass
            }
        }
    }
}

fn build_ground(g: &mut Geo, city: &City) {
    let t = &city.terrain;
    for j in 0..t.nz - 1 {
        for i in 0..t.nx - 1 {
            let (x, z) = (X0 + i as f64 * G, Z0 + j as f64 * G);
            let (cx, cz) = (x + G / 2.0, z + G / 2.0);
            let (lift, mat, tint) = match city.plinth_at(cx, cz) {
                Some(b) => (CURB, block_mat(b, cx, cz), WHITE),
                None => {
                    let m = ground_mat(cx, cz, t.at(cx, cz));
                    // The hills beyond the walls are a darker green.
                    let tint = if m == Mat::Grass && city.plinth_at(cx, cz).is_none() && (cx < cc::WALL_W || cx > cc::WALL_E || cz < cc::WALL_N) { [0.72, 0.85, 0.65] } else { WHITE };
                    (0.0, m, tint)
                }
            };
            let p = |i: usize, j: usize| [X0 + i as f64 * G, t.grid(i, j) + lift, Z0 + j as f64 * G];
            let (a, b, c, d) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
            g.face(mat, &[a, b, c], [0.0, 1.0, 0.0], tint);
            g.face(mat, &[a, c, d], [0.0, 1.0, 0.0], tint);
        }
    }
    // Curbs: the raised blocks' edges, square by square.
    for b in &city.blocks {
        let r = b.rect;
        let edges = [([r.x0, r.z0], [r.x1, r.z0], [0.0, 0.0, -1.0]), ([r.x1, r.z0], [r.x1, r.z1], [1.0, 0.0, 0.0]), ([r.x1, r.z1], [r.x0, r.z1], [0.0, 0.0, 1.0]), ([r.x0, r.z1], [r.x0, r.z0], [-1.0, 0.0, 0.0])];
        for (a, e, n) in edges {
            let len = (e[0] - a[0]).hypot(e[1] - a[1]);
            let steps = (len / G).round().max(1.0) as usize;
            for s in 0..steps {
                let (f0, f1) = (s as f64 / steps as f64, (s + 1) as f64 / steps as f64);
                let p0 = [a[0] + (e[0] - a[0]) * f0, a[1] + (e[1] - a[1]) * f0];
                let p1 = [a[0] + (e[0] - a[0]) * f1, a[1] + (e[1] - a[1]) * f1];
                let (h0, h1) = (t.at(p0[0], p0[1]), t.at(p1[0], p1[1]));
                g.face(Mat::Curb, &[[p0[0], h0 - 30.0, p0[1]], [p1[0], h1 - 30.0, p1[1]], [p1[0], h1 + CURB, p1[1]], [p0[0], h0 + CURB, p0[1]]], n, WHITE);
            }
        }
    }
}

fn build_markings(g: &mut Geo, city: &City) {
    let t = &city.terrain;
    let on_road = |x: f64, z: f64| city.plinth_at(x, z).is_none() && x > cc::WALL_W && x < cc::WALL_E && z > cc::WALL_N && z < 10000.0;
    let dash = |g: &mut Geo, p: [f64; 2], along: [f64; 2], len: f64, w: f64, color: [f32; 3]| {
        let (ax, az) = (along[0] * len / 2.0, along[1] * len / 2.0);
        let (sx, sz) = (-along[1] * w / 2.0, along[0] * w / 2.0);
        let corners = [[p[0] - ax - sx, p[1] - az - sz], [p[0] + ax - sx, p[1] + az - sz], [p[0] + ax + sx, p[1] + az + sz], [p[0] - ax + sx, p[1] - az + sz]];
        let pts: Vec<V3> = corners.iter().map(|c| [c[0], t.at(c[0], c[1]) + 4.0, c[1]]).collect();
        g.face(Mat::Mark, &pts, [0.0, 1.0, 0.0], color);
    };
    let yellow = [1.0, 0.82, 0.25];
    let white = [0.95, 0.95, 0.92];
    // Centre lines: boulevards get a double yellow line, other streets white dashes.
    for (k, (x, w)) in cc::AVENUES.iter().enumerate() {
        let wide = *w > 1300.0;
        let mut z = cc::WALL_N + 100.0;
        while z < 10000.0 {
            if on_road(*x, z) && !cc::STREETS.iter().any(|(sz, sw)| (z - sz).abs() < sw / 2.0 + 60.0) && !city.ramps.iter().any(|r| (r.at[0] - x).abs() < 400.0 && (r.at[1] - z).abs() < 800.0) {
                if wide {
                    dash(g, [x - 30.0, z], [0.0, 1.0], 200.0, 22.0, yellow);
                    dash(g, [x + 30.0, z], [0.0, 1.0], 200.0, 22.0, yellow);
                } else if ((z / 200.0).round() as i64).rem_euclid(3) == 0 {
                    dash(g, [*x, z], [0.0, 1.0], 260.0, 26.0, white);
                }
            }
            z += 200.0;
        }
        let _ = k;
    }
    for (z, w) in cc::STREETS.iter() {
        let wide = *w > 1300.0;
        let mut x = cc::WALL_W + 100.0;
        while x < cc::WALL_E {
            if on_road(x, *z) && !cc::AVENUES.iter().any(|(ax, aw)| (x - ax).abs() < aw / 2.0 + 60.0) && !city.ramps.iter().any(|r| (r.at[0] - x).abs() < 800.0 && (r.at[1] - z).abs() < 400.0) {
                if wide {
                    dash(g, [x, z - 30.0], [1.0, 0.0], 200.0, 22.0, yellow);
                    dash(g, [x, z + 30.0], [1.0, 0.0], 200.0, 22.0, yellow);
                } else if ((x / 200.0).round() as i64).rem_euclid(3) == 0 {
                    dash(g, [x, *z], [1.0, 0.0], 260.0, 26.0, white);
                }
            }
            x += 200.0;
        }
    }
    // Zebra crossings on every approach to a crossing.
    for (ax, aw) in cc::AVENUES {
        for (sz, sw) in cc::STREETS {
            for (dir, sign) in [([0.0, 1.0], -1.0), ([0.0, 1.0], 1.0), ([1.0, 0.0], -1.0), ([1.0, 0.0], 1.0)] {
                // Along the avenue (dir z) the crossing lies just outside the street; along the street, outside the avenue.
                let (cx, cz, across) = if dir[1] > 0.5 { (ax, sz + sign * (sw / 2.0 + 140.0), aw) } else { (ax + sign * (aw / 2.0 + 140.0), sz, sw) };
                if !on_road(cx, cz) {
                    continue;
                }
                let n = ((across - 200.0) / 160.0) as i32;
                for s in 0..n {
                    let off = -across / 2.0 + 140.0 + s as f64 * 160.0;
                    let p = if dir[1] > 0.5 { [cx + off, cz] } else { [cx, cz + off] };
                    dash(g, p, dir, 180.0, 80.0, white);
                }
            }
        }
    }
}

fn build_buildings(g: &mut Geo, city: &City) {
    for b in &city.buildings {
        let mat = match b.style {
            0 => Mat::WinBrick,
            1 => Mat::RedBrick,
            2 => Mat::WhiteBrick,
            _ => Mat::Sandstone,
        };
        let r = b.rect;
        let (x0, z0, x1, z1) = (r.x0, r.z0, r.x1, r.z1);
        g.prism(mat, None, &rect_ring(x0, z0, x1, z1), b.base, b.top, 1.0, b.tint);
        let ground = city.terrain.range(&r).0 + CURB;
        match b.roof {
            Roof::Flat => {
                g.face(Mat::RoofFlat, &[[x0, b.top, z0], [x1, b.top, z0], [x1, b.top, z1], [x0, b.top, z1]], [0.0, 1.0, 0.0], WHITE);
                // A parapet round the roof.
                let p = 40.0;
                let c = [b.tint[0] * 0.85, b.tint[1] * 0.85, b.tint[2] * 0.85];
                for (lo, hi) in [([x0, b.top, z0], [x1, b.top + 70.0, z0 + p]), ([x0, b.top, z1 - p], [x1, b.top + 70.0, z1]), ([x0, b.top, z0], [x0 + p, b.top + 70.0, z1]), ([x1 - p, b.top, z0], [x1, b.top + 70.0, z1])] {
                    g.cuboid(Mat::Paint, lo, hi, c);
                }
                // A water tank or a roof hut on the bigger roofs.
                if r.w() > 900.0 && r.d() > 900.0 {
                    let c = r.center();
                    g.prism(Mat::Wood, Some(Mat::Wood), &circle([c[0] + 150.0, c[1] - 100.0], 130.0, 8), b.top, b.top + 260.0, 1.0, WHITE);
                    g.cone(Mat::Roof, &circle([c[0] + 150.0, c[1] - 100.0], 150.0, 8), b.top + 260.0, [c[0] + 150.0, b.top + 360.0, c[1] - 100.0], [0.7, 0.7, 0.75]);
                }
            }
            Roof::Gable(along_x) => {
                let ridge = r.w().min(r.d()) * 0.38;
                let y = b.top;
                if along_x {
                    let zm = (z0 + z1) / 2.0;
                    g.face(Mat::Roof, &[[x0 - 30.0, y, z0 - 40.0], [x1 + 30.0, y, z0 - 40.0], [x1 + 30.0, y + ridge, zm], [x0 - 30.0, y + ridge, zm]], [0.0, 1.0, -1.0], WHITE);
                    g.face(Mat::Roof, &[[x0 - 30.0, y, z1 + 40.0], [x1 + 30.0, y, z1 + 40.0], [x1 + 30.0, y + ridge, zm], [x0 - 30.0, y + ridge, zm]], [0.0, 1.0, 1.0], WHITE);
                    g.face(mat, &[[x0, y, z0], [x0, y, z1], [x0, y + ridge, zm]], [-1.0, 0.0, 0.0], b.tint);
                    g.face(mat, &[[x1, y, z0], [x1, y, z1], [x1, y + ridge, zm]], [1.0, 0.0, 0.0], b.tint);
                } else {
                    let xm = (x0 + x1) / 2.0;
                    g.face(Mat::Roof, &[[x0 - 40.0, y, z0 - 30.0], [x0 - 40.0, y, z1 + 30.0], [xm, y + ridge, z1 + 30.0], [xm, y + ridge, z0 - 30.0]], [-1.0, 1.0, 0.0], WHITE);
                    g.face(Mat::Roof, &[[x1 + 40.0, y, z0 - 30.0], [x1 + 40.0, y, z1 + 30.0], [xm, y + ridge, z1 + 30.0], [xm, y + ridge, z0 - 30.0]], [1.0, 1.0, 0.0], WHITE);
                    g.face(mat, &[[x0, y, z0], [x1, y, z0], [xm, y + ridge, z0]], [0.0, 0.0, -1.0], b.tint);
                    g.face(mat, &[[x0, y, z1], [x1, y, z1], [xm, y + ridge, z1]], [0.0, 0.0, 1.0], b.tint);
                }
            }
        }
        // A shop front: a door and a striped awning over the sidewalk.
        if let Some(side) = b.awning {
            let (a, e, out): ([f64; 2], [f64; 2], [f64; 2]) = match side {
                0 => ([x0, z0], [x1, z0], [0.0, -1.0]),
                1 => ([x1, z0], [x1, z1], [1.0, 0.0]),
                2 => ([x1, z1], [x0, z1], [0.0, 1.0]),
                _ => ([x0, z1], [x0, z0], [-1.0, 0.0]),
            };
            let len = (e[0] - a[0]).hypot(e[1] - a[1]);
            let dir = [(e[0] - a[0]) / len, (e[1] - a[1]) / len];
            let (y_hi, y_lo, reach) = (ground + 360.0, ground + 270.0, 260.0);
            let stripes = ((len - 160.0) / 110.0).max(1.0) as usize;
            for s in 0..stripes {
                let (f0, f1) = (80.0 + s as f64 * 110.0, 80.0 + (s + 1) as f64 * 110.0);
                let p = |f: f64, o: f64, y: f64| [a[0] + dir[0] * f + out[0] * o, y, a[1] + dir[1] * f + out[1] * o];
                let c = if s % 2 == 0 { b.awning_color } else { [0.97, 0.95, 0.9] };
                g.sheet(Mat::Paint, &[p(f0, 4.0, y_hi), p(f1, 4.0, y_hi), p(f1, reach, y_lo), p(f0, reach, y_lo)], [out[0], 1.0, out[1]], c);
            }
            let m = len / 2.0;
            let p = |f: f64, y: f64| [a[0] + dir[0] * f + out[0] * 3.0, y, a[1] + dir[1] * f + out[1] * 3.0];
            g.face(Mat::Paint, &[p(m - 70.0, ground), p(m + 70.0, ground), p(m + 70.0, ground + 230.0), p(m - 70.0, ground + 230.0)], [out[0], 0.0, out[1]], [0.35, 0.22, 0.14]);
            for (a0, a1) in [(m - 330.0, m - 130.0), (m + 130.0, m + 330.0)] {
                g.face(Mat::Paint, &[p(a0 - 15.0, ground + 45.0), p(a1 + 15.0, ground + 45.0), p(a1 + 15.0, ground + 235.0), p(a0 - 15.0, ground + 235.0)], [out[0], 0.0, out[1]], [0.95, 0.93, 0.88]);
                let q = |f: f64, y: f64| [a[0] + dir[0] * f + out[0] * 5.0, y, a[1] + dir[1] * f + out[1] * 5.0];
                g.face(Mat::Paint, &[q(a0, ground + 60.0), q(a1, ground + 60.0), q(a1, ground + 220.0), q(a0, ground + 220.0)], [out[0], 0.0, out[1]], [0.32, 0.48, 0.62]);
            }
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

fn build_walls(g: &mut Geo, city: &City) {
    for w in &city.walls {
        let (dx, dz) = (w.b[0] - w.a[0], w.b[1] - w.a[1]);
        let len = dx.hypot(dz);
        let (ux, uz) = (dx / len, dz / len);
        let (nx, nz) = (-uz * 100.0, ux * 100.0);
        // In pieces so the top follows the ground under it.
        let steps = (len / 800.0).ceil() as usize;
        for s in 0..steps {
            let (f0, f1) = (s as f64 / steps as f64 * len, (s + 1) as f64 / steps as f64 * len);
            let a = [w.a[0] + ux * f0, w.a[1] + uz * f0];
            let b = [w.a[0] + ux * f1, w.a[1] + uz * f1];
            let h = city.terrain.at(a[0], a[1]).max(city.terrain.at(b[0], b[1])).max(cc::SEA_LEVEL);
            let top = h + 560.0;
            let ring = vec![[a[0] + nx, a[1] + nz], [b[0] + nx, b[1] + nz], [b[0] - nx, b[1] - nz], [a[0] - nx, a[1] - nz]];
            g.prism(Mat::StoneBrick, Some(Mat::StoneBrick), &ring, h - 600.0, top, 1.0, [0.95, 0.92, 0.85]);
            // Battlements.
            let m = (f0 + f1) / 2.0;
            for o in [-200.0, 200.0] {
                let c = [w.a[0] + ux * (m + o), w.a[1] + uz * (m + o)];
                g.prism(Mat::StoneBrick, Some(Mat::StoneBrick), &[[c[0] - 90.0, c[1] - 90.0], [c[0] + 90.0, c[1] - 90.0], [c[0] + 90.0, c[1] + 90.0], [c[0] - 90.0, c[1] + 90.0]], top, top + 140.0, 1.0, [0.95, 0.92, 0.85]);
            }
        }
    }
}

fn build_ramps_and_pier(g: &mut Geo, city: &City) {
    for r in &city.ramps {
        let (lo_l, lo_r, top_l, top_r, back_l, back_r) = cc::ramp_corners(r);
        // Chevrons up the slope.
        let n = 6;
        for s in 0..n {
            let (f0, f1) = (s as f64 / n as f64, (s + 1) as f64 / n as f64);
            let lerp = |a: V3, b: V3, f: f64| [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f + 2.0, a[2] + (b[2] - a[2]) * f];
            let c = if s % 2 == 0 { [1.0, 0.82, 0.15] } else { [0.9, 0.2, 0.15] };
            g.face(Mat::Paint, &[lerp(lo_l, top_l, f0), lerp(lo_r, top_r, f0), lerp(lo_r, top_r, f1), lerp(lo_l, top_l, f1)], [0.0, 1.0, 0.0], c);
        }
        g.face(Mat::Paint, &[top_l, top_r, back_r, back_l], [r.dir[0], 0.0, r.dir[1]], [0.3, 0.3, 0.35]);
        g.face(Mat::Paint, &[lo_l, top_l, back_l], [-r.dir[1], 0.0, r.dir[0]], [0.3, 0.3, 0.35]);
        g.face(Mat::Paint, &[lo_r, top_r, back_r], [r.dir[1], 0.0, -r.dir[0]], [0.3, 0.3, 0.35]);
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
    for w in &city.rails {
        let (dx, dz) = (w.b[0] - w.a[0], w.b[1] - w.a[1]);
        let len = dx.hypot(dz);
        let (ux, uz) = (dx / len, dz / len);
        let (nx, nz) = (-uz * 20.0, ux * 20.0);
        let ring = vec![[w.a[0] + nx, w.a[1] + nz], [w.b[0] + nx, w.b[1] + nz], [w.b[0] - nx, w.b[1] - nz], [w.a[0] - nx, w.a[1] - nz]];
        g.prism(Mat::Paint, Some(Mat::Paint), &ring, w.y1 - 30.0, w.y1, 1.0, [0.95, 0.95, 0.95]);
        let mut f = 0.0;
        while f <= len {
            let c = [w.a[0] + ux * f, w.a[1] + uz * f];
            g.cuboid(Mat::Paint, [c[0] - 20.0, PIER_Y, c[1] - 20.0], [c[0] + 20.0, w.y1, c[1] + 20.0], [0.95, 0.95, 0.95]);
            f += 300.0;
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

fn build_landmarks(g: &mut Geo, city: &City, have: &dyn Fn(&str) -> bool) {
    for l in &city.landmarks {
        let a = l.at;
        let gy = city.terrain.at(a[0], a[1]) + CURB;
        match l.kind {
            Kind::Lighthouse => {
                let gy = city.terrain.at(a[0], a[1]);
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
                // The rocky island's edge.
                for k in 0..10 {
                    let t = k as f64 / 10.0 * TAU;
                    let c = [cc::ISLAND[0] + 1050.0 * t.cos(), cc::ISLAND[1] + 1050.0 * t.sin()];
                    if c[1] < cc::ISLAND[1] - 700.0 && (c[0] - cc::ISLAND[0]).abs() < 500.0 {
                        continue;
                    }
                    g.cone(Mat::Rock, &circle(c, 260.0, 6), cc::SEA_LEVEL - 150.0, [c[0], 220.0, c[1]], [0.85, 0.85, 0.85]);
                }
            }
            Kind::Clocktower => {
                let s = 380.0;
                g.prism(Mat::Sandstone, None, &rect_ring(a[0] - s, a[1] - s, a[0] + s, a[1] + s), gy - 60.0, gy + 2900.0, 1.0, [1.0, 0.95, 0.85]);
                g.prism(Mat::WhiteBrick, Some(Mat::Paint), &rect_ring(a[0] - s - 40.0, a[1] - s - 40.0, a[0] + s + 40.0, a[1] + s + 40.0), gy + 2900.0, gy + 3500.0, 1.0, WHITE);
                // Clock faces on all four sides, showing ten past ten.
                for (n, u) in [([0.0, -1.0], [1.0, 0.0]), ([0.0, 1.0], [-1.0, 0.0]), ([1.0, 0.0], [0.0, 1.0]), ([-1.0, 0.0], [0.0, -1.0])] {
                    let c = [a[0] + n[0] * (s + 46.0), gy + 3200.0, a[1] + n[1] * (s + 46.0)];
                    let face: Vec<V3> = (0..16).map(|k| {
                        let t = k as f64 / 16.0 * TAU;
                        [c[0] + u[0] * 230.0 * t.cos(), c[1] + 230.0 * t.sin(), c[2] + u[1] * 230.0 * t.cos()]
                    }).collect();
                    g.face(Mat::Glow, &face, [n[0], 0.0, n[1]], [1.0, 0.97, 0.85]);
                    for (ang, len, w) in [(PI * 0.5 - PI / 3.0 * 2.0 + PI, 140.0, 22.0), (PI * 0.5 - PI / 3.0, 200.0, 14.0)] {
                        let (dx, dy) = (ang.cos(), ang.sin());
                        let o = 4.0;
                        let p = |f: f64, side: f64| [c[0] + n[0] * o + u[0] * (dx * f - dy * side), c[1] + dy * f + dx * side, c[2] + n[1] * o + u[1] * (dx * f - dy * side)];
                        g.face(Mat::Paint, &[p(0.0, -w), p(len, -w), p(len, w), p(0.0, w)], [n[0], 0.0, n[1]], [0.1, 0.1, 0.12]);
                    }
                }
                g.cone(Mat::Roof, &rect_ring(a[0] - s - 80.0, a[1] - s - 80.0, a[0] + s + 80.0, a[1] + s + 80.0), gy + 3500.0, [a[0], gy + 4300.0, a[1]], [0.55, 0.85, 0.6]);
                if !have("actors/star/star_geo.glb") {
                    g.prism(Mat::Glow, None, &circle(a, 90.0, 5), gy + 4300.0, gy + 4500.0, 0.2, [1.0, 0.85, 0.2]);
                }
            }
            Kind::Market => {
                for (r, top) in &city.stalls {
                    let lo = city.terrain.range(r).0;
                    g.cuboid2(Mat::Wood, Mat::Wood, [r.x0, lo, r.z0], [r.x1, top - 160.0, r.z1], WHITE);
                    for (dx, dz) in [(r.x0 + 20.0, r.z0 + 20.0), (r.x1 - 20.0, r.z0 + 20.0), (r.x0 + 20.0, r.z1 - 20.0), (r.x1 - 20.0, r.z1 - 20.0)] {
                        g.cuboid(Mat::Wood, [dx - 15.0, top - 160.0, dz - 15.0], [dx + 15.0, *top, dz + 15.0], [0.8, 0.7, 0.6]);
                    }
                    // A striped canopy.
                    let n = 5;
                    for s in 0..n {
                        let (x0, x1) = (r.x0 - 40.0 + (r.w() + 80.0) * s as f64 / n as f64, r.x0 - 40.0 + (r.w() + 80.0) * (s + 1) as f64 / n as f64);
                        let c = if s % 2 == 0 { [0.95, 0.3, 0.25] } else { [1.0, 0.97, 0.9] };
                        let zm = (r.z0 + r.z1) / 2.0;
                        g.sheet(Mat::Paint, &[[x0, *top, r.z0 - 60.0], [x1, *top, r.z0 - 60.0], [x1, top + 120.0, zm], [x0, top + 120.0, zm]], [0.0, 1.0, -1.0], c);
                        g.sheet(Mat::Paint, &[[x0, *top, r.z1 + 60.0], [x1, *top, r.z1 + 60.0], [x1, top + 120.0, zm], [x0, top + 120.0, zm]], [0.0, 1.0, 1.0], c);
                    }
                    // Fruit on the counter.
                    let cy = top - 160.0;
                    for k in 0..3 {
                        let x = r.x0 + 90.0 + k as f64 * 150.0;
                        let c = [[1.0, 0.55, 0.1], [0.95, 0.2, 0.2], [0.5, 0.85, 0.2]][k];
                        g.cuboid(Mat::Paint, [x - 50.0, cy, r.z0 + 50.0], [x + 50.0, cy + 50.0, r.z1 - 50.0], c);
                    }
                }
                // A banner arch over the market's sea-side entrance.
                let z = 8300.0;
                let y = city.terrain.at(2000.0, z) + CURB;
                for x in [700.0, 3300.0] {
                    g.cuboid(Mat::Wood, [x - 40.0, y, z - 40.0], [x + 40.0, y + 700.0, z + 40.0], WHITE);
                }
                g.sheet(Mat::Paint, &[[700.0, y + 560.0, z], [3300.0, y + 560.0, z], [3300.0, y + 700.0, z], [700.0, y + 700.0, z]], [0.0, 0.0, 1.0], [1.0, 0.6, 0.2]);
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
                // The open slit and the telescope poking out of it.
                g.sheet(Mat::Paint, &[[a[0] - 90.0, gy + 1150.0, a[1] + 640.0], [a[0] + 90.0, gy + 1150.0, a[1] + 640.0], [a[0] + 90.0, gy + 1560.0, a[1] + 300.0], [a[0] - 90.0, gy + 1560.0, a[1] + 300.0]], [0.0, 0.6, 1.0], [0.1, 0.12, 0.2]);
                let tube: Vec<V3> = vec![[a[0] - 60.0, gy + 1350.0, a[1] + 420.0], [a[0] + 60.0, gy + 1350.0, a[1] + 420.0], [a[0] + 60.0, gy + 1600.0, a[1] + 800.0], [a[0] - 60.0, gy + 1600.0, a[1] + 800.0]];
                g.sheet(Mat::Paint, &tube, [0.0, 1.0, -0.6], [0.85, 0.75, 0.3]);
            }
            Kind::Station => {
                let hall = [5200.0, -8200.0, 7600.0, -7400.0];
                let lo = city.terrain.range(&cc::Rect::new(hall[0], hall[1], hall[2], hall[3])).0;
                let top = city.terrain.range(&cc::Rect::new(hall[0], hall[1], hall[2], hall[3])).1 + CURB + 1000.0;
                g.prism(Mat::RedBrick, None, &rect_ring(hall[0], hall[1], hall[2], hall[3]), lo, top, 1.0, WHITE);
                let zm = (hall[1] + hall[3]) / 2.0;
                g.face(Mat::Roof, &[[hall[0] - 60.0, top, hall[1] - 60.0], [hall[2] + 60.0, top, hall[1] - 60.0], [hall[2] + 60.0, top + 380.0, zm], [hall[0] - 60.0, top + 380.0, zm]], [0.0, 1.0, -1.0], [0.6, 0.8, 0.6]);
                g.face(Mat::Roof, &[[hall[0] - 60.0, top, hall[3] + 60.0], [hall[2] + 60.0, top, hall[3] + 60.0], [hall[2] + 60.0, top + 380.0, zm], [hall[0] - 60.0, top + 380.0, zm]], [0.0, 1.0, 1.0], [0.6, 0.8, 0.6]);
                g.face(Mat::RedBrick, &[[hall[0], top, hall[1]], [hall[0], top, hall[3]], [hall[0], top + 380.0, zm]], [-1.0, 0.0, 0.0], WHITE);
                g.face(Mat::RedBrick, &[[hall[2], top, hall[1]], [hall[2], top, hall[3]], [hall[2], top + 380.0, zm]], [1.0, 0.0, 0.0], WHITE);
                // A clock over the doors and a canopy along the front.
                let fy = city.terrain.at(6400.0, -7400.0) + CURB;
                let face: Vec<V3> = (0..14).map(|k| {
                    let t = k as f64 / 14.0 * TAU;
                    [6400.0 + 160.0 * t.cos(), fy + 760.0 + 160.0 * t.sin(), -7396.0]
                }).collect();
                g.face(Mat::Glow, &face, [0.0, 0.0, 1.0], [1.0, 0.97, 0.85]);
                g.face(Mat::Paint, &[[6300.0, fy, -7395.0], [6500.0, fy, -7395.0], [6500.0, fy + 330.0, -7395.0], [6300.0, fy + 330.0, -7395.0]], [0.0, 0.0, 1.0], [0.3, 0.2, 0.12]);
                g.sheet(Mat::Paint, &[[5300.0, fy + 420.0, -7400.0], [7500.0, fy + 420.0, -7400.0], [7500.0, fy + 360.0, -7100.0], [5300.0, fy + 360.0, -7100.0]], [0.0, 1.0, 0.2], [0.3, 0.6, 0.35]);
                if !have("actors/warp_pipe/warp_pipe_geo.glb") {
                    let p = [a[0], a[1] + 400.0];
                    let py = city.terrain.at(p[0], p[1]) + CURB;
                    g.prism(Mat::Paint, None, &circle(p, 420.0, 16), py, py + 480.0, 1.0, [0.2, 0.75, 0.25]);
                    g.prism(Mat::Paint, Some(Mat::Paint), &circle(p, 470.0, 16), py + 480.0, py + 610.0, 1.0, [0.25, 0.85, 0.3]);
                }
            }
            Kind::Stadium => {
                let c = [10800.0, 5800.0];
                let gy = city.terrain.at(c[0], c[1]) + CURB;
                let ring: Vec<[f64; 2]> = (0..24).map(|k| {
                    let t = (k as f64 + 0.5) * TAU / 24.0;
                    [c[0] + 1150.0 * t.cos(), c[1] + 1950.0 * t.sin()]
                }).collect();
                g.prism(Mat::WhiteBrick, None, &ring, gy - 40.0, gy + 760.0, 1.0, [0.95, 0.92, 1.0]);
                g.prism(Mat::Paint, None, &ring, gy + 760.0, gy + 900.0, 1.0, [0.85, 0.3, 0.85]);
                // Tiers inside and the pitch.
                let inner: Vec<[f64; 2]> = ring.iter().map(|p| [c[0] + (p[0] - c[0]) * 0.93, c[1] + (p[1] - c[1]) * 0.93]).collect();
                let pitch: Vec<[f64; 2]> = ring.iter().map(|p| [c[0] + (p[0] - c[0]) * 0.62, c[1] + (p[1] - c[1]) * 0.62]).collect();
                for k in 0..ring.len() {
                    let (o0, o1, i0, i1) = (ring[k], ring[(k + 1) % ring.len()], pitch[k], pitch[(k + 1) % ring.len()]);
                    let _ = inner[k];
                    let col = if k % 2 == 0 { [0.35, 0.55, 0.95] } else { [0.95, 0.85, 0.3] };
                    g.face(Mat::Paint, &[[o0[0], gy + 880.0, o0[1]], [o1[0], gy + 880.0, o1[1]], [i1[0], gy + 120.0, i1[1]], [i0[0], gy + 120.0, i0[1]]], [c[0] - o0[0], 1.0, c[1] - o0[1]], col);
                }
                let pts: Vec<V3> = pitch.iter().map(|p| [p[0], gy + 120.0, p[1]]).collect();
                g.face(Mat::Grass, &pts, [0.0, 1.0, 0.0], [0.8, 1.0, 0.8]);
                // Floodlights at four corners.
                for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let p = [c[0] + dx * 1250.0, c[1] + dz * 2000.0];
                    if !city.plinth_at(p[0], p[1]).is_some() {
                        continue;
                    }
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
}

/// The colour a landmark's sign board shows (procedural, so the destinations read even without the import).
fn build_signs(g: &mut Geo, city: &City) {
    for l in &city.landmarks {
        // A tall pennant pole beside the drop-off in the landmark's colour, seen from down the street.
        let p = [l.stop[0] - 420.0, l.stop[1]];
        let y = city.floor(p[0], p[1]);
        g.cuboid(Mat::Paint, [p[0] - 18.0, y, p[1] - 18.0], [p[0] + 18.0, y + 900.0, p[1] + 18.0], [0.9, 0.9, 0.9]);
        g.sheet(Mat::Paint, &[[p[0], y + 620.0, p[1]], [p[0] + 360.0, y + 740.0, p[1]], [p[0], y + 880.0, p[1]]], [0.0, 0.0, 1.0], l.color);
    }
}

// ---------------------------------------------------------------------------------------------
// Moving parts
// ---------------------------------------------------------------------------------------------

const CAR_COLORS: [[f32; 3]; 8] = [[0.9, 0.2, 0.2], [0.2, 0.45, 0.9], [0.98, 0.8, 0.15], [0.2, 0.7, 0.35], [0.95, 0.95, 0.95], [0.95, 0.5, 0.1], [0.6, 0.3, 0.8], [0.3, 0.8, 0.85]];

/// One car (local: forward +z, origin on the ground), vertex coloured.
fn car_mesh(color: [f32; 3]) -> Mesh {
    let mut g = Geo::new();
    let dark = [0.12, 0.12, 0.14];
    let glass = [0.25, 0.35, 0.45];
    g.cuboid(Mat::Paint, [-105.0, 40.0, -215.0], [105.0, 140.0, 215.0], color);
    g.cuboid(Mat::Paint, [-92.0, 140.0, -120.0], [92.0, 235.0, 95.0], glass);
    g.cuboid(Mat::Paint, [-96.0, 232.0, -125.0], [96.0, 246.0, 100.0], color);
    for (x, z) in [(-100.0, -140.0), (100.0, -140.0), (-100.0, 140.0), (100.0, 140.0)] {
        g.cuboid(Mat::Paint, [x - 22.0, 0.0, z - 48.0], [x + 22.0, 90.0, z + 48.0], dark);
    }
    g.cuboid(Mat::Paint, [-90.0, 95.0, 213.0], [-50.0, 125.0, 218.0], [1.0, 1.0, 0.8]);
    g.cuboid(Mat::Paint, [50.0, 95.0, 213.0], [90.0, 125.0, 218.0], [1.0, 1.0, 0.8]);
    g.cuboid(Mat::Paint, [-90.0, 95.0, -218.0], [-50.0, 125.0, -213.0], [0.9, 0.1, 0.1]);
    g.cuboid(Mat::Paint, [50.0, 95.0, -218.0], [90.0, 125.0, -213.0], [0.9, 0.1, 0.1]);
    let mut all = Mb::default();
    for p in g.parts {
        let base = all.pos.len() as u32;
        all.pos.extend(p.pos);
        all.nor.extend(p.nor);
        all.uv.extend(p.uv);
        all.col.extend(p.col);
        all.idx.extend(p.idx.into_iter().map(|i| i + base));
    }
    all.mesh()
}

/// Characters from the player's import who stroll the sidewalks.
const PEDS: [(&str, f32, [f32; 3]); 5] = [
    ("actors/toad/toad_geo.glb", 1.15, [1.0, 0.45, 0.4]),
    ("actors/goomba/goomba_geo.glb", 1.1, [0.6, 0.35, 0.2]),
    ("actors/bobomb/bobomb_buddy_geo.glb", 1.0, [1.0, 0.6, 0.8]),
    ("actors/koopa/koopa_with_shell_geo.glb", 1.1, [0.5, 0.9, 0.4]),
    ("actors/toad/toad_geo.glb", 1.0, [0.4, 0.6, 1.0]),
];

struct Ped {
    e: Entity,
    walk: usize,
    s: f64,
    dir: f64,
    speed: f64,
    /// Sideways offset from the walk line (they step aside from the kart), and its velocity.
    side: f64,
    side_v: f64,
    /// Seconds of fright left (they run and hop).
    scared: f64,
    pos: V3,
    yaw: f64,
}

pub struct CityView {
    blades: Option<Entity>,
    blade_at: Vec3,
    cars: Vec<Entity>,
    peds: Vec<Ped>,
    t: f64,
}

impl CityView {
    pub fn spawn(host: &mut Host, city: &City) -> CityView {
        let started = std::time::Instant::now();
        let have = |p: &str| host.asset_root.exists(p);
        let tree_models = [Tree::Bubbly, Tree::Palm, Tree::Pine].map(|k| have(cc::tree_model(k).0));
        let model_ok: Vec<(String, bool)> = ["actors/star/star_geo.glb", "actors/warp_pipe/warp_pipe_geo.glb", "actors/chain_chomp/chain_chomp_geo.glb", "actors/poundable_pole/wooden_post_geo.glb", "actors/door/castle_door_geo.glb"].iter().map(|p| (p.to_string(), have(p))).collect();
        let have_model = move |p: &str| model_ok.iter().any(|(m, ok)| m == p && *ok);
        let mut g = Geo::new();
        build_ground(&mut g, city);
        build_markings(&mut g, city);
        build_buildings(&mut g, city);
        build_lamps(&mut g, city);
        build_walls(&mut g, city);
        build_ramps_and_pier(&mut g, city);
        build_landmarks(&mut g, city, &have_model);
        build_signs(&mut g, city);
        build_fallback_trees(&mut g, city, tree_models);
        // One material per kind of surface.
        let mats: Vec<Handle<StandardMaterial>> = MATS.iter().map(|m| {
            let (tex, _, _, _) = m.look();
            let image = tex.and_then(|t| textures::texture(host, t));
            let base = match (tex, &image) {
                (Some(t), None) => textures::fallback(t, Color::WHITE),
                _ => Color::WHITE,
            };
            let unlit = matches!(m, Mat::Glow | Mat::Mark);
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
            let hub = [l.at[0], city.terrain.at(l.at[0], l.at[1]) + CURB + 1650.0, l.at[1] + 430.0];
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
            let mut all = Mb::default();
            for p in s.parts {
                let base = all.pos.len() as u32;
                all.pos.extend(p.pos);
                all.nor.extend(p.nor);
                all.uv.extend(p.uv);
                all.col.extend(p.col);
                all.idx.extend(p.idx.into_iter().map(|i| i + base));
            }
            let mesh = host.meshes.add(all.mesh());
            blade_at = to_bevy(hub);
            blades = Some(host.spawn((Mesh3d(mesh), MeshMaterial3d(mats[Mat::Paint.index()].clone()), Transform::from_translation(blade_at))));
        }
        // Cars: one mesh per colour.
        let car_meshes: Vec<Handle<Mesh>> = CAR_COLORS.iter().map(|c| host.meshes.add(car_mesh(*c))).collect();
        let traffic = cc::Traffic::new(city);
        let cars = traffic.cars.iter().map(|c| host.spawn((Mesh3d(car_meshes[c.color % car_meshes.len()].clone()), MeshMaterial3d(mats[Mat::Paint.index()].clone()), Transform::default()))).collect();
        // Pedestrians.
        let body = host.meshes.add(Capsule3d::new(28.0 * SCALE, 60.0 * SCALE));
        let mut peds = vec![];
        let n = if city.walks.is_empty() { 0 } else { 28 };
        for k in 0..n {
            let walk = (k * 7) % city.walks.len();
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
            peds.push(Ped { e: outer, walk, s: (k as f64 * 1789.0) % 6000.0, dir: if k % 2 == 0 { 1.0 } else { -1.0 }, speed: 110.0 + (k % 5) as f64 * 15.0, side: 0.0, side_v: 0.0, scared: 0.0, pos: [0.0; 3], yaw: 0.0 });
        }
        if std::env::var_os("JUMPMAN_XP_LOG").is_some() {
            eprintln!("courier city: {draws} draws, {tris} triangles, {} cars, {} pedestrians, built in {:?}", traffic.cars.len(), peds.len(), started.elapsed());
        }
        CityView { blades, blade_at, cars, peds, t: 0.0 }
    }

    /// Place the moving parts for this frame: the cars where the traffic has them, the pedestrians (who scatter from
    /// the kart at `kart`), the windmill's sails.
    pub fn update(&mut self, host: &mut Host, city: &City, traffic: &cc::Traffic, kart: V3, dt: f64) {
        self.t += dt;
        if let Some(b) = self.blades {
            host.commands.entity(b).insert(Transform::from_translation(self.blade_at).with_rotation(Quat::from_rotation_z(-(self.t * 0.8) as f32)));
        }
        for (e, car) in self.cars.iter().zip(&traffic.cars) {
            host.commands.entity(*e).insert(Transform::from_translation(to_bevy(car.pos)).with_rotation(Quat::from_rotation_y(car.yaw as f32)));
        }
        for p in &mut self.peds {
            let walk = &city.walks[p.walk];
            let len: f64 = (0..walk.len()).map(|k| {
                let (a, b) = (walk[k], walk[(k + 1) % walk.len()]);
                (b[0] - a[0]).hypot(b[1] - a[1])
            }).sum();
            let at = |s: f64| -> ([f64; 2], [f64; 2]) {
                let mut s = s.rem_euclid(len);
                for k in 0..walk.len() {
                    let (a, b) = (walk[k], walk[(k + 1) % walk.len()]);
                    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
                    if s <= l {
                        let t = s / l.max(1e-6);
                        return ([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], [(b[0] - a[0]) / l, (b[1] - a[1]) / l]);
                    }
                    s -= l;
                }
                (walk[0], [1.0, 0.0])
            };
            let (line, dir) = at(p.s);
            let d = (kart[0] - p.pos[0]).hypot(kart[2] - p.pos[2]);
            if d < 650.0 && (kart[1] - p.pos[1]).abs() < 300.0 {
                p.scared = 1.5;
                // Step away from the kart, across the walk.
                let (nx, nz) = (-dir[1], dir[0]);
                let away = (p.pos[0] - kart[0]) * nx + (p.pos[2] - kart[2]) * nz;
                p.side_v = if away >= 0.0 { 420.0 } else { -420.0 };
            }
            p.scared = (p.scared - dt).max(0.0);
            if p.scared <= 0.0 {
                p.side_v = -p.side * 1.5;
            }
            p.side = (p.side + p.side_v * dt).clamp(-170.0, 170.0);
            let speed = if p.scared > 0.0 { p.speed * 2.6 } else { p.speed };
            p.s += speed * p.dir * dt;
            let (nx, nz) = (-dir[1], dir[0]);
            let (x, z) = (line[0] + nx * p.side, line[1] + nz * p.side);
            let hop = if p.scared > 0.0 { (self.t * 14.0 + p.s * 0.01).sin().abs() * 60.0 } else { (self.t * 8.0 + p.s * 0.01).sin().abs() * 8.0 };
            p.pos = [x, city.floor(x, z), z];
            let want = (dir[0] * p.dir).atan2(dir[1] * p.dir);
            let dy = (want - p.yaw + PI).rem_euclid(TAU) - PI;
            p.yaw += dy * (1.0 - (-dt * 8.0).exp());
            host.commands.entity(p.e).insert(Transform::from_translation(to_bevy([p.pos[0], p.pos[1] + hop, p.pos[2]])).with_rotation(Quat::from_rotation_y(p.yaw as f32)));
        }
    }
}
