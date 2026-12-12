//! Original, shared loot models. Each pickup is one mesh, including trim and highlights.
//! Local +Z is the presentation side. Bake a soft key light into vertex colours so the
//! same model reads in shadow, on snow, and in its tiny inventory portrait.
use super::{Kind, SCALE};
use crate::fx::pickup_fx::{heart_outline, Tris};
use bevy::math::{vec2, vec3};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const INK: u32 = 0x20213e;
const GOLD: u32 = 0xffb21e;
const LIGHT: u32 = 0xffed81;
const IVORY: u32 = 0xfff4d9;
const WHITE: u32 = 0xffffff;
const JADE: u32 = 0x00ba78;
const BLUE: u32 = 0x228cff;
const RED: u32 = 0xf33754;

#[derive(Default)]
pub(super) struct Model {
    tris: Tris,
    colors: Vec<[f32; 4]>,
}

impl Model {
    fn part(&mut self, color: u32, p: Vec3, rot: Quat, draw: impl FnOnce(&mut Tris)) {
        let first = self.tris.pos.len();
        draw(&mut self.tris);
        let rgb = Color::srgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8)
            .to_linear()
            .to_f32_array();
        let key = Vec3::new(-0.46, 0.78, 0.43);
        for i in first..self.tris.pos.len() {
            self.tris.pos[i] = (p + rot * Vec3::from(self.tris.pos[i])).to_array();
            let n = rot * Vec3::from(self.tris.nor[i]);
            self.tris.nor[i] = n.to_array();
            let shade = 0.64 + 0.44 * n.dot(key);
            let glint = n.dot(Vec3::new(-0.37, 0.54, 0.755)).max(0.).powi(24) * 0.36;
            self.colors
                .push([rgb[0] * shade + glint, rgb[1] * shade + glint, rgb[2] * (shade + 0.12) + glint, 1.]);
        }
    }
    fn oval(&mut self, c: u32, p: Vec3, r: Vec3, angle: f32) {
        self.part(c, p, Quat::from_rotation_z(angle), |t| {
            t.ellipsoid(Vec3::ZERO, r, Quat::IDENTITY, 12, 7)
        });
    }
    fn lens(&mut self, c: u32, p: Vec3, outline: &[Vec2], depth: f32) {
        self.part(c, p, Quat::IDENTITY, |t| t.lens(outline, Vec2::ZERO, depth, 0.75));
    }
    fn block(&mut self, c: u32, p: Vec3, size: Vec3, angle: f32) {
        self.box_rotated(c, p, size, Quat::from_rotation_z(angle));
    }
    fn box_rotated(&mut self, c: u32, p: Vec3, size: Vec3, rot: Quat) {
        self.part(c, p, rot, |t| {
            for (u, v, w) in [
                (Vec3::X, Vec3::Y, Vec3::Z),
                (Vec3::Y, Vec3::Z, Vec3::X),
                (Vec3::Z, Vec3::X, Vec3::Y),
            ] {
                for s in [-1., 1.] {
                    let (a, b, k) = (u * size * 0.5 * s, v * size * 0.5, w * size * 0.5 * s);
                    t.tri(k - a - b, k + a - b, k + a + b);
                    t.tri(k - a - b, k + a + b, k - a + b);
                }
            }
        });
    }
    // Revolve a profile of (height, radius) pairs, ordered bottom to top.
    fn lathe(&mut self, c: u32, profile: &[(f32, f32)]) {
        self.part(c, Vec3::ZERO, Quat::IDENTITY, |t| {
            for i in 0..16 {
                let at = |j: usize, (y, r): (f32, f32)| {
                    let (s, h) = (j as f32 * TAU / 16.).sin_cos();
                    vec3(s * r, y, h * r)
                };
                for pair in profile.windows(2) {
                    let (a, b, d, e) = (at(i, pair[0]), at(i + 1, pair[0]), at(i + 1, pair[1]), at(i, pair[1]));
                    t.tri(a, b, d);
                    t.tri(a, d, e);
                }
            }
        });
    }
    fn star(&mut self, c: u32, p: Vec3, r: f32, count: usize, depth: f32) {
        let outline: Vec<_> = (0..count * 2)
            .map(|i| {
                let a = PI * i as f32 / count as f32;
                vec2(-a.sin(), a.cos()) * r * if i % 2 == 0 { 1. } else { 0.49 }
            })
            .collect();
        self.lens(c, p, &outline, depth);
    }
    fn cross(&mut self, p: Vec3, r: f32) {
        self.block(WHITE, p, vec3(2. * r, 0.67 * r, 4.), 0.);
        self.block(WHITE, p, vec3(0.67 * r, 2. * r, 4.), 0.);
    }
    pub(super) fn bounds(&self) -> (Vec3, Vec3) {
        self.tris
            .pos
            .iter()
            .map(|&p| Vec3::from(p))
            .fold((Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)), |(lo, hi), p| {
                (lo.min(p), hi.max(p))
            })
    }
    pub(super) fn mesh(mut self) -> Mesh {
        for p in &mut self.tris.pos {
            *p = (Vec3::from(*p) * SCALE).to_array();
        }
        self.tris.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}

pub(super) fn pickup(k: Kind) -> Model {
    let mut m = Model::default();
    match k {
        Kind::Shell => {
            // Turquoise scutes, a dark seam between plates and an ivory rolled lip.
            m.lathe(0x005449, &[(-23., 0.), (-14., 43.), (10., 40.), (31., 26.), (37., 0.)]);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.;
                m.part(
                    if i % 2 == 0 { 0x51df5a } else { 0x16bd65 },
                    vec3(a.sin() * 31., 7., a.cos() * 31.),
                    Quat::from_rotation_y(a) * Quat::from_rotation_x(-0.46),
                    |t| t.ellipsoid(Vec3::ZERO, vec3(13., 20., 11.), Quat::IDENTITY, 8, 5),
                );
            }
            m.lathe(0x5def68, &[(23., 0.), (25., 29.), (36., 22.), (40., 0.)]);
            m.lathe(GOLD, &[(-33., 0.), (-23., 37.), (-18., 42.)]);
            m.lathe(IVORY, &[(-26., 35.), (-22., 49.), (-13., 51.), (-8., 46.), (-8., 37.)]);
            for s in [-1., 1.] {
                m.oval(INK, vec3(0., -18., s * 43.), vec3(19., 11., 9.), 0.);
            }
        }
        Kind::Bomb => {
            m.oval(0x313456, vec3(0., -10., 0.), Vec3::splat(39.), 0.);
            m.lathe(GOLD, &[(23., 15.), (34., 15.), (34., 0.)]);
            m.block(0x855029, vec3(7., 39., 0.), vec3(7., 24., 7.), -0.89);
            m.star(0xff6616, vec3(19., 47., 0.), 17., 6, 5.);
            m.star(LIGHT, vec3(19., 47., 6.), 10., 5, 3.);
            m.oval(0x9cbdff, vec3(-21., 10., 27.), vec3(6., 10., 3.), -0.65);
            m.star(GOLD, vec3(5., -10., 39.), 17., 4, 4.);
        }
        Kind::Flower => {
            m.block(0x0a9658, vec3(0., -19., 0.), vec3(8., 57., 8.), 0.);
            for s in [-1., 1.] {
                m.oval(0x5feb48, vec3(s * 16., -32., 0.), vec3(21., 9., 9.), s * 0.59);
            }
            for i in 0..8 {
                let a = i as f32 * PI / 4.;
                m.oval(
                    if i % 2 == 0 { 0xff4a18 } else { 0xff8317 },
                    vec3(-a.sin() * 23., 15. + a.cos() * 23., 0.),
                    vec3(11., 17., 10.),
                    a,
                );
            }
            m.oval(LIGHT, vec3(0., 15., 7.), vec3(21., 21., 11.), 0.);
            m.lens(
                0xf53712,
                vec3(0., 15., 18.),
                &[
                    vec2(1., 16.),
                    vec2(-11., 0.),
                    vec2(-8., -10.),
                    vec2(0., -13.),
                    vec2(10., -8.),
                    vec2(11., 6.),
                    vec2(4., 2.),
                ],
                3.,
            );
            m.oval(GOLD, vec3(0., 10., 21.), vec3(5., 6., 2.), 0.);
        }
        Kind::StarBurst => {
            m.star(0xe77a09, Vec3::ZERO, 56., 5, 13.);
            m.star(0xffde22, vec3(0., 0., 6.), 53., 5, 13.);
            m.star(LIGHT, vec3(0., 0., 18.), 34., 5, 4.);
            m.star(0x00cdec, vec3(0., 0., 23.), 20., 4, 6.);
        }
        Kind::Quake => {
            // A stone mallet, copper bands and a glowing fault line.
            let rot = 0.57;
            let at = |x, y, z| Quat::from_rotation_z(rot) * vec3(x, y, z);
            m.block(0x833928, at(0., -15., 0.), vec3(14., 64., 14.), rot);
            for y in [-46., -30., 0.] {
                m.block(GOLD, at(0., y, 0.), vec3(20., 7., 19.), rot);
            }
            m.block(0x564766, at(0., 21., 0.), vec3(80., 36., 36.), rot);
            for s in [-1., 1.] {
                m.block(0xff8523, at(27. * s, 21., 0.), vec3(8., 40., 40.), rot);
                m.block(0x988aa1, at(39. * s, 21., 0.), vec3(14., 43., 43.), rot);
            }
            m.lens(
                0xffda34,
                at(0., 21., 19.),
                &[
                    vec2(10., 17.),
                    vec2(-11., -1.),
                    vec2(-3., -1.),
                    vec2(-10., -17.),
                    vec2(11., 3.),
                    vec2(3., 3.),
                ],
                2.,
            );
        }
        Kind::Cap => {
            m.lathe(RED, &[(-20., 0.), (-18., 43.), (4., 43.), (23., 33.), (31., 17.), (33., 0.)]);
            m.oval(0xb81842, vec3(0., -19., 26.), vec3(46., 8., 36.), 0.);
            m.lathe(GOLD, &[(-15., 44.), (-9., 44.)]);
            m.oval(GOLD, vec3(0., 33., 0.), vec3(8., 6., 8.), 0.);
            let shield = [
                vec2(0., 19.),
                vec2(-17., 14.),
                vec2(-14., -6.),
                vec2(0., -18.),
                vec2(14., -6.),
                vec2(17., 14.),
            ];
            m.lens(LIGHT, vec3(0., 5., 42.), &shield, 4.);
            m.lens(BLUE, vec3(0., 5., 46.), &shield.map(|p| p * 0.71), 3.);
        }
        Kind::Boots => {
            // A high-top with a swept feather wing and luminous speed stripes.
            m.oval(INK, vec3(0., -30., 0.), vec3(51., 10., 23.), 0.);
            m.oval(IVORY, vec3(0., -24., 0.), vec3(52., 10., 24.), 0.);
            m.oval(BLUE, vec3(-2., -13., 0.), vec3(47., 17., 23.), -0.11);
            m.oval(0x2254d5, vec3(-17., 5., 0.), vec3(24., 31., 23.), 0.);
            m.oval(0x46ddff, vec3(-17., 30., 0.), vec3(27., 10., 26.), 0.);
            m.oval(INK, vec3(-17., 36., 0.), vec3(19., 6., 18.), 0.);
            for j in 0..3 {
                m.oval(
                    if j == 0 { LIGHT } else { GOLD },
                    vec3(-30., 15. - j as f32 * 10., 22.),
                    vec3(28. - j as f32 * 4., 7., 5.),
                    -0.58,
                );
                m.block(IVORY, vec3(4. + j as f32 * 8., -3. - j as f32 * 2., 17.), vec3(4., 14., 5.), -0.43);
            }
        }
        Kind::Heart => {
            let outline: Vec<_> = heart_outline(32).into_iter().map(|p| p * 46.).collect();
            m.lens(0xfb2054, Vec3::ZERO, &outline, 20.);
            m.cross(vec3(0., 2., 21.), 17.);
            m.oval(0xffb9c3, vec3(-23., 26., 20.), vec3(10., 4., 2.), 0.59);
        }
        Kind::OneUp => {
            // Bell mushroom with a fluted skirt and bioluminescent spots.
            m.lathe(IVORY, &[(-43., 0.), (-41., 23.), (-33., 26.), (-7., 18.), (3., 18.)]);
            m.lathe(0xffb446, &[(-13., 15.), (-7., 43.), (0., 42.)]);
            m.lathe(JADE, &[(-6., 43.), (1., 47.), (22., 37.), (38., 22.), (43., 0.)]);
            for i in 0..7 {
                let a = i as f32 * TAU / 7.;
                m.oval(0xbdff93, vec3(37. * a.sin(), 16., 37. * a.cos()), Vec3::splat(10.), 0.);
            }
            m.oval(IVORY, vec3(0., 39., 0.), vec3(13., 6., 13.), 0.);
            m.cross(vec3(0., -26., 24.), 12.);
        }
    }
    // Keep a consistent visual footprint without inflating flat objects such as the shell.
    let (lo, hi) = m.bounds();
    let scale = 104. / (hi - lo).max_element();
    for p in &mut m.tris.pos {
        *p = ((Vec3::from(*p) - (lo + hi) * 0.5) * scale).to_array();
    }
    m
}

pub(super) fn chest(lid: bool) -> Model {
    let mut m = Model::default();
    let wood = 0xa14322;
    if lid {
        // Origin on the rear hinge. The arched planks and straps rotate as one part.
        for j in 0..9 {
            let a = (j as f32 + 0.5) * PI / 9.;
            for (x, width, r, col) in [(0., 133., 41., wood), (-46., 13., 44., GOLD), (46., 13., 44., GOLD)] {
                let at = vec3(x, 9. + r * a.sin(), 42. + r * a.cos());
                m.box_rotated(col, at, vec3(width, 16., 6.), Quat::from_rotation_x(-a));
            }
        }
        m.block(GOLD, vec3(0., 5., 42.), vec3(138., 11., 89.), 0.);
        m.block(LIGHT, vec3(0., 3., 89.), vec3(28., 26., 7.), 0.);
        m.oval(INK, vec3(0., 6., 94.), Vec3::splat(6.), 0.);
        m.block(INK, vec3(0., 0., 94.), vec3(6., 11., 3.), 0.);
    } else {
        m.block(0x351834, vec3(0., -2., 0.), vec3(126., 52., 77.), 0.);
        for y in [-17., 1., 19.] {
            m.block(wood, vec3(0., y, 0.), vec3(130., 16., 80.), 0.);
        }
        for x in [-46., 46.] {
            m.block(GOLD, vec3(x, 0., 0.), vec3(13., 56., 86.), 0.);
            for y in [-15., 12.] {
                m.oval(LIGHT, vec3(x, y, 44.), Vec3::splat(4.), 0.);
            }
        }
        for y in [-26., 26.] {
            m.block(GOLD, vec3(0., y, 0.), vec3(138., 10., 90.), 0.);
        }
        m.block(INK, vec3(0., 31., 0.), vec3(120., 2., 73.), 0.);
        m.oval(0xffaa13, vec3(0., 32., 0.), vec3(46., 4., 25.), 0.);
    }
    m
}

pub(super) fn cargo() -> Model {
    let mut m = Model::default();
    m.block(0xdf5122, Vec3::ZERO, Vec3::splat(112.), 0.);
    for y in [-52., 52.] {
        m.block(INK, vec3(0., y, 0.), vec3(120., 12., 120.), 0.);
    }
    for s in [-1., 1.] {
        m.block(GOLD, vec3(s * 37., 0., 0.), vec3(12., 120., 122.), 0.);
        m.block(GOLD, vec3(0., 0., s * 37.), vec3(122., 120., 12.), 0.);
        for y in [-15., 10.] {
            for z in [-58., 58.] {
                m.block(IVORY, vec3(10. * s, y, z), vec3(29., 9., 4.), s * 0.64);
            }
        }
    }
    m
}

// Orthographic portraits are generated once as the models are built. A small depth buffer
// keeps overlapping parts in the correct order without nine extra cameras or asset files.
const SIDE: usize = 72;
impl Model {
    pub(super) fn icon(&self) -> Image {
        use bevy::asset::RenderAssetUsages;
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let mut img = Image::new(
            Extent3d {
                width: SIDE as u32,
                height: SIDE as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            self.pixels(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        img.sampler = bevy::image::ImageSampler::linear();
        img
    }
    fn pixels(&self) -> Vec<u8> {
        let mut depth = vec![f32::NEG_INFINITY; SIDE * SIDE];
        let mut rgba = vec![0u8; SIDE * SIDE * 4];
        let view = Quat::from_rotation_x(0.23) * Quat::from_rotation_y(-0.22);
        let project = |p: [f32; 3]| (view * Vec3::from(p)) * vec3(0.58, -0.58, 1.) + vec3(36., 36., 0.);
        for (tri, cols) in self.tris.pos.chunks_exact(3).zip(self.colors.chunks_exact(3)) {
            let (a, b, c) = (project(tri[0]), project(tri[1]), project(tri[2]));
            let u = (b - a).truncate();
            let v = (c - a).truncate();
            let det = u.perp_dot(v);
            if det >= -0.0001 {
                continue;
            }
            let min = a.min(b).min(c).max(Vec3::ZERO);
            let max = a.max(b).max(c).ceil().min(Vec3::splat(SIDE as f32));
            for y in min.y as usize..max.y as usize {
                for x in min.x as usize..max.x as usize {
                    let p = vec2(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                    let (s, t) = (p.perp_dot(v) / det, u.perp_dot(p) / det);
                    if s < 0. || t < 0. || s + t > 1. {
                        continue;
                    }
                    let z = a.z + (b.z - a.z) * s + (c.z - a.z) * t;
                    let i = y * SIDE + x;
                    if z <= depth[i] {
                        continue;
                    }
                    depth[i] = z;
                    let color = Vec4::from(cols[0]) * (1. - s - t) + Vec4::from(cols[1]) * s + Vec4::from(cols[2]) * t;
                    let srgb = Color::linear_rgb(color.x, color.y, color.z).to_srgba().to_u8_array();
                    rgba[i * 4..i * 4 + 4].copy_from_slice(&srgb);
                }
            }
        }
        // Pale sticker border separates dark details from a dark slot and light details from grass.
        for i in 0..depth.len() {
            if depth[i].is_finite() {
                continue;
            }
            let (x, y) = (i % SIDE, i / SIDE);
            if (y.saturating_sub(2)..=(y + 2).min(SIDE - 1))
                .any(|b| (x.saturating_sub(2)..=(x + 2).min(SIDE - 1)).any(|a| depth[b * SIDE + a].is_finite()))
            {
                rgba[i * 4..i * 4 + 4].copy_from_slice(&[255, 249, 218, 255]);
            }
        }
        rgba
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::experiments::lss_core::ALL_KINDS;

    #[test]
    fn portraits_are_distinct_and_fit_the_slot() {
        let mut seen = std::collections::HashSet::new();
        for k in ALL_KINDS {
            let model = pickup(k);
            let pixels = model.pixels();
            let mut count = 0;
            for (i, p) in pixels.chunks_exact(4).enumerate() {
                if p[3] == 0 {
                    continue;
                }
                count += 1;
                assert!(
                    (1..SIDE - 1).contains(&(i % SIDE)) && (1..SIDE - 1).contains(&(i / SIDE)),
                    "{k:?} touches the edge"
                );
            }
            assert!(count > 900 && count < 3800, "{k:?} covers {count} pixels");
            assert!(seen.insert(pixels), "{k:?} repeats an icon");
        }
    }

    #[test]
    fn props_use_one_bounded_coloured_mesh_each() {
        for model in ALL_KINDS.map(pickup).into_iter().chain([chest(false), chest(true), cargo()]) {
            assert_eq!(model.tris.pos.len(), model.colors.len());
            assert_eq!(model.tris.nor.len(), model.colors.len());
            assert!((36..7500).contains(&model.colors.len()));
            assert!(model.tris.pos.iter().flatten().all(|x| x.is_finite()));
            assert!(model.colors.iter().flatten().all(|x| x.is_finite()));
        }
    }
}

// Suspended beacons leave the landing and escape lanes passable. Local +Z
// faces the viewer, just like the pickups. Dimensions are in course units.
pub(super) fn beacon(map: usize) -> Model {
    let mut m = Model::default();
    match map {
        0 => {
            for i in 0..4 {
                let a = i as f32 * PI * 0.5;
                let rot = Quat::from_rotation_z(a);
                let blade = |x, y, z| rot * vec3(x, y, z);
                m.block(0x6b2b19, blade(0., 143., 0.), vec3(29., 292., 24.), a);
                m.block(0xe44919, blade(-35., 181., 4.), vec3(73., 194., 18.), a);
                for h in [109., 177., 245.] {
                    m.block(if h == 177. { GOLD } else { IVORY }, blade(-36., h, 16.), vec3(72., 30., 9.), a);
                }
                m.oval(GOLD, blade(0., 288., 2.), Vec3::splat(20.), 0.);
            }
            m.oval(0x642134, Vec3::ZERO, vec3(112., 112., 50.), 0.);
            m.oval(GOLD, Vec3::Z * 24., vec3(96., 96., 42.), 0.);
            m.star(RED, Vec3::Z * 71., 78., 8, 8.);
            m.oval(LIGHT, Vec3::Z * 90., vec3(30., 30., 12.), 0.);
        }
        1 => {
            m.lathe(0x612391, &[(-112., 155.), (-65., 181.), (42., 193.), (94., 148.), (127., 0.)]);
            for h in [-114., -70.] {
                m.lathe(GOLD, &[(h, 163.), (h + 12., 181.), (h + 24., 176.)]);
            }
            for i in 0..8 {
                let a = i as f32 * TAU / 8.;
                let axis = Vec3::new(a.sin(), 0., a.cos());
                let tip = if i % 2 == 0 { 178. } else { 130. };
                let rot = Quat::from_rotation_y(a);
                m.box_rotated(GOLD, axis * 183. + Vec3::Y * (tip / 2. - 20.), vec3(46., tip + 60., 28.), rot);
                m.oval(LIGHT, axis * 184. + Vec3::Y * tip, Vec3::splat(30.), 0.);
                m.oval(0x51e8ff, axis * 202. + Vec3::Y * 15., Vec3::splat(23.), 0.);
            }
            m.star(IVORY, Vec3::Z * 237., 81., 4, 16.);
            m.star(BLUE, Vec3::Z * 251., 53., 4, 12.);
        }
        _ => {
            for i in 0..6 {
                let a = i as f32 * TAU / 6.;
                let rot = Quat::from_rotation_z(a);
                m.block(0x3683e8, rot * vec3(0., 140., 0.), vec3(43., 272., 34.), a);
                m.block(0xb6fbff, rot * vec3(0., 140., 20.), vec3(22., 265., 12.), a);
                for s in [-1., 1.] {
                    m.block(0x77eaff, rot * vec3(s * 37., 190., 3.), vec3(26., 115., 24.), a - s * 0.72);
                }
                m.star(IVORY, rot * vec3(0., 275., 0.), 31., 4, 18.);
            }
            m.star(0x34ddff, Vec3::Z * 15., 152., 6, 48.);
            m.star(WHITE, Vec3::Z * 58., 95., 6, 24.);
            m.star(BLUE, Vec3::Z * 78., 66., 6, 18.);
        }
    }
    m
}
