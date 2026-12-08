//! Endless Run's world around the track: an SM64 skybox per themed section (the player's own imported panoramas: the
//! ocean sky over the grass, the dunes under the desert fort, the sea of clouds under the rainbow road), drawn on a
//! camera-centred dome with the same mapping as the course sky (`sky_dome.wesl`: horizon 48% down the image, a quarter
//! turn of pitch over 37.5% of it), cross-faded when the section changes, plus the distance fog tuned to each horizon.
//! Without the import the gradient sky of the theme stays (the runner's own palette).
use super::Host;
use crate::button_marker::LoadWithSettings;
use crate::render::{to_bevy, SCALE};
use bevy::asset::RenderAssetUsages;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The panorama per theme (`fx::sky::skybox_of` names).
pub const THEME_SKIES: [&str; 3] = ["water", "ssl", "cloud_floor"];
/// Distance fog per theme (colour, start, end in SM64 units): the colour of each panorama's horizon.
pub const THEME_FOG: [([f32; 3], f64, f64); 3] = [([0.80, 0.90, 1.0], 9000.0, 30000.0), ([0.86, 0.82, 0.70], 8000.0, 28000.0), ([0.93, 0.95, 1.0], 9000.0, 32000.0)];
/// Dome radius in SM64 units (inside the chase camera's far plane).
const RADIUS: f32 = 52000.0;

/// The panorama coordinate of a view direction (yaw about +y measured like the shader: `atan2(x, -z)`).
pub fn dome_uv(dir: Vec3) -> Vec2 {
    let yaw = dir.x.atan2(-dir.z);
    let elev = dir.y.clamp(-1.0, 1.0).asin();
    Vec2::new(yaw / TAU + 0.5, (0.48 - elev / FRAC_PI_2 * 0.375).clamp(0.002, 0.998))
}

/// A unit sphere seen from inside whose UVs follow [`dome_uv`] (a seam column is duplicated so u runs 0..1).
pub fn dome_mesh(cols: u32, rows: u32) -> Mesh {
    let mut pos = vec![];
    let mut uv = vec![];
    let mut nor = vec![];
    for r in 0..=rows {
        let elev = -FRAC_PI_2 + PI * r as f32 / rows as f32;
        for c in 0..=cols {
            let yaw = -PI + TAU * c as f32 / cols as f32;
            let d = Vec3::new(yaw.sin() * elev.cos(), elev.sin(), -yaw.cos() * elev.cos());
            pos.push(d.to_array());
            nor.push((-d).to_array());
            let mut t = dome_uv(d);
            // The seam: atan2 folds both ends onto -pi.
            t.x = c as f32 / cols as f32;
            uv.push(t.to_array());
        }
    }
    let mut idx = vec![];
    let w = cols + 1;
    for r in 0..rows {
        for c in 0..cols {
            let (a, b, d, e) = (r * w + c, r * w + c + 1, (r + 1) * w + c, (r + 1) * w + c + 1);
            idx.extend_from_slice(&[a, d, b, b, d, e]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

pub struct RunWorld {
    /// The opaque dome (the theme on show) and the blended one just inside it (the next theme fading in).
    domes: [(Entity, Handle<StandardMaterial>); 2],
    skies: [Option<Handle<Image>>; 3],
    shown: Option<usize>,
    incoming: Option<usize>,
    fade: f32,
}

impl RunWorld {
    pub fn spawn(host: &mut Host) -> Self {
        let skies = THEME_SKIES.map(|n| {
            let path = format!("extracted/textures/skyboxes/{n}.png");
            host.asset_root.exists(&path).then(|| {
                host.assets.load_builder_with_settings(path, |s: &mut bevy::image::ImageLoaderSettings| {
                    s.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
                        address_mode_u: bevy::image::ImageAddressMode::Repeat,
                        address_mode_v: bevy::image::ImageAddressMode::ClampToEdge,
                        ..bevy::image::ImageSamplerDescriptor::linear()
                    });
                })
            })
        });
        let mesh = host.meshes.add(dome_mesh(48, 24));
        let domes = [0, 1].map(|i| {
            let mat = host.materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, cull_mode: None, alpha_mode: if i == 0 { AlphaMode::Opaque } else { AlphaMode::Blend }, ..default() });
            let e = host.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_scale(Vec3::splat(RADIUS * SCALE)), Visibility::Hidden, bevy::light::NotShadowCaster));
            (e, mat)
        });
        Self { domes, skies, shown: None, incoming: None, fade: 0.0 }
    }

    /// Whether the player's import has the panorama for `theme`.
    pub fn has_sky(&self, theme: usize) -> bool {
        self.skies.get(theme).is_some_and(|s| s.is_some())
    }

    /// Follow the camera and cross-fade to `theme`'s panorama.
    pub fn update(&mut self, host: &mut Host, eye: DVec3, theme: usize, dt: f64) {
        match self.shown {
            None => {
                self.set_sky(host, 0, theme, 1.0);
                self.shown = Some(theme);
            }
            Some(s) if s != theme && self.incoming != Some(theme) => {
                self.set_sky(host, 1, theme, 0.0);
                self.incoming = Some(theme);
                self.fade = 0.0;
            }
            _ => {}
        }
        if let Some(t) = self.incoming {
            self.fade = (self.fade + dt as f32 * 0.7).min(1.0);
            if self.fade >= 1.0 {
                self.set_sky(host, 0, t, 1.0);
                self.shown = Some(t);
                self.incoming = None;
            } else if let Some(mut m) = host.materials.get_mut(&self.domes[1].1) {
                m.base_color = Color::srgba(1.0, 1.0, 1.0, self.fade);
            }
        }
        let pos = to_bevy([eye.x, eye.y, eye.z]);
        let vis = [self.shown.is_some_and(|t| self.has_sky(t)), self.incoming.is_some_and(|t| self.has_sky(t))];
        for (i, (e, _)) in self.domes.iter().enumerate() {
            let scale = RADIUS * SCALE * if i == 0 { 1.0 } else { 0.97 };
            host.commands.entity(*e).insert((Transform::from_translation(pos).with_scale(Vec3::splat(scale)), if vis[i] { Visibility::Inherited } else { Visibility::Hidden }));
        }
    }

    fn set_sky(&mut self, host: &mut Host, dome: usize, theme: usize, alpha: f32) {
        let img = self.skies[theme].clone();
        if let Some(mut m) = host.materials.get_mut(&self.domes[dome].1) {
            m.base_color_texture = img;
            m.base_color = Color::srgba(1.0, 1.0, 1.0, alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dome_maps_like_the_course_sky() {
        // Straight ahead at the horizon is 48% down; straight up clamps near the top, straight down near the bottom.
        assert!((dome_uv(Vec3::NEG_Z).y - 0.48).abs() < 1e-5);
        assert!((dome_uv(Vec3::NEG_Z).x - 0.5).abs() < 1e-5);
        assert!(dome_uv(Vec3::Y).y < 0.11 && dome_uv(Vec3::NEG_Y).y > 0.85);
        // A quarter turn right is a quarter of the image on.
        assert!((dome_uv(Vec3::X).x - 0.75).abs() < 1e-5);
        let m = dome_mesh(8, 4);
        assert_eq!(m.count_vertices(), 9 * 5);
    }
}
