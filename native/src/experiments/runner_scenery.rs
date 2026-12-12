//! Endless Run's set dressing and speed effects: what streams past the track so the run reads as fast and each themed
//! section reads as a place.
//!
//! Per segment ([`plan_segment`], pure and deterministic from the track seed):
//! - the track itself: a stone / sandstone / gold trim along both edges of every floor, a rocky underside tapering
//!   below each floor (a puff of cloud in the sky section) so the blocks read as floating islands, posts and rope rails
//!   on the narrow bridges, a cap on each pillar;
//! - the near layer, a beat every few hundred units: lamp posts, torches or glowing orbs along the edges of the wide
//!   floors with pennants on some, ruined columns rising out of the sea on both sides, little side ledges with trees,
//!   palms or pastel blocks (waterfalls spilling off some of the grassy ones), and arches spanning the track with
//!   banners that the camera passes under;
//! - a big gateway arch where each section begins.
//!
//! Every solid shares a cached mesh (unit shapes scaled, or tiled boxes cached by quantised size) and one material per
//! paint, so the many copies batch; the trees and palms are the player's imported models.
//!
//! [`RunFx`] is the camera-side layer: the ground far below (sea, dunes, a floor of cloud) cross-faded per section and
//! following the run, wind streaks that grow with the speed, drifting petals / sand / sparkles, and the coins' pulse
//! and twinkle.
use super::runner_gen::{rng, BlockKind, Segment, THEMES, THEME_CYCLE};
use super::textures::{textured, tiled_box, tiled_top};
use super::Host;
use crate::render::{to_bevy, SCALE};
use bevy::asset::RenderAssetUsages;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    Box,
    /// A square pyramid, apex down (`flip` turns it apex up).
    Pyramid,
    Sphere,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Paint {
    /// A tiling SM64 texture (`textures::texture_path` name) with a tint; boxes only.
    Tex(&'static str, u32),
    /// Plain lit colour.
    Flat(u32),
    /// Unlit, glowing colour (lamps, flames, orbs).
    Glow(u32),
    /// Lit, both faces (banners, pennants).
    Cloth(u32),
    /// Soft unlit cloud.
    Cloud,
    /// Translucent falling water.
    Falls,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    Solid { shape: Shape, paint: Paint, center: [f64; 3], size: [f64; 3], yaw: f32, flip: bool },
    Model { path: &'static str, pos: [f64; 3], scale: f32, yaw: f32 },
}

impl Prop {
    fn solid(shape: Shape, paint: Paint, center: [f64; 3], size: [f64; 3]) -> Self {
        Prop::Solid { shape, paint, center, size, yaw: 0.0, flip: false }
    }
    /// The prop's box (min, max) in SM64 units (a model: a rough trunk-and-crown box).
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        match self {
            Prop::Solid { center: c, size: s, yaw, .. } => {
                // A turned box: its footprint grows to the diagonal.
                let (sx, sz) = if yaw.abs() > 1e-3 { let d = s[0].hypot(s[2]); (d, d) } else { (s[0], s[2]) };
                ([c[0] - sx / 2.0, c[1] - s[1] / 2.0, c[2] - sz / 2.0], [c[0] + sx / 2.0, c[1] + s[1] / 2.0, c[2] + sz / 2.0])
            }
            Prop::Model { pos: p, scale, .. } => {
                let r = 150.0 * *scale as f64;
                ([p[0] - r, p[1], p[2] - r], [p[0] + r, p[1] + 420.0 * *scale as f64, p[2] + r])
            }
        }
    }
}

/// Models from the player's SM64 import used as set dressing.
pub const BUBBLY_TREE: &str = "actors/tree/bubbly_tree_geo.glb";
pub const SPIKY_TREE: &str = "actors/tree/spiky_tree_geo.glb";
pub const PALM_TREE: &str = "actors/tree/palm_tree_geo.glb";

/// One themed section's set dressing.
pub struct Look {
    pub trim: &'static str,
    pub column: &'static str,
    pub column_tint: u32,
    /// The underside rock colour (`None`: cloud puffs).
    pub under: Option<u32>,
    pub ledge_top: &'static str,
    pub ledge_side: &'static str,
    pub pole: u32,
    pub lamp: u32,
    pub cloth: [u32; 3],
    pub trees: [&'static str; 2],
}

pub const LOOKS: [Look; 3] = [
    Look {
        trim: "stoneBrick",
        column: "stone",
        column_tint: 0xffffff,
        under: Some(0x5e4632),
        ledge_top: "grassTop",
        ledge_side: "grassEdge",
        pole: 0x4a3524,
        lamp: 0xffd98a,
        cloth: [0xd6363c, 0xf2c230, 0x2f6fd6],
        trees: [BUBBLY_TREE, SPIKY_TREE],
    },
    Look {
        trim: "sandstone",
        column: "sandstone",
        column_tint: 0xfff0dc,
        under: Some(0xa9744a),
        ledge_top: "sand",
        ledge_side: "brick",
        pole: 0x5c3f26,
        lamp: 0xff9a36,
        cloth: [0xc8302a, 0x1f8a8a, 0xe8b040],
        trees: [PALM_TREE, PALM_TREE],
    },
    Look {
        trim: "gold",
        column: "whiteBrick",
        column_tint: 0xf4e8ff,
        under: None,
        ledge_top: "checker",
        ledge_side: "whiteBrick",
        pole: 0xf6f0ff,
        lamp: 0xffc8f0,
        cloth: [0xff7ac8, 0x7ac8ff, 0xffe27a],
        trees: ["", ""],
    },
];

/// The track is never wider than this either side of its centre line (`runner_gen` WIDE / 2 plus the split lanes).
pub const TRACK_HALF: f64 = 600.0;
/// Below the floor a column starts this far down (it rises out of the ground layer, [`RunFx::ground_y`]).
pub const COLUMN_FOOT: f64 = 3300.0;
/// How high above the floor the arches' lintels sit (the camera rides about 360-430 above Mario's feet).
pub const ARCH_CLEAR: f64 = 950.0;

/// The props of one segment, in SM64 units. Nothing solid stands in the running space above a floor (the lane plus
/// Mario's height and the camera's height) except lintels and banners well above it.
pub fn plan_segment(seg: &Segment, seed: f64) -> Vec<Prop> {
    let look = &LOOKS[seg.theme.min(2)];
    let mut random = rng(seed * 31337.0 + seg.index as f64 * 7717.0 + 11.0);
    let mut r = move |a: f64, b: f64| a + (b - a) * random();
    let mut props = vec![];
    let low = seg.blocks.iter().map(|b| b.top).fold(seg.exit_top, f64::min);
    let foot = low - COLUMN_FOOT;
    for b in &seg.blocks {
        let len = b.x1 - b.x0;
        let cx = (b.x0 + b.x1) / 2.0;
        match b.kind {
            BlockKind::Floor => {
                // Broken lane lines stay flat and end exactly at a gap.
                if b.width >= 900. {
                    let n = (len / 250.).ceil();
                    for i in 0..n as usize {
                        let x = b.x0 + len * (i as f64 + 0.5) / n;
                        for z in [-150., 150.] {
                            props.push(Prop::solid(Shape::Box, Paint::Flat(0xfff5b6), [x, b.top + 2., z], [len / n * 0.57, 2., 13.]));
                        }
                    }
                }
                // Trim: a 60-wide strip along each edge, 3 units proud of the floor.
                for s in [-1.0, 1.0] {
                    props.push(Prop::solid(Shape::Box, Paint::Tex(look.trim, 0xffffff), [cx, b.top - 9.0, b.z + s * (b.width / 2.0 - 30.0)], [len + 1.0, 24.0, 60.0]));
                }
                // The floating island's underside.
                let bottom = b.top - b.height;
                match look.under {
                    Some(c) => {
                        let depth = (0.5 * len.min(b.width) + 380.0).clamp(420.0, 1150.0) * r(0.85, 1.2);
                        props.push(Prop::solid(Shape::Pyramid, Paint::Flat(c), [cx, bottom - depth / 2.0 + 1.0, b.z], [len * 0.98, depth, b.width * 0.98]));
                        if len > 900.0 {
                            let w = len * r(0.25, 0.4);
                            let x = r(b.x0 + w / 2.0, b.x1 - w / 2.0);
                            let d = depth * r(1.1, 1.5);
                            props.push(Prop::solid(Shape::Pyramid, Paint::Flat(c), [x, bottom - d / 2.0 + 1.0, b.z + r(-0.15, 0.15) * b.width], [w, d, b.width * 0.6]));
                        }
                    }
                    None => {
                        let puffs = ((len / 700.0).ceil() as usize).clamp(1, 5);
                        for i in 0..puffs {
                            let x = b.x0 + len * (i as f64 + 0.5) / puffs as f64;
                            let s = len / puffs as f64;
                            props.push(Prop::solid(Shape::Sphere, Paint::Cloud, [x, bottom - r(40.0, 140.0), b.z + r(-60.0, 60.0)], [s, r(260.0, 380.0), b.width * r(1.05, 1.3)]));
                        }
                    }
                }
                // Edge lamps (and pennants) along the wide floors.
                if b.width >= 900.0 {
                    let mut x = b.x0 + r(180.0, 420.0);
                    let mut side = if r(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
                    while x < b.x1 - 120.0 {
                        let z = b.z + side * (b.width / 2.0 - 34.0);
                        lamp(&mut props, look, seg.theme, [x, b.top, z], side, r(0.0, 1.0) < 0.45, r(0.0, 3.0) as usize);
                        side = -side;
                        x += r(640.0, 900.0);
                    }
                }
            }
            BlockKind::Bridge => {
                // Posts and two rope rails along each side.
                let posts = ((len / 300.0).ceil() as usize).max(2);
                for s in [-1.0, 1.0] {
                    let z = b.z + s * (b.width / 2.0 - 12.0);
                    for i in 0..=posts {
                        let x = b.x0 + 16.0 + (len - 32.0) * i as f64 / posts as f64;
                        props.push(Prop::solid(Shape::Box, Paint::Flat(look.pole), [x, b.top + 70.0, z], [22.0, 140.0, 22.0]));
                    }
                    for h in [62.0, 128.0] {
                        props.push(Prop::solid(Shape::Box, Paint::Flat(0xc9a86a), [cx, b.top + h, z], [len, 8.0, 8.0]));
                    }
                }
                // A beam under each end.
                for x in [b.x0 + 30.0, b.x1 - 30.0] {
                    props.push(Prop::solid(Shape::Box, Paint::Flat(look.pole), [x, b.top - 70.0, b.z], [50.0, 60.0, b.width + 60.0]));
                }
            }
            BlockKind::Pillar | BlockKind::Gate | BlockKind::Hurdle => {}
        }
    }
    // Columns rising out of the ground on both sides: the rhythm that sells the speed.
    let mut x = seg.start + r(0.0, 400.0);
    let mut side = if r(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
    while x < seg.end {
        let z = side * r(TRACK_HALF + 380.0, TRACK_HALF + 1300.0);
        let w = r(160.0, 260.0);
        let top = low + if r(0.0, 1.0) < 0.4 { r(-800.0, -150.0) } else { r(100.0, 950.0) };
        column(&mut props, look, seg.theme, [x, foot, z], top, w, r(0.0, 1.0));
        side = if r(0.0, 1.0) < 0.75 { -side } else { side };
        x += r(620.0, 1150.0);
    }
    // Side ledges with trees, palms or pastel blocks.
    let mut x = seg.start + r(200.0, 900.0);
    while x < seg.end {
        let s = if r(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
        let (w, d) = (r(380.0, 640.0), r(380.0, 620.0));
        let z = s * (TRACK_HALF + 120.0 + d / 2.0 + r(0.0, 500.0));
        let top = low - r(120.0, 420.0);
        ledge(&mut props, look, seg.theme, [x, top, z], w, d, s, &mut r);
        x += r(1000.0, 1700.0);
    }
    // Arches over the wide floors.
    let mut x = seg.start + r(900.0, 4200.0);
    while x < seg.end {
        if let Some(b) = seg.blocks.iter().find(|b| b.kind == BlockKind::Floor && b.width >= 900.0 && x > b.x0 + 150.0 && x < b.x1 - 150.0) {
            arch(&mut props, look, [x, b.top, b.z], b.width, foot, 200.0, 1.0);
        }
        x += r(4200.0, 6500.0);
    }
    // The gateway where a section begins.
    let at = seg.index % THEME_CYCLE;
    if seg.index > 0 && THEMES.iter().any(|(_, from)| *from == at) {
        if let Some(b) = seg.blocks.iter().find(|b| b.kind == BlockKind::Floor) {
            let x = (b.x0 + 250.0).min((b.x0 + b.x1) / 2.0);
            arch(&mut props, look, [x, b.top, b.z], b.width.max(900.0), foot, 320.0, 1.45);
        }
    }
    props
}

/// A lamp post, torch or orb on a floor edge at `p` (its foot), with a pennant flying outward on some.
fn lamp(props: &mut Vec<Prop>, look: &Look, theme: usize, p: [f64; 3], side: f64, pennant: bool, colour: usize) {
    let [x, y, z] = p;
    props.push(Prop::solid(Shape::Box, Paint::Flat(look.pole), [x, y + 150.0, z], [20.0, 300.0, 20.0]));
    match theme {
        0 => {
            props.push(Prop::solid(Shape::Box, Paint::Flat(look.pole), [x, y + 300.0, z], [64.0, 12.0, 64.0]));
            props.push(Prop::solid(Shape::Box, Paint::Glow(look.lamp), [x, y + 336.0, z], [46.0, 60.0, 46.0]));
            props.push(Prop::Solid { shape: Shape::Pyramid, paint: Paint::Flat(look.pole), center: [x, y + 386.0, z], size: [64.0, 40.0, 64.0], yaw: 0.0, flip: true });
        }
        1 => {
            props.push(Prop::solid(Shape::Box, Paint::Flat(0x3a2a1e), [x, y + 306.0, z], [56.0, 26.0, 56.0]));
            props.push(Prop::Solid { shape: Shape::Pyramid, paint: Paint::Glow(look.lamp), center: [x, y + 360.0, z], size: [48.0, 84.0, 48.0], yaw: 0.6, flip: true });
            props.push(Prop::Solid { shape: Shape::Pyramid, paint: Paint::Glow(0xffe07a), center: [x, y + 346.0, z], size: [26.0, 46.0, 26.0], yaw: 0.0, flip: true });
        }
        _ => {
            props.push(Prop::solid(Shape::Sphere, Paint::Glow(look.lamp), [x, y + 340.0, z], [70.0, 70.0, 70.0]));
        }
    }
    if pennant {
        // Flies outward, away from the lane.
        props.push(Prop::solid(Shape::Box, Paint::Cloth(look.cloth[colour % 3]), [x, y + 232.0, z + side * 64.0], [6.0, 90.0, 110.0]));
    }
}

/// A column from `foot` up to `top` (a broken stub when it stays below the floor), with a cap and a topper.
fn column(props: &mut Vec<Prop>, look: &Look, theme: usize, foot: [f64; 3], top: f64, w: f64, roll: f64) {
    let [x, y0, z] = foot;
    let h = top - y0;
    // The sky's columns come in pastels.
    let tint = if theme == 2 { [0xffc8e6, 0xc8ecff, 0xe0ccff, 0xfff4c0][(roll * 3.99) as usize] } else { look.column_tint };
    props.push(Prop::solid(Shape::Box, Paint::Tex(look.column, tint), [x, y0 + h / 2.0, z], [w, h, w]));
    props.push(Prop::solid(Shape::Box, Paint::Tex(look.trim, 0xffffff), [x, top + 30.0, z], [w * 1.4, 60.0, w * 1.4]));
    let cap = top + 60.0;
    match theme {
        1 if roll < 0.45 => {
            // An obelisk point.
            props.push(Prop::Solid { shape: Shape::Pyramid, paint: Paint::Tex(look.column, look.column_tint), center: [x, cap + w * 0.6, z], size: [w, w * 1.2, w], yaw: 0.0, flip: true });
        }
        1 if roll < 0.75 => {
            props.push(Prop::solid(Shape::Box, Paint::Flat(0x3a2a1e), [x, cap + 25.0, z], [w * 0.8, 50.0, w * 0.8]));
            props.push(Prop::Solid { shape: Shape::Pyramid, paint: Paint::Glow(look.lamp), center: [x, cap + 110.0, z], size: [w * 0.6, 120.0, w * 0.6], yaw: 0.5, flip: true });
        }
        2 => props.push(Prop::solid(Shape::Sphere, Paint::Glow(look.lamp), [x, cap + w * 0.55, z], [w * 0.9, w * 0.9, w * 0.9])),
        0 if roll < 0.35 => props.push(Prop::Model { path: look.trees[1], pos: [x, cap, z], scale: (w / 260.0) as f32 * 0.9, yaw: roll as f32 * 9.0 }),
        0 if roll < 0.6 => props.push(Prop::solid(Shape::Box, Paint::Glow(look.lamp), [x, cap + 45.0, z], [w * 0.45, 90.0, w * 0.45])),
        _ => {}
    }
}

/// A small floating ledge beside the track: grass with a tree (and maybe a waterfall), sand with a palm, a pastel block.
fn ledge(props: &mut Vec<Prop>, look: &Look, theme: usize, top: [f64; 3], w: f64, d: f64, side: f64, r: &mut impl FnMut(f64, f64) -> f64) {
    let [x, y, z] = top;
    let tint = if theme == 2 { [0xffb3d9, 0xb3e5ff, 0xd4b3ff, 0xfff0a3][r(0.0, 3.99) as usize] } else { 0xffffff };
    props.push(Prop::solid(Shape::Box, Paint::Tex(look.ledge_side, tint), [x, y - 70.0, z], [w, 140.0, d]));
    props.push(Prop::solid(Shape::Box, Paint::Tex(look.ledge_top, tint), [x, y + 1.0, z], [w, 2.0, d]));
    match look.under {
        Some(c) => props.push(Prop::solid(Shape::Pyramid, Paint::Flat(c), [x, y - 140.0 - w.min(d) * 0.45, z], [w * 0.96, w.min(d) * 0.9, d * 0.96])),
        None => props.push(Prop::solid(Shape::Sphere, Paint::Cloud, [x, y - 150.0, z], [w * 1.4, 220.0, d * 1.4])),
    }
    match theme {
        0 => {
            let tree = look.trees[(r(0.0, 1.99)) as usize];
            props.push(Prop::Model { path: tree, pos: [x + r(-0.2, 0.2) * w, y, z + r(-0.2, 0.2) * d], scale: r(0.9, 1.35) as f32, yaw: r(0.0, 6.0) as f32 });
            if r(0.0, 1.0) < 0.35 {
                // Water spilling off the far side down to the sea.
                let fz = z + side * (d / 2.0 + 6.0);
                props.push(Prop::solid(Shape::Box, Paint::Falls, [x, y - 1500.0, fz], [w * 0.4, 3000.0, 20.0]));
                props.push(Prop::solid(Shape::Box, Paint::Glow(0xeaf6ff), [x, y - 4.0, fz], [w * 0.44, 14.0, 26.0]));
            }
        }
        1 => {
            props.push(Prop::Model { path: look.trees[0], pos: [x, y, z], scale: r(0.9, 1.3) as f32, yaw: r(0.0, 6.0) as f32 });
        }
        _ => {
            let s = r(140.0, 240.0);
            props.push(Prop::Solid { shape: Shape::Box, paint: Paint::Tex("checker", tint), center: [x, y + s / 2.0 + 40.0, z], size: [s, s, s], yaw: r(0.0, 1.5) as f32, flip: false });
        }
    }
}

/// An arch spanning a floor `width` wide centred at `p` (x, floor top, z); `w` the pillar width, `k` the size factor.
fn arch(props: &mut Vec<Prop>, look: &Look, p: [f64; 3], width: f64, foot: f64, w: f64, k: f64) {
    let [x, top, z] = p;
    let span = width / 2.0 + 60.0 + w / 2.0;
    let crown = top + ARCH_CLEAR * k;
    for s in [-1.0, 1.0] {
        let pz = z + s * span;
        props.push(Prop::solid(Shape::Box, Paint::Tex(look.column, look.column_tint), [x, (foot + crown) / 2.0, pz], [w, crown - foot, w]));
        props.push(Prop::solid(Shape::Box, Paint::Tex(look.trim, 0xffffff), [x, top + 40.0, pz], [w * 1.3, 80.0, w * 1.3]));
        // Lanterns on the pillars, facing the runner.
        props.push(Prop::solid(Shape::Box, Paint::Glow(look.lamp), [x - w / 2.0 - 14.0, top + 420.0 * k, pz], [24.0, 70.0, 50.0]));
        // Banners hanging from the lintel over the track edges.
        let bz = z + s * (width / 2.0 - 120.0);
        let colour = look.cloth[if s < 0.0 { 0 } else { 2 }];
        props.push(Prop::solid(Shape::Box, Paint::Cloth(colour), [x - w * 0.3, crown - 160.0 * k, bz], [6.0, 320.0 * k, 150.0]));
        props.push(Prop::Solid { shape: Shape::Pyramid, paint: Paint::Cloth(colour), center: [x - w * 0.3, crown - 320.0 * k - 25.0, bz], size: [6.0, 50.0, 150.0], yaw: 0.0, flip: false });
    }
    props.push(Prop::solid(Shape::Box, Paint::Tex(look.column, look.column_tint), [x, crown + 60.0 * k, z], [w * 0.9, 120.0 * k, span * 2.0 + w]));
    props.push(Prop::solid(Shape::Box, Paint::Tex(look.trim, 0xffffff), [x, crown + 130.0 * k, z], [w * 1.05, 26.0, span * 2.0 + w * 1.3]));
    props.push(Prop::solid(Shape::Sphere, Paint::Glow(look.cloth[1]), [x - w * 0.45, crown + 60.0 * k, z], [40.0 * k, 90.0 * k, 90.0 * k]));
}

/// A square pyramid with its base on y = +0.5 and its apex at y = -0.5 (unit footprint), flat-shaded.
pub fn pyramid_mesh() -> Mesh {
    let apex = Vec3::new(0.0, -0.5, 0.0);
    let c = [Vec3::new(-0.5, 0.5, -0.5), Vec3::new(0.5, 0.5, -0.5), Vec3::new(0.5, 0.5, 0.5), Vec3::new(-0.5, 0.5, 0.5)];
    let (mut pos, mut nor, mut uv) = (vec![], vec![], vec![]);
    let mut tri = |a: Vec3, b: Vec3, d: Vec3| {
        let n = (b - a).cross(d - a).normalize();
        for (p, t) in [(a, [0.0, 0.0]), (b, [1.0, 0.0]), (d, [0.5, 1.0])] {
            pos.push(p.to_array());
            nor.push(n.to_array());
            uv.push(t);
        }
    };
    for i in 0..4 {
        // Outward sides, wound counter-clockwise seen from outside.
        tri(c[i], c[(i + 1) % 4], apex);
    }
    // The flat top (seen from above).
    tri(c[0], c[2], c[1]);
    tri(c[0], c[3], c[2]);
    let n = pos.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32((0..n).collect()))
}

fn hex(c: u32) -> Color {
    Color::srgb(((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0)
}

/// Shared meshes and materials for the props (kept across runs: the quantised sizes keep the caches small).
#[derive(Default)]
pub struct Scenery {
    unit: HashMap<Shape, Handle<Mesh>>,
    tiled: HashMap<[i32; 3], Handle<Mesh>>,
    paints: HashMap<Paint, Handle<StandardMaterial>>,
    models: HashMap<&'static str, bool>,
}

impl Scenery {
    pub fn paint(&mut self, host: &mut Host, p: Paint) -> Handle<StandardMaterial> {
        if let Some(m) = self.paints.get(&p) {
            return m.clone();
        }
        let m = match p {
            Paint::Tex(name, tint) => textured(host, name, hex(tint)),
            Paint::Flat(c) => host.materials.add(StandardMaterial { base_color: hex(c), perceptual_roughness: 0.95, ..default() }),
            // Lit with a strong glow rather than unlit: the N64 restyle (`fx::n64_modes`) turns small unlit solids into sprites.
            Paint::Glow(c) => host.materials.add(StandardMaterial { base_color: hex(c), emissive: hex(c).to_linear() * 3.0, perceptual_roughness: 1.0, ..default() }),
            Paint::Cloth(c) => host.materials.add(StandardMaterial { base_color: hex(c), perceptual_roughness: 0.9, cull_mode: None, double_sided: true, ..default() }),
            Paint::Cloud => host.materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.97, 1.0), emissive: LinearRgba::rgb(0.45, 0.42, 0.5), perceptual_roughness: 1.0, ..default() }),
            Paint::Falls => host.materials.add(StandardMaterial {
                base_color: Color::srgba(0.75, 0.9, 1.0, 0.7),
                emissive: LinearRgba::rgb(0.25, 0.35, 0.45),
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            }),
        };
        self.paints.insert(p, m.clone());
        m
    }

    /// Obstacle colours and silhouettes stay the same across all three themes.
    /// Local X points down the track, so the sign is drawn on the negative X face.
    pub fn obstacle(&mut self, host: &mut Host, b: &super::runner_gen::Block) -> Entity {
        let bottom = b.top - b.height;
        let root = host.spawn((Transform::from_translation(to_bevy([(b.x0+b.x1)*0.5, bottom, b.z])), Visibility::Inherited));
        let mesh = self.unit_mesh(host, Shape::Box);
        let mut part = |pos: [f64; 3], size: [f64; 3], roll: f32, paint| {
            let mat = self.paint(host, paint);
            let tf = Transform::from_translation(to_bevy(pos)).with_scale(to_bevy(size)).with_rotation(Quat::from_rotation_x(roll));
            host.commands.spawn((ChildOf(root), Mesh3d(mesh.clone()), MeshMaterial3d(mat), tf));
        };
        let edge = Paint::Flat(0x1c2347);
        let white = Paint::Glow(0xfff3cf);
        let face = match b.kind {
            BlockKind::Gate => Paint::Flat(0x238aff),
            BlockKind::Hurdle => Paint::Flat(0xff8824),
            _ => Paint::Flat(0xfa334a),
        };
        let depth = b.x1 - b.x0;
        let front = -depth * 0.5;
        part([0., b.height/2., 0.], [depth, b.height, b.width], 0., edge);
        part([front, b.height/2., 0.], [9., b.height - 22., b.width - 20.], 0., face);
        if b.kind == BlockKind::Pillar {
            for angle in [-0.78, 0.78] {
                part([front - 8., b.height/2., 0.], [12., 38., 236.], angle, white);
            }
            for y in [40., b.height - 40.] {
                part([front - 8., y, 0.], [12., 16., b.width-20.], 0., edge);
            }
        } else {
            let gate = b.kind == BlockKind::Gate;
            let scale = if gate { 1.65 } else { 1. };
            for z in super::runner_gen::LANES {
                for side in [-1., 1.] {
                    let a = if gate { -0.64 } else { 0.64 };
                    part([front-9., b.height*0.5, z + side * 32. * scale],
                        [12., 21.*scale, 92.*scale], (a*side) as f32, white);
                }
            }
            if gate {
                for z in [-490., 490.] {
                    let clearance = super::runner_gen::GATE_CLEARANCE;
                    part([0., -clearance / 2., z], [depth, clearance, 60.], 0., edge);
                }
                part([front-6., 14., 0.], [10., 12., b.width], 0., Paint::Glow(0x56eeff));
            }
        }
        root
    }

    fn unit_mesh(&mut self, host: &mut Host, s: Shape) -> Handle<Mesh> {
        self.unit
            .entry(s)
            .or_insert_with(|| match s {
                Shape::Box => host.meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
                Shape::Pyramid => host.meshes.add(pyramid_mesh()),
                Shape::Sphere => host.meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap()),
            })
            .clone()
    }

    /// A tiled box cached by its size rounded to 10 units (5 for thin parts).
    fn tiled_mesh(&mut self, host: &mut Host, size: [f64; 3]) -> (Handle<Mesh>, [f64; 3]) {
        let q = |v: f64| if v < 100.0 { (v / 5.0).round().max(1.0) * 5.0 } else { (v / 10.0).round() * 10.0 };
        let s = [q(size[0]), q(size[1]), q(size[2])];
        let key = [s[0] as i32, s[1] as i32, s[2] as i32];
        let h = self.tiled.entry(key).or_insert_with(|| host.meshes.add(tiled_box(s, 200.0))).clone();
        (h, s)
    }

    fn has_model(&mut self, host: &Host, path: &'static str) -> bool {
        *self.models.entry(path).or_insert_with(|| !path.is_empty() && host.asset_root.exists(path))
    }

    /// Spawn one segment's props, recording the entities so the segment's retirement despawns them.
    pub fn spawn_segment(&mut self, host: &mut Host, seg: &Segment, seed: f64, out: &mut Vec<Entity>) {
        for prop in plan_segment(seg, seed) {
            match prop {
                Prop::Solid { shape, paint, center, size, yaw, flip } => {
                    let mat = self.paint(host, paint);
                    let mut rot = Quat::from_rotation_y(yaw);
                    if flip {
                        rot *= Quat::from_rotation_x(std::f32::consts::PI);
                    }
                    let (mesh, scale) = if let (Shape::Box, Paint::Tex(..)) = (shape, paint) {
                        let (m, _) = self.tiled_mesh(host, size);
                        (m, Vec3::ONE)
                    } else {
                        (self.unit_mesh(host, shape), Vec3::new(size[0] as f32, size[1] as f32, size[2] as f32) * SCALE)
                    };
                    let e = host.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(to_bevy(center)).with_rotation(rot).with_scale(scale)));
                    if matches!(paint, Paint::Glow(_) | Paint::Falls | Paint::Cloud) {
                        host.commands.entity(e).insert(bevy::light::NotShadowCaster);
                    }
                    out.push(e);
                }
                Prop::Model { path, pos, scale, yaw } => {
                    if self.has_model(host, path) {
                        out.push(host.spawn((crate::render::scene(host.assets, path), Transform::from_translation(to_bevy(pos)).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(scale)), Visibility::Inherited)));
                    }
                }
            }
        }
    }
}

/// Ground layer per theme: (texture, tint, tile size, emissive).
const GROUNDS: [(&str, u32, f64, [f32; 3]); 3] = [("water", 0xbfe2ff, 700.0, [0.02, 0.06, 0.12]), ("sand", 0xffe2b0, 900.0, [0.06, 0.04, 0.0]), ("cloud", 0xffeefa, 1400.0, [0.55, 0.5, 0.6])];
/// The ground lies this far below the floor Mario last stood on.
pub const GROUND_DROP: f64 = 2700.0;
const GROUND_SIZE: f64 = 120000.0;
const STREAKS: usize = 36;
/// Ambient motes per theme (colours) and how many a second.
const MOTES: [[u32; 3]; 3] = [[0xffffff, 0xffd6ea, 0xd8f59a], [0xf4d898, 0xe8bc80, 0xfff0c8], [0xffffff, 0xffe0ff, 0xd8f0ff]];

/// How strongly the wind streaks show at a speed multiplier (0 at the start, full near the cap).
pub fn streak_strength(speed: f64) -> f32 {
    ((speed - 1.06) / 0.38).clamp(0.0, 1.0) as f32
}

/// The chase camera's field of view at a speed multiplier: it widens as the run speeds up.
pub fn speed_fov(speed: f64) -> f64 {
    60.0 + (speed - 1.0).clamp(0.0, 0.6) * 28.0
}

/// The camera-side layer: ground, wind streaks, motes, the coins' glint.
pub struct RunFx {
    grounds: [(Entity, Handle<StandardMaterial>); 2],
    textures: [Option<Handle<Image>>; 3],
    shown: usize,
    incoming: Option<usize>,
    fade: f32,
    pub ground_y: f64,
    streak_mat: Handle<StandardMaterial>,
    streaks: Vec<(Entity, DVec3)>,
    seed: u32,
    mote_t: f64,
    glint_t: f64,
}

impl RunFx {
    pub fn spawn(host: &mut Host) -> Self {
        let textures = [0, 1, 2].map(|i| super::textures::texture(host, GROUNDS[i].0));
        let mesh = host.meshes.add(tiled_top(GROUND_SIZE, GROUND_SIZE, GROUND_SIZE));
        let grounds = [0, 1].map(|i| {
            let mat = host.materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.6, alpha_mode: if i == 0 { AlphaMode::Opaque } else { AlphaMode::Blend }, ..default() });
            let e = host.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster));
            (e, mat)
        });
        let streak_mat = host.materials.add(StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.0), unlit: true, alpha_mode: AlphaMode::Blend, fog_enabled: false, ..default() });
        let cube = host.meshes.add(Cuboid::new(1.0, 1.0, 1.0));
        let streaks = (0..STREAKS)
            .map(|_| {
                let e = host.spawn((Mesh3d(cube.clone()), MeshMaterial3d(streak_mat.clone()), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
                (e, DVec3::ZERO)
            })
            .collect();
        let mut fx = Self { grounds, textures, shown: usize::MAX, incoming: None, fade: 0.0, ground_y: 0.0, streak_mat, streaks, seed: 0x2545f491, mote_t: 0.0, glint_t: 0.0 };
        for i in 0..STREAKS {
            fx.streaks[i].1 = fx.streak_spot(true);
        }
        fx
    }

    fn rand(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f64 / u32::MAX as f64
    }

    /// A fresh spot for a streak, relative to the camera (anywhere ahead on a reset, else far ahead), clear of the middle.
    fn streak_spot(&mut self, anywhere: bool) -> DVec3 {
        let x = if anywhere { self.rand() * 3200.0 } else { 2400.0 + self.rand() * 1200.0 };
        let side = if self.rand() < 0.5 { -1.0 } else { 1.0 };
        DVec3::new(x, -260.0 + self.rand() * 760.0, side * (300.0 + self.rand() * 900.0))
    }

    fn set_ground(&mut self, host: &mut Host, i: usize, theme: usize, alpha: f32) {
        let (_, tint, _, glow) = GROUNDS[theme];
        let c = hex(tint).to_srgba();
        if let Some(mut m) = host.materials.get_mut(&self.grounds[i].1) {
            m.base_color_texture = self.textures[theme].clone();
            m.base_color = Color::srgba(c.red, c.green, c.blue, alpha);
            m.emissive = LinearRgba::rgb(glow[0], glow[1], glow[2]);
            m.uv_transform = bevy::math::Affine2::from_scale(Vec2::splat((GROUND_SIZE / GROUNDS[theme].2) as f32));
        }
    }

    /// Run the layer for one frame. `floor_y` is the floor Mario last stood on, `speed` the run's multiplier, `running`
    /// whether the run is on (the streaks and motes rest otherwise).
    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, host: &mut Host, eye: DVec3, theme: usize, floor_y: f64, speed: f64, running: bool, dt: f64, coins: &[[f64; 3]]) {
        // Ground: cross-fade to the section's surface, ease down / up with the track, slide under the camera on its
        // texture grid (the pattern stays put in the world).
        if self.shown == usize::MAX {
            self.set_ground(host, 0, theme, 1.0);
            self.shown = theme;
            self.ground_y = floor_y - GROUND_DROP;
        } else if theme != self.shown && self.incoming != Some(theme) {
            self.set_ground(host, 1, theme, 0.0);
            self.incoming = Some(theme);
            self.fade = 0.0;
        }
        if let Some(t) = self.incoming {
            self.fade = (self.fade + dt as f32 * 0.5).min(1.0);
            if self.fade >= 1.0 {
                self.set_ground(host, 0, t, 1.0);
                self.shown = t;
                self.incoming = None;
            } else if let Some(mut m) = host.materials.get_mut(&self.grounds[1].1) {
                m.base_color = m.base_color.with_alpha(self.fade);
            }
        }
        let k = 1.0 - (-dt * 0.8).exp();
        self.ground_y += (floor_y - GROUND_DROP - self.ground_y) * k;
        for i in 0..2 {
            let tile = GROUNDS[if i == 0 { self.shown } else { self.incoming.unwrap_or(self.shown) }].2;
            let snap = |v: f64| (v / tile).round() * tile;
            let pos = [snap(eye.x), self.ground_y + i as f64 * 6.0, snap(eye.z)];
            let vis = if i == 0 || self.incoming.is_some() { Visibility::Inherited } else { Visibility::Hidden };
            host.commands.entity(self.grounds[i].0).insert((Transform::from_translation(to_bevy(pos)), vis));
        }
        // Wind streaks rushing past, stronger with speed.
        let strength = if running { streak_strength(speed) } else { 0.0 };
        if let Some(mut m) = host.materials.get_mut(&self.streak_mat) {
            m.base_color = Color::srgba(1.0, 1.0, 1.0, 0.32 * strength);
        }
        let rush = (1800.0 + 2600.0 * (speed - 1.0)) * dt;
        let len = 220.0 + 420.0 * strength as f64;
        for i in 0..self.streaks.len() {
            let mut p = self.streaks[i].1;
            p.x -= rush;
            if p.x < -150.0 {
                p = self.streak_spot(false);
            }
            self.streaks[i].1 = p;
            let e = self.streaks[i].0;
            let t = Transform::from_translation(to_bevy([eye.x + p.x, eye.y + p.y, eye.z + p.z])).with_scale(Vec3::new(len as f32, 3.0, 3.0) * SCALE);
            host.commands.entity(e).insert((t, if strength > 0.01 { Visibility::Inherited } else { Visibility::Hidden }));
        }
        if !running {
            return;
        }
        // Drifting petals / sand / sparkles.
        self.mote_t += dt * 9.0;
        while self.mote_t >= 1.0 {
            self.mote_t -= 1.0;
            let c = MOTES[theme.min(2)][(self.rand() * 2.99) as usize];
            let p = [eye.x + 500.0 + self.rand() * 2600.0, eye.y - 300.0 + self.rand() * 900.0, eye.z + (self.rand() - 0.5) * 2600.0];
            let v = [-(160.0 + self.rand() * 200.0) as f32 * speed as f32, -20.0 - self.rand() as f32 * 40.0, (self.rand() as f32 - 0.5) * 80.0];
            host.particles.puff(p, v, c, 7.0 + self.rand() as f32 * 7.0, 2.4);
        }
        // The coins twinkle.
        self.glint_t += dt * 7.0;
        while self.glint_t >= 1.0 && !coins.is_empty() {
            self.glint_t -= 1.0;
            let c = coins[(self.rand() * coins.len() as f64) as usize % coins.len()];
            let p = [c[0] + (self.rand() - 0.5) * 50.0, c[1] + (self.rand() - 0.3) * 60.0, c[2] + (self.rand() - 0.5) * 50.0];
            host.particles.puff(p, [0.0, 40.0, 0.0], 0xfffbe0, 13.0, 0.35);
        }
        self.glint_t = self.glint_t.min(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::experiments::runner_gen::RunnerTrack;

    fn segments(seed: f64, n: usize) -> Vec<Segment> {
        let mut t = RunnerTrack::new(seed, 120000.0, 1000.0);
        (0..n).map(|i| t.segment(i).clone()).collect()
    }

    /// The set dressing never stands in the running space: over every floor or bridge, from the floor up to above the
    /// camera, only lintels and banners well overhead (and the trim, bridge rails and posts at the very edges) intrude.
    #[test]
    fn props_leave_the_running_space_clear() {
        for seed in [1.0, 7.0, 4242.0] {
            for seg in segments(seed, 90) {
                let props = plan_segment(&seg, seed);
                assert!(!props.is_empty());
                for b in seg.blocks.iter().filter(|b| matches!(b.kind, BlockKind::Floor | BlockKind::Bridge)) {
                    // The lane: the floor less 70 units at each edge, from just above the floor to the camera's height.
                    let lane = ([b.x0, b.top + 8.0, b.z - b.width / 2.0 + 70.0], [b.x1, b.top + 560.0, b.z + b.width / 2.0 - 70.0]);
                    for p in &props {
                        let (lo, hi) = p.bounds();
                        let overlaps = (0..3).all(|i| lo[i] < lane.1[i] && hi[i] > lane.0[i]);
                        assert!(!overlaps, "seed {seed} segment {} ({}): {p:?} stands in the lane {lane:?}", seg.index, seg.kind);
                    }
                }
            }
        }
    }

    #[test]
    fn planning_is_deterministic_and_themed() {
        let segs = segments(7.0, 45);
        for s in &segs {
            assert_eq!(plan_segment(s, 7.0), plan_segment(s, 7.0));
        }
        // Each section has its own look: palms only in the desert, cloud undersides only in the sky.
        let has = |theme: usize, f: &dyn Fn(&Prop) -> bool| segs.iter().filter(|s| s.theme == theme).flat_map(|s| plan_segment(s, 7.0)).any(|p| f(&p));
        let palm = |p: &Prop| matches!(p, Prop::Model { path, .. } if *path == PALM_TREE);
        let cloud = |p: &Prop| matches!(p, Prop::Solid { paint: Paint::Cloud, .. });
        assert!(has(1, &palm) && !has(0, &palm) && !has(2, &palm));
        assert!(has(2, &cloud) && !has(0, &cloud));
        // A gateway arch where the desert begins (its pillars are 320 wide).
        let gate = segs.iter().find(|s| s.index == THEMES[1].1).unwrap();
        assert!(plan_segment(gate, 7.0).iter().any(|p| matches!(p, Prop::Solid { size, .. } if (size[0] - 320.0).abs() < 1e-9)));
    }

    #[test]
    fn a_segment_stays_within_a_modest_prop_budget() {
        for seg in segments(99.0, 80) {
            let n = plan_segment(&seg, 99.0).len();
            let len = seg.end - seg.start;
            assert!(n as f64 <= 40.0 + len / 18.0, "segment {} ({}, {len:.0} long) has {n} props", seg.index, seg.kind);
        }
    }

    #[test]
    fn speed_widens_the_view_and_brings_the_wind() {
        assert_eq!(streak_strength(1.0), 0.0);
        assert!(streak_strength(1.3) > 0.4 && streak_strength(1.55) == 1.0);
        assert!((speed_fov(1.0) - 60.0).abs() < 1e-9 && speed_fov(1.55) > 74.0 && speed_fov(3.0) <= 76.8);
    }

    #[test]
    fn the_pyramid_points_down_with_outward_faces() {
        let m = pyramid_mesh();
        assert_eq!(m.count_vertices(), 18);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(nor)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        for t in 0..6 {
            let c = (Vec3::from(pos[t * 3]) + Vec3::from(pos[t * 3 + 1]) + Vec3::from(pos[t * 3 + 2])) / 3.0;
            let n = Vec3::from(nor[t * 3]);
            // Every face's normal points away from the solid's middle.
            assert!(n.dot(c - Vec3::new(0.0, 0.25, 0.0)) > 0.0, "face {t}");
        }
    }
}
