//! Shared vertex-coloured geometry and inventory portrait rendering.
use crate::fx::pickup_fx::Tris;
use crate::render::SCALE;
use bevy::math::{vec2, vec3};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const WHITE: u32 = 0xffffff;

#[derive(Default)]
pub(super) struct Model {
    pub(super) tris: Tris,
    pub(super) colors: Vec<[f32; 4]>,
}

impl Model {
    pub(super) fn part(&mut self, color: u32, p: Vec3, rot: Quat, draw: impl FnOnce(&mut Tris)) {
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
            self.colors.push([
                rgb[0] * shade + glint,
                rgb[1] * shade + glint,
                rgb[2] * (shade + 0.12) + glint,
                1.,
            ]);
        }
    }
    pub(super) fn oval(&mut self, c: u32, p: Vec3, r: Vec3, angle: f32) {
        self.part(c, p, Quat::from_rotation_z(angle), |t| {
            t.ellipsoid(Vec3::ZERO, r, Quat::IDENTITY, 12, 7)
        });
    }
    pub(super) fn lens(&mut self, c: u32, p: Vec3, outline: &[Vec2], depth: f32) {
        self.part(c, p, Quat::IDENTITY, |t| {
            t.lens(outline, Vec2::ZERO, depth, 0.75)
        });
    }
    pub(super) fn block(&mut self, c: u32, p: Vec3, size: Vec3, angle: f32) {
        self.box_rotated(c, p, size, Quat::from_rotation_z(angle));
    }
    pub(super) fn box_rotated(&mut self, c: u32, p: Vec3, size: Vec3, rot: Quat) {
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
    pub(super) fn lathe(&mut self, c: u32, profile: &[(f32, f32)]) {
        self.part(c, Vec3::ZERO, Quat::IDENTITY, |t| {
            for i in 0..16 {
                let at = |j: usize, (y, r): (f32, f32)| {
                    let (s, h) = (j as f32 * TAU / 16.).sin_cos();
                    vec3(s * r, y, h * r)
                };
                for pair in profile.windows(2) {
                    let (a, b, d, e) = (
                        at(i, pair[0]),
                        at(i + 1, pair[0]),
                        at(i + 1, pair[1]),
                        at(i, pair[1]),
                    );
                    t.tri(a, b, d);
                    t.tri(a, d, e);
                }
            }
        });
    }
    pub(super) fn star(&mut self, c: u32, p: Vec3, r: f32, count: usize, depth: f32) {
        let outline: Vec<_> = (0..count * 2)
            .map(|i| {
                let a = PI * i as f32 / count as f32;
                vec2(-a.sin(), a.cos()) * r * if i % 2 == 0 { 1. } else { 0.49 }
            })
            .collect();
        self.lens(c, p, &outline, depth);
    }
    pub(super) fn cross(&mut self, p: Vec3, r: f32) {
        self.block(WHITE, p, vec3(2. * r, 0.67 * r, 4.), 0.);
        self.block(WHITE, p, vec3(0.67 * r, 2. * r, 4.), 0.);
    }
    pub(super) fn bounds(&self) -> (Vec3, Vec3) {
        self.tris.pos.iter().map(|&p| Vec3::from(p)).fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        )
    }
    pub(super) fn mesh(mut self) -> Mesh {
        for p in &mut self.tris.pos {
            *p = (Vec3::from(*p) * SCALE).to_array();
        }
        self.tris
            .mesh()
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}

// Orthographic portraits are generated once as the models are built. A small depth buffer
// keeps overlapping parts in the correct order without nine extra cameras or asset files.
pub(super) const SIDE: usize = 72;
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
    pub(super) fn pixels(&self) -> Vec<u8> {
        let mut depth = vec![f32::NEG_INFINITY; SIDE * SIDE];
        let mut rgba = vec![0u8; SIDE * SIDE * 4];
        let view = Quat::from_rotation_x(0.23) * Quat::from_rotation_y(-0.22);
        let project =
            |p: [f32; 3]| (view * Vec3::from(p)) * vec3(0.58, -0.58, 1.) + vec3(36., 36., 0.);
        for (tri, cols) in self
            .tris
            .pos
            .chunks_exact(3)
            .zip(self.colors.chunks_exact(3))
        {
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
                    let color = Vec4::from(cols[0]) * (1. - s - t)
                        + Vec4::from(cols[1]) * s
                        + Vec4::from(cols[2]) * t;
                    let srgb = Color::linear_rgb(color.x, color.y, color.z)
                        .to_srgba()
                        .to_u8_array();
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
            if (y.saturating_sub(2)..=(y + 2).min(SIDE - 1)).any(|b| {
                (x.saturating_sub(2)..=(x + 2).min(SIDE - 1))
                    .any(|a| depth[b * SIDE + a].is_finite())
            }) {
                rgba[i * 4..i * 4 + 4].copy_from_slice(&[255, 249, 218, 255]);
            }
        }
        rgba
    }
}

pub(super) fn chest(lid: bool) -> Model {
    let mut m = Model::default();
    const GOLD: u32 = 0xffb21e;
    const INK: u32 = 0x20213e;
    const LIGHT: u32 = 0xffed81;
    let wood = 0xa14322;
    if lid {
        // Origin on the rear hinge. The arched planks and straps rotate as one part.
        for j in 0..9 {
            let a = (j as f32 + 0.5) * PI / 9.;
            for (x, width, r, col) in [
                (0., 133., 41., wood),
                (-46., 13., 44., GOLD),
                (46., 13., 44., GOLD),
            ] {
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
