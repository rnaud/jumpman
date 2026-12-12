//! The two spatial games share a single dynamic mesh. Positions are in metres
//! for the ski course and tile units for the vaults. The camera never drives simulation.
use super::{
    art::*,
    scene::{Models, LAYER},
    Screen, Session,
};
use crate::experiments::XpEntity;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, RenderLayers},
    image::ImageSampler,
    mesh::PrimitiveTopology,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::collections::HashMap;

#[derive(Component)]
pub(super) struct Lens;
#[derive(Component)]
pub(super) struct Front;
#[derive(Component)]
pub(super) struct Terrain;
#[derive(Default)]
pub(super) struct World {
    pub view: Option<(Transform, Projection)>,
    pub hud: Option<Fb>,
    mesh: Option<Handle<Mesh>>,
    tiles: HashMap<&'static str, [f32; 4]>,
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
}
impl World {
    pub fn reset(&mut self) {
        self.view = None;
        self.points.clear();
        self.colors.clear();
        self.uv.clear();
        if let Some(h) = &mut self.hud {
            h.data.fill(0);
        }
    }
    pub fn front(&mut self) -> &mut Fb {
        self.hud.get_or_insert_with(|| Fb::new(640, 320))
    }
    pub fn face(&mut self, p: [Vec3; 4], c: Rgba, key: &str) {
        let [s, t, u, v] = self.tiles.get(key).copied().unwrap_or([0.5 / 512.; 4]);
        let color = Color::srgb_u8(c[0], c[1], c[2]).to_linear().to_f32_array();
        let uv = [[s, t], [u, t], [u, v], [s, v]];
        for i in [0, 1, 2, 0, 2, 3] {
            self.points.push(p[i].to_array());
            self.colors.push(color);
            self.uv.push(uv[i]);
        }
    }
    pub fn block(&mut self, p: Vec3, size: Vec3, c: Rgba) {
        self.solid(p, size, Quat::IDENTITY, c, "")
    }
    pub fn solid(&mut self, p: Vec3, size: Vec3, q: Quat, c: Rgba, key: &str) {
        let x = q * Vec3::X * size.x * 0.5;
        let y = q * Vec3::Y * size.y * 0.5;
        let z = q * Vec3::Z * size.z * 0.5;
        for (a, b, n, k) in
            [(x, z, y, 0.), (x, -z, -y, 0.5), (x, -y, z, 0.21), (x, y, -z, 0.34), (z, y, x, 0.42), (z, -y, -x, 0.32)]
        {
            let m = p + n;
            self.face([m - a - b, m + a - b, m + a + b, m - a + b], mix(c, INK, k), key);
        }
    }
    pub fn sign(&mut self, p: Vec3, w: f32, h: f32, key: &str) {
        let a = Vec3::X * w * 0.5;
        let b = Vec3::Y * h;
        self.face([p - a + b, p + a + b, p + a, p - a], [255; 4], key);
    }
    fn build(&self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; self.points.len()])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv.clone())
    }
    fn atlas(&mut self, textures: &HashMap<&'static str, Fb>) -> Image {
        let mut out = Fb::new(512, 512);
        out.rect(R::new(0, 0, 3, 3), [255; 4]);
        for (i, (&key, f)) in textures.iter().filter(|(_, f)| f.w <= 120 && f.h <= 120).take(16).enumerate() {
            let x = (i % 4 * 128 + 4) as i32;
            let y = (i / 4 * 128 + 4) as i32;
            out.blit(f, x, y, 1);
            self.tiles.insert(
                key,
                [
                    (x as f32 + 0.5) / 512.,
                    (y as f32 + 0.5) / 512.,
                    ((x + f.w) as f32 - 0.5) / 512.,
                    ((y + f.h) as f32 - 0.5) / 512.,
                ],
            );
        }
        image(out.data, 512, 512)
    }
}
fn image(data: Vec<u8>, w: u32, h: u32) -> Image {
    let mut img = Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::all(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

pub(super) fn present(
    mut commands: Commands,
    session: Option<ResMut<Session>>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Lens>>,
    mut terrain: Query<&mut Visibility, With<Terrain>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    screens: Query<&Node, (With<Screen>, Without<Front>)>,
    mut fronts: Query<(&mut Node, &ImageNode), (With<Front>, Without<Models>)>,
    state: Res<crate::shell::AppState>,
) {
    let (Some(mut session), Ok(node)) = (session, screens.single()) else { return };
    if *state != crate::shell::AppState::Playing {
        return;
    }
    let scene = &mut session.scene;
    let w = &mut scene.world;
    if w.hud.is_none() {
        return;
    }
    if let (Some((pose, lens)), Ok((mut tf, mut projection))) = (&w.view, cameras.single_mut()) {
        *tf = *pose;
        *projection = lens.clone();
    }
    // Keep the last mesh allocated while the vault map or results cover the course.
    if let Ok(mut visible) = terrain.single_mut() {
        *visible = if w.view.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    }
    if w.view.is_some() {
        if let Some(handle) = &w.mesh {
            if let Some(mut m) = meshes.get_mut(handle) {
                *m = w.build();
            }
        } else {
            let texture = images.add(w.atlas(&scene.textures));
            let mat = materials.add(StandardMaterial {
                base_color_texture: Some(texture),
                unlit: true,
                cull_mode: None,
                alpha_mode: AlphaMode::Mask(0.45),
                fog_enabled: false,
                ..default()
            });
            let mesh = meshes.add(w.build());
            commands.spawn((
                XpEntity,
                Terrain,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat),
                NoFrustumCulling,
                RenderLayers::layer(LAYER),
            ));
            w.mesh = Some(mesh);
        }
    }
    let buf = &w.hud.as_ref().unwrap().data;
    if let Ok((mut front, img)) = fronts.single_mut() {
        if front.width != node.width || front.height != node.height {
            *front = node.clone();
        }
        if let Some(mut img) = images.get_mut(&img.image) {
            if let Some(data) = img.data.as_mut() {
                data.copy_from_slice(buf);
            }
        }
    } else {
        let handle = images.add(image(buf.clone(), 640, 320));
        commands.spawn((XpEntity, Front, GlobalZIndex(37), node.clone(), ImageNode::new(handle)));
    }
}
