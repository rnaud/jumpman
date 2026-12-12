//! Imported assets stay in the player's data directory. The UI and private orthographic
//! camera share 640 x 320 board coordinates, including the letterbox on wide phones.
use super::{art::*, ExperimentId, Screen, Session};
use crate::{
    content::{AvailableContent, Game},
    experiments::{
        foes::{Pose, Species, Src},
        foes_view::{self, FoeBoard, FoeItem},
        XpEntity,
    },
    render::{
        object_view::{spawn_model, AnimRig},
        AssetRoot, SCALE,
    },
    shell::{retro::select, AppState, Character},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{visibility::RenderLayers, ClearColorConfig, RenderTarget, ScalingMode},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
    render::render_resource::TextureFormat,
};
use std::collections::{HashMap, HashSet};

pub(super) const LAYER: usize = 9;
const UNIT: f32 = 0.04;
fn position(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new((x - 320.) * UNIT, (160. - y) * UNIT, z)
}

#[derive(Component, Clone)]
pub(super) struct Animator;
#[derive(Component)]
pub(super) struct Models;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Prop {
    Goomba,
    Thwomp,
    Boo,
    Star,
    Key,
    Bomb,
    Penguin,
    Chest,
    Lid,
    Fish,
    Mine,
    Ring,
    Palm,
    Coin,
    Platform,
}
impl Prop {
    // Model path, nominal span and vertical origin in the exporter’s units.
    fn spec(self) -> (&'static str, f32, f32) {
        match self {
            Self::Chest => ("actors/treasure_chest/treasure_chest_base_geo.glb", 1.83, 0.38),
            Self::Lid => ("actors/treasure_chest/treasure_chest_lid_geo.glb", 1.83, -0.17),
            Self::Fish => ("actors/cyan_fish/cyan_fish_geo.glb", 2.76, 0.),
            Self::Mine => ("actors/water_mine/water_mine_geo.glb", 1.2, 0.),
            Self::Ring => ("actors/water_ring/water_ring_geo.glb", 5.27, 0.),
            Self::Palm => ("actors/tree/palm_tree_geo.glb", 5.12, 0.5),
            Self::Coin => ("actors/coin/yellow_coin_no_shadow_geo.glb", 0.64, 0.5),
            Self::Platform => ("actors/checkerboard_platform/checkerboard_platform_geo.glb", 5.11, 0.),
            Self::Goomba => ("actors/goomba/goomba_geo.glb", 0.85, 0.48),
            Self::Thwomp => ("actors/thwomp/thwomp_geo.glb", 3.3, 0.5),
            Self::Boo => ("actors/boo/boo_geo.glb", 1.6, 0.),
            Self::Star => ("actors/star/star_geo.glb", 1.26, 0.),
            Self::Key => ("actors/bowser_key/bowser_key_geo.glb", 4.6, 0.),
            Self::Bomb => ("actors/bobomb/black_bobomb_geo.glb", 1.1, 0.44),
            Self::Penguin => ("actors/penguin/penguin_geo.glb", 1.1, 0.46),
        }
    }
}
struct Pool {
    entities: Vec<Entity>,
    placements: Vec<Transform>,
}

#[derive(Default)]
pub(super) struct Scene {
    who: Option<Character>,
    slot: Option<select::Slot>,
    initialized: bool,
    pub(super) hero: Option<(Transform, f32)>,
    props: HashMap<Prop, Pool>,
    available: HashSet<Species>,
    foes: Vec<FoeItem>,
    pub world: super::world::World,
    pub textures: HashMap<&'static str, Fb>,
}

fn png(path: &std::path::Path) -> Option<Fb> {
    let bytes = std::fs::read(path).ok()?;
    let image = Image::from_buffer(
        &bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::nearest(),
        RenderAssetUsages::default(),
    )
    .ok()?;
    let rgba = image.try_into_dynamic().ok()?.to_rgba8();
    Some(Fb { w: rgba.width() as i32, h: rgba.height() as i32, data: rgba.into_raw() })
}

impl Scene {
    pub(super) fn select(&mut self, who: crate::characters::Character) {
        self.who = Some(Character::from_theirs(who));
    }
    fn load(&mut self, root: &AssetRoot, content: &AvailableContent, id: ExperimentId) {
        use Prop::*;
        let extra: &[Prop] = match id {
            ExperimentId::TreasureDive => &[Chest, Lid, Fish, Mine, Ring, Coin],
            ExperimentId::Skyhook => &[Palm, Platform, Coin],
            _ => &[],
        };
        for prop in [Goomba, Thwomp, Boo, Star, Key, Bomb, Penguin].into_iter().chain(extra.iter().copied()) {
            if root.exists(prop.spec().0) {
                self.props.insert(prop, Pool { entities: vec![], placements: vec![] });
            }
        }
        let mut add = |key, path: String| {
            if path.starts_with("../public/mk64/") && !content.has(Game::Mk64) {
                return;
            }
            if let Some(img) = png(&root.0.join(path)) {
                self.textures.insert(key, img);
            }
        };
        use ExperimentId::*;
        let skies: &[&'static str] = match id {
            TreasureDive => &["water", "wdw", "bbh", "ccm"],
            Skyhook => &["clouds", "ssl", "bits", "bitfs"],
            Avalanche => &["ccm", "bitfs", "water", "bbh", "clouds"],
            EchoHeist => &["bbh", "wdw", "bits", "clouds", "bitfs", "bidw"],
            Starbreaker => &["bits", "clouds", "bitfs", "wdw"],
            _ => &["bitfs", "ccm", "bbh", "bidw"],
        };
        for &sky in skies {
            add(sky, format!("extracted/textures/skyboxes/{sky}.png"));
        }
        if id == TreasureDive {
            for (key, part) in [("root", "base"), ("leaf", "lower_center"), ("tip", "tip")] {
                add(key, format!("extracted/actors/seaweed/seaweed_{part}.rgba16.png"));
            }
        }
        if id == Skyhook {
            add("grass", "../public/mk64/gLRTextureGrass11.png".into());
        }
        if id == Avalanche {
            add("crate", "extracted/actors/breakable_box/cork_box_surface.rgba16.png".into());
            add("pine", "extracted/actors/tree/snowy_pine_tree.rgba16.png".into());
            add("spruce", "extracted/actors/tree/pine_tree.rgba16.png".into());
            add("stone", "extracted/actors/thwomp/thwomp_surface.rgba16.png".into());
            add("grass", "../public/mk64/gLRTextureGrass11.png".into());
            add("checks", "../public/mk64/gLRTextureCheckerboardBlueGray.png".into());
            for (i, key) in ["flame0", "flame1", "flame2", "flame3"].into_iter().enumerate() {
                add(key, format!("extracted/actors/flame/flame_{}.ia16.png", i * 2));
            }
            // Frappe Snowland's billboard is two adjacent half-width textures.
            if content.has(Game::Mk64) {
                let half = |i| png(&root.0.join(format!("../public/mk64/prop-frappe-snowland-{i}.png")));
                if let (Some(left), Some(right)) = (half(0), half(1)) {
                    let mut fir = Fb::new(left.w + right.w, left.h.max(right.h));
                    fir.blit(&left, 0, 0, 1);
                    fir.blit(&right, left.w, 0, 1);
                    self.textures.insert("fir", fir);
                }
            }
        } else {
            add("stone", "extracted/actors/thwomp/thwomp_surface.rgba16.png".into());
            add("crate", "extracted/actors/breakable_box/cork_box_surface.rgba16.png".into());
            add("tile", "../public/mk64/gLRTextureCheckerboardBlueGray.png".into());
            if matches!(id, EchoHeist | DungeonChain) {
                for (i, key) in ["flame0", "flame1", "flame2", "flame3"].into_iter().enumerate() {
                    add(key, format!("extracted/actors/flame/flame_{}.ia16.png", i * 2));
                }
            }
            for item in ["red-shell", "triple-green-shell", "thunder-bolt", "blue-shell", "mushroom", "boo", "star"] {
                add(item, format!("../public/mk64/hud-item-{item}.png"));
            }
            if id == DungeonChain && content.has(Game::Oot) {
                if let Some(icons) = crate::link::icons::RealIcons::load(&root.0) {
                    for key in ["bomb", "boss_key"] {
                        if let Some((w, h, data)) = icons.pixels(key) {
                            self.textures.insert(key, Fb { w: w as i32, h: h as i32, data });
                        }
                    }
                }
            }
        }
    }
    pub fn clear(&mut self) {
        self.world.reset();
        self.hero = None;
        self.foes.clear();
        for pool in self.props.values_mut() {
            pool.placements.clear()
        }
    }
    pub fn draw(&self, f: &mut Fb, key: &str, r: R) -> bool {
        let Some(src) = self.textures.get(key) else { return false };
        for y in r.y.max(0)..(r.y + r.h).min(f.h) {
            let v = (y - r.y) * src.h / r.h;
            for x in r.x.max(0)..(r.x + r.w).min(f.w) {
                f.px(x, y, src.get((x - r.x) * src.w / r.w, v));
            }
        }
        true
    }
    pub fn sky(&self, f: &mut Fb, key: &str, top: i32, h: i32, scroll: i32) -> bool {
        let Some(src) = self.textures.get(key) else { return false };
        // The middle band of the skybox spans the horizon. Wrap a full turn at the original seam.
        for y in 0..h {
            let v = (src.h * (if h < 160 { 76 + y * 55 / h } else { 38 + y * 130 / h })) / 248;
            for x in 0..640 {
                let u = ((x + scroll).rem_euclid(1280) * src.w) / 1280;
                f.px(x, y + top, src.get(u, v));
            }
        }
        true
    }
    pub fn player(&mut self, x: f32, feet: f32, h: f32, yaw: f32, lean: f32, jump: f32) -> bool {
        let Some(who) = self.who else { return false };
        // Keep the taller adult rig within one cell even in the sword-out stance.
        let fit = match who {
            Character::AdultLink => 0.59,
            Character::YoungLink => 0.92,
            Character::Bowser => 1.22,
            _ => 1.,
        };
        let size = select::model_scale(who, h * UNIT * fit);
        self.hero = Some((
            Transform::from_translation(position(x, feet, 7.))
                .with_rotation(Quat::from_rotation_z(lean) * Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(size)),
            jump,
        ));
        true
    }
    // Rotate around the body center. The roster's normal origin is at the feet.
    pub fn rider(&mut self, point: Vec2, height: f32, yaw: f32, roll: f32, pose: f32) -> bool {
        if !self.player(point.x, point.y, height, yaw, roll, pose) {
            return false;
        }
        if let Some((tf, _)) = &mut self.hero {
            tf.translation -= Quat::from_rotation_z(roll) * Vec3::Y * height * UNIT * 0.47;
        }
        true
    }
    pub fn actor(&mut self, p: Vec3, h: f32, rotation: Quat, jump: f32) {
        if self.player(0., 0., h / UNIT, 0., 0., jump) {
            if let Some((t, _)) = &mut self.hero {
                t.translation = p;
                t.rotation = rotation;
            }
        }
    }
    pub fn object(&mut self, kind: Prop, at: Vec3, span: f32, yaw: f32) -> bool {
        let Some(pool) = self.props.get_mut(&kind) else { return false };
        let (_, size, offset) = kind.spec();
        pool.placements.push(
            Transform::from_translation(at - Vec3::Y * span * offset)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(span / size)),
        );
        true
    }
    pub fn monster(&mut self, id: u32, species: Species, p: Vec3, r: f32, age: f32) -> bool {
        if !self.foe(id, species, 0., 0., r / UNIT, age) {
            return false;
        }
        let item = self.foes.last_mut().unwrap();
        item.pos = p + Vec3::Y * (item.pos.y - 160. * UNIT);
        true
    }
    pub fn prop(&mut self, prop: Prop, x: f32, y: f32, span: f32, yaw: f32) -> bool {
        let Some(pool) = self.props.get_mut(&prop) else { return false };
        let (_, size, offset) = prop.spec();
        let (dx, rotation) = if prop == Prop::Lid {
            (-0.415 * span * yaw.sin(), Quat::IDENTITY)
        } else if prop == Prop::Platform {
            (0., Quat::from_rotation_x(0.32))
        } else if prop == Prop::Key {
            (-span * 0.21, Quat::from_rotation_z(-0.77))
        } else {
            (0., Quat::IDENTITY)
        };
        pool.placements.push(
            Transform::from_translation(position(
                x + dx,
                y + span * offset,
                if prop == Prop::Lid { 2. - 0.415 * span * yaw.cos() * UNIT } else { 2. },
            ))
            .with_rotation(rotation * Quat::from_rotation_y(yaw))
            .with_scale(Vec3::splat(UNIT * span / size)),
        );
        true
    }
    pub fn foe(&mut self, id: u32, species: Species, x: f32, y: f32, r: f32, age: f32) -> bool {
        if !self.available.contains(&species) {
            return false;
        }
        // These rigs use course hurt boxes. The Octorok origin is above the tentacles,
        // while the Grublin's feet sit on the origin.
        let (y, r) = match species {
            Species::Octorok => (y - 1.34 * r, 0.43 * r),
            Species::Grublin => (y, 1.34 * r),
            Species::Snippet => (y - 0.58 * r, 1.18 * r),
            _ => (y, r),
        };
        self.foes.push(FoeItem {
            id,
            species,
            pos: position(x, y, 0.),
            yaw: 0.25 * (age * 2. + id as f32).sin(),
            radius: r * UNIT / SCALE,
            pose: Pose::Idle,
            pulse: 1.,
            age,
        });
        true
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sync(
    mut commands: Commands,
    session: Option<ResMut<Session>>,
    state: Res<AppState>,
    screen: Query<&Node, (With<Screen>, Without<Models>)>,
    mut overlay: Query<&mut Node, With<Models>>,
    mut board: ResMut<FoeBoard>,
    assets: Res<AssetServer>,
    root: Res<AssetRoot>,
    content: Res<AvailableContent>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    time: Res<Time>,
    (mut players, mut rigs, mut vis, mut transforms): (
        Query<&mut AnimationPlayer, With<Animator>>,
        Query<&mut AnimRig>,
        Query<&mut Visibility>,
        Query<&mut Transform>,
    ),
) {
    let (Some(mut session), Ok(node)) = (session, screen.single()) else { return };
    let id = session.id;
    let scene = &mut session.scene;
    if !scene.initialized {
        scene.initialized = true;
        scene.load(&root, &content, id);
        for species in crate::experiments::foes::SPECIES {
            let have = match species.src() {
                Src::Glb(name) => content.has(Game::Oot) && root.exists(&format!("{}/{name}.glb", foes_view::GLB_DIR)),
                Src::Bk(name) => content.has(Game::Bk) && crate::bk_enemies::model_path(&root.0, name).is_file(),
            };
            if have {
                scene.available.insert(species);
            }
        }
        let target = images.add(Image::new_target_texture(1280, 640, TextureFormat::Rgba8UnormSrgb, None));
        commands.spawn((XpEntity, Models, GlobalZIndex(36), node.clone(), ImageNode::new(target.clone())));
        commands.spawn((
            XpEntity,
            super::world::Lens,
            Camera3d::default(),
            Camera { order: -4, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            RenderTarget::Image(target.into()),
            Msaa::Off,
            Tonemapping::None,
            DebandDither::Disabled,
            AmbientLight { color: Color::WHITE, brightness: 900., ..default() },
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::Fixed { width: 640. * UNIT, height: 320. * UNIT },
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_xyz(0., 0., 20.),
            RenderLayers::layer(LAYER),
        ));
        if let Some(who) = scene.who {
            match select::spawn_actor(
                who,
                &mut default(),
                &mut commands,
                &mut meshes,
                &mut mats,
                &mut images,
                &mut graphs,
                &assets,
                &root,
                RenderLayers::layer(LAYER),
                Animator,
            ) {
                Ok(slot) => {
                    commands.entity(slot.root).insert((XpEntity, Visibility::Hidden));
                    scene.slot = Some(slot);
                }
                Err(e) => {
                    warn!("Arcade character {who:?}: {e}");
                    scene.who = None
                }
            }
        }
    }
    if let Ok(mut ui) = overlay.single_mut() {
        if ui.width != node.width || ui.height != node.height {
            *ui = node.clone();
        }
    }
    board.layer = Some(LAYER);
    board.items.extend_from_slice(&scene.foes);
    if *state != AppState::Playing {
        return;
    }
    if let Some(slot) = scene.slot.as_mut() {
        if let Ok(mut v) = vis.get_mut(slot.root) {
            *v = if scene.hero.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        }
        if let Some((pose, jump)) = scene.hero {
            if let Ok(mut tf) = transforms.get_mut(slot.root) {
                *tf = pose;
            }
            slot.pose(time.delta_secs().min(0.075), jump > 0., jump, false, &mut players, &mut rigs, &mut meshes, &mut vis);
        }
    }
    for (kind, pool) in &mut scene.props {
        for (j, &e) in pool.entities.iter().enumerate() {
            let Some(pose) = pool.placements.get(j) else {
                if let Ok(mut v) = vis.get_mut(e) {
                    *v = Visibility::Hidden;
                }
                continue;
            };
            if let Ok(mut tf) = transforms.get_mut(e) {
                *tf = *pose;
            }
            if let Ok(mut v) = vis.get_mut(e) {
                *v = Visibility::Inherited;
            }
        }
        for &pose in pool.placements.iter().skip(pool.entities.len()) {
            let e = spawn_model(&mut commands, &assets, &root, kind.spec().0, true).insert((XpEntity, pose)).id();
            foes_view::isolate(&mut commands, e, LAYER);
            pool.entities.push(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::experiments::pocket::{Input, Session};

    #[test]
    fn all_boards_drive_the_selected_model_and_clear_it_at_results() {
        for game in [
            ExperimentId::Starbreaker,
            ExperimentId::DungeonChain,
            ExperimentId::EchoHeist,
            ExperimentId::Avalanche,
            ExperimentId::TreasureDive,
            ExperimentId::Skyhook,
        ] {
            let mut session = Session::new(game);
            session.scene.who = Some(Character::Banjo);
            session.scene.available.extend(crate::experiments::foes::SPECIES);
            if matches!(game, ExperimentId::TreasureDive | ExperimentId::Skyhook) {
                session.advance(0.04, Input { press: true, ..default() });
            }
            session.render();
            let (hero, _) = session.scene.hero.expect("board should position the selected rig");
            assert!(hero.translation.is_finite() && hero.scale.x > 0.);
            if matches!(game, ExperimentId::EchoHeist | ExperimentId::Avalanche) {
                assert!(session.scene.world.view.is_some());
            } else {
                assert_eq!(
                    hero.scale.x,
                    select::model_scale(
                        Character::Banjo,
                        match game {
                            ExperimentId::TreasureDive => 46. * UNIT,
                            ExperimentId::Skyhook => 47. * UNIT,
                            _ => 39. * UNIT,
                        }
                    )
                );
            }
            assert!(!session.scene.foes.is_empty());
            session.fx.end = Some(true);
            session.render();
            assert!(session.scene.hero.is_none() && session.scene.foes.is_empty());
            session.advance(1., Input { press: true, ..default() });
            session.render();
            assert_eq!(session.scene.who, Some(Character::Banjo));
            assert!(session.scene.hero.is_some());
        }
    }

    #[test]
    fn base_import_keeps_monsters_and_key_when_optional_games_are_missing() {
        let mut session = Session::new(ExperimentId::DungeonChain);
        for prop in [Prop::Goomba, Prop::Penguin, Prop::Boo, Prop::Key] {
            session.scene.props.insert(prop, Pool { entities: vec![], placements: vec![] });
        }
        session.render();
        assert!(session.scene.foes.is_empty());
        assert!(session.scene.props.values().all(|p| !p.placements.is_empty()));
        session.fx.end = Some(false);
        session.render();
        assert!(session.scene.props.values().all(|p| p.placements.is_empty()));
    }
}
