//! Last Star Standing presentation: the render sync (pickups, shots, blasts and the Blight wall
//! as shared meshes), the HUD (health, inventory, alive count, zone timer, minimap,
//! elimination feed, name tags), the spectate bar and the end-of-match card, all on `bevy_ui`.
//!
//! The experiment (`lss.rs`) owns the rules and the Mario bodies; it talks to this module only
//! through the [`LssBridge`] resource (render lists and HUD numbers one way, button presses the
//! other). Pickups, shots and rings are pooled entities that are only ever moved and hidden;
//! far-away pickups are culled by the experiment.
mod loot;
mod feedback;
mod sightline;
pub use feedback::Impact;

use crate::button_marker::{Button, BorderRadius};
use super::lss_core::*;
use super::swarm_core::clock;
use super::XpEntity;
use crate::camera::MainCamera;
use crate::render::drape::Drape;
use crate::render::SCALE;
use crate::safe_area::SafeArea;
use crate::shell::theme::*;
use crate::shell::{AppState, ReturnToMenu};
use crate::touch::{ModeButtons, TouchControls, MARGIN_X, MARGIN_Y, PAUSE_SIZE, PAUSE_TOP};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::asset::RenderAssetUsages;

/// One thing to draw: `kind == 0` hides the slot.
#[derive(Clone, Copy, Default, Debug)]
pub struct RItem {
    pub kind: u8,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub aux: f32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct SlotView {
    /// 0 = empty, else `Kind` index + 1.
    pub kind: u8,
    pub rarity: u8,
    pub ammo: u8,
    pub cooldown: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Hud {
    pub hp: f32,
    pub shield: f32,
    pub alive: u32,
    pub total: u32,
    pub kills: u32,
    pub secs: f32,
    pub phase: u8,
    /// 0 landing, 1 hold, 2 shrink, 3 final.
    pub stage: u8,
    pub zone_secs: f32,
    /// Distance in SM64 units from the player to the centre of the next safe circle.
    pub zone_dist: f32,
    pub outside: bool,
    pub dropping: bool,
    pub quake: u8,
    pub boost: bool,
    pub hint: bool,
    pub god: bool,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct MapView {
    pub arena: [f32; 3],
    pub cur: [f32; 3],
    pub next: [f32; 3],
    pub me: [f32; 2],
    pub show_next: bool,
}

#[derive(Clone, Debug)]
pub struct FeedLine {
    pub text: String,
    pub age: f32,
    pub mine: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Tag {
    pub id: usize,
    pub pos: Vec3,
    pub hp: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    /// You are out but the match goes on.
    Out,
    /// You won.
    Win,
    /// The match ended without you.
    End,
}

#[derive(Clone, Debug)]
pub struct Card {
    pub kind: CardKind,
    pub place: u32,
    pub total: u32,
    pub kills: u32,
    pub secs: f32,
    pub best_place: u32,
    pub wins: u32,
    pub streak: u32,
    pub longest: u32,
    pub new_best: bool,
    pub winner: String,
    pub can_spectate: bool,
    /// Difficulty for the next match (0 easy, 1 normal, 2 hard).
    pub difficulty: u8,
    /// Caps this match unlocked, the next one to earn, and the cap you wear.
    pub unlocks: Vec<String>,
    pub next_unlock: String,
    pub cap: String,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct ZoneVis {
    pub cur: [f32; 3],
    pub next: [f32; 3],
    pub show_next: bool,
    pub base_y: f32,
    pub active: bool,
}

#[derive(Resource, Default)]
pub struct LssBridge {
    pub active: bool,
    pub hud: Hud,
    pub slots: [SlotView; 3],
    pub map: MapView,
    pub feed: Vec<FeedLine>,
    pub tags: Vec<Tag>,
    pub names: Vec<String>,
    pub pickups: Vec<RItem>,
    pub viewer: Vec3,
    pub stage: usize,
    pub landmark: Option<Vec3>,
    pub trail: Option<[Vec3;3]>,
    pub vent: Option<f32>,
    pub closing: bool,
    pub victory: Option<f32>,
    pub knockout: Option<(f32, String)>,
    pub impacts: Vec<Impact>,
    pub preview: Preview,
    pub shots: Vec<RItem>,
    pub rings: Vec<RItem>,
    pub zone: ZoneVis,
    pub card: Option<Card>,
    pub card_gen: u32,
    pub card_ready: bool,
    pub spectate: Option<String>,
    pub time: f32,
    // From the UI, applied by the experiment.
    pub slot_press: [bool; 3],
    pub intro: bool,
    pub dodge: bool,
    pub swap: bool,
    pub lock: Option<usize>,
    pub target: Option<usize>,
    pub duel: bool,
    pub markers: [Option<[f32; 3]>; 3],
    pub banner: String,
    pub action: String,
    pub retry: bool,
    pub spectate_start: bool,
    pub spec_step: i8,
    pub diff_press: bool,
    pub cap_press: bool,
    /// The player's cap and overalls colours while the mode runs (`lss_unlocks::dress_player`).
    pub player_cap: Option<(u32, u32)>,
}

impl LssBridge {
    pub fn reset(&mut self, names: Vec<String>) {
        let fill = |v: &mut Vec<RItem>, n: usize| {
            v.clear();
            v.resize(n, RItem::default());
        };
        fill(&mut self.pickups, PICKUP_SLOTS);
        fill(&mut self.shots, SHOT_SLOTS);
        fill(&mut self.rings, RING_SLOTS);
        self.names = names;
        self.feed.clear();
        self.preview = Preview::default();
        self.impacts.clear();
        self.victory = None;
        self.knockout = None;
        self.closing = false;
        self.landmark = None;
        self.trail = None;
        self.vent = None;
        self.tags.clear();
        self.card = None;
        self.card_gen = self.card_gen.wrapping_add(1);
        self.card_ready = false;
        self.spectate = None;
        self.slot_press = [false; 3];
        self.intro = false;
        self.dodge = false;
        self.swap = false;
        self.lock = None;
        self.target = None;
        self.duel = false;
        self.cap_press = false;
        self.markers = [None; 3];
        self.banner.clear();
        self.action.clear();
        self.retry = false;
        self.spectate_start = false;
        self.spec_step = 0;
        self.diff_press = false;
        self.hud = Hud::default();
        self.slots = [SlotView::default(); 3];
    }
}

pub struct LssViewPlugin;

impl Plugin for LssViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LssBridge>().init_resource::<Pools>().init_resource::<UiState>().add_systems(
            Update,
            (sync_render, manage_ui, read_input, arena_controls, touch_actions, update_hud, loot_hud, update_map, update_spec, update_tags, card_input, feedback::impacts, feedback::celebration, overlay_display).chain().after(super::run_frame).run_if(|b: Res<LssBridge>| b.active),
        );
        app.add_systems(Update, feedback::lighting.after(super::run_frame));
        app.add_systems(PostUpdate, sightline::clear_view.after(bevy::transform::TransformSystems::Propagate));
        app.add_systems(Update, cleanup.after(super::run_frame).run_if(|b: Res<LssBridge>| !b.active));
        app.add_systems(Update, super::lss_unlocks::dress_player.after(super::run_frame));
    }
}

// ---------------------------------------------------------------------------------------------
// Colours and kinds
// ---------------------------------------------------------------------------------------------

pub fn kind_color(k: Kind) -> Color {
    match k {
        Kind::Shell => hex(0x4cd964),
        Kind::Bomb => hex(0x2a2a33),
        Kind::Flower => hex(0xff8a1f),
        Kind::StarBurst => hex(0xffe14a),
        Kind::Quake => hex(0xb5651d),
        Kind::Cap => hex(0xe5302a),
        Kind::Boots => hex(0x4aa8ff),
        Kind::Heart => hex(0xff5c8a),
        Kind::OneUp => hex(0x57e36a),
    }
}

pub fn rarity_color(r: u8) -> Color {
    match r {
        0 => hex(0xdfe6f5),
        1 => hex(0x4aa8ff),
        _ => hex(0xd36cff),
    }
}

/// Distinct cap colours for the field (hue steps by the golden angle).
pub fn cap_color(i: usize) -> u32 {
    let h = (i as f32 * 137.508) % 360.0;
    let (s, v) = if i % 3 == 0 { (0.85, 0.95) } else if i % 3 == 1 { (0.65, 0.9) } else { (0.95, 0.75) };
    let c = Color::hsv(h, s, v).to_srgba();
    ((c.red * 255.0) as u32) << 16 | ((c.green * 255.0) as u32) << 8 | (c.blue * 255.0) as u32
}

fn kind_of(k: u8) -> Option<Kind> {
    k.checked_sub(1).and_then(|i| ALL_KINDS.get(i as usize).copied())
}

// ---------------------------------------------------------------------------------------------
// World sync
// ---------------------------------------------------------------------------------------------

#[derive(Component)]
struct Pooled;

struct Shared {
    item_mesh: [Handle<Mesh>; 9],
    item_mat: Handle<StandardMaterial>,
    icons: [Handle<Image>; 9],
    ring: Handle<Mesh>,
    halo: Handle<Mesh>,
    ring_mat: [Handle<StandardMaterial>; 3],
    chest: (Handle<Mesh>, Handle<StandardMaterial>),
    lid: (Handle<Mesh>, Handle<StandardMaterial>),
    crate_body: (Handle<Mesh>, Handle<StandardMaterial>),
    chute: (Handle<Mesh>, Handle<StandardMaterial>),
    beam: (Handle<Mesh>, Handle<StandardMaterial>),
    shot_mesh: [Handle<Mesh>; 3],
    shot_mat: [Handle<StandardMaterial>; 3],
    blast_mat: [Handle<StandardMaterial>; 3],
    wall: Handle<Mesh>,
    wall_mat: Handle<StandardMaterial>,
    next_wall: Handle<Mesh>,
    next_mat: Handle<StandardMaterial>,
    beam_tall: (Handle<Mesh>, Handle<StandardMaterial>),
}

#[derive(Clone, Copy, Default)]
struct PickEnts {
    body: Option<Entity>,
    ring: Option<(Entity, usize)>,
    extra: Option<Entity>,
    kind: u8,
    glint_at: f32,
}

#[derive(Resource, Default)]
struct Pools {
    shared: Option<Shared>,
    pick: Vec<PickEnts>,
    shot: Vec<Option<(u8, Entity)>>,
    shot_free: [Vec<Entity>; 4],
    ring: Vec<Option<(Entity, Handle<StandardMaterial>)>>,
    wall: Option<[Entity; 3]>,
    markers: [Option<[Entity; 2]>; 3],
    beacon: Option<(usize,Entity)>,
    trail: [Option<Entity>;3],
    vent: Option<[Entity;2]>,
}

fn unlit(materials: &mut Assets<StandardMaterial>, c: Color) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: c, unlit: true, ..default() })
}

fn translucent(materials: &mut Assets<StandardMaterial>, c: Color) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, double_sided: true, ..default() })
}

/// A unit-radius, unit-high open tube whose vertex alpha fades from `bottom` to `top`.
fn tube(color: [f32; 3], bottom: f32, top: f32) -> Mesh {
    const N: usize = 72;
    let mut pos = Vec::with_capacity(2 * (N + 1));
    let mut nor = Vec::with_capacity(2 * (N + 1));
    let mut col = Vec::with_capacity(2 * (N + 1));
    for i in 0..=N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        pos.push([s, 0.0, c]);
        pos.push([s, 1.0, c]);
        nor.push([s, 0.0, c]);
        nor.push([s, 0.0, c]);
        col.push([color[0], color[1], color[2], bottom]);
        col.push([color[0], color[1], color[2], top]);
    }
    let mut idx = Vec::with_capacity(N * 6);
    for i in 0..N as u32 {
        let b = i * 2;
        idx.extend_from_slice(&[b, b + 1, b + 2, b + 1, b + 3, b + 2]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// The models fit inside a 104-unit cube. Keep a gap even at the low point of a bob.
pub fn item_lift(_kind: usize, scale: f32, bob: f32) -> f32 {
    52.0 * scale + 27.0 + bob
}

/// A fixed rear hinge, with a quick lift and a soft settle. Time comes from
/// the core's opening tick, so pausing or re-entering draw range cannot replay it.
fn lid_angle(age: f32) -> f32 {
    let x = (age / 0.42).clamp(0.0, 1.0) - 1.0;
    -1.92 * (1.0 + 2.5 * x.powi(3) + 1.5 * x.powi(2))
}

fn build_shared(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Shared {
    let models = ALL_KINDS.map(loot::pickup);
    let icons = std::array::from_fn(|i| images.add(models[i].icon()));
    let item_mesh = models.map(|m| meshes.add(m.mesh()));
    let item_mat = unlit(materials, Color::WHITE);
    let halo = images.add(crate::fx::juice::ring_texture());
    let ring_mat = [0u8, 1, 2].map(|r| materials.add(StandardMaterial {
        base_color: rarity_color(r).with_alpha(if r == 0 { 0.6 } else { 0.94 }),
        base_color_texture: Some(halo.clone()), unlit: true, alpha_mode: AlphaMode::Blend,
        cull_mode: None, double_sided: true, ..default()
    }));
    let chest = (meshes.add(loot::chest(false).mesh()), item_mat.clone());
    let lid = (meshes.add(loot::chest(true).mesh()), item_mat.clone());
    let crate_body = (meshes.add(loot::cargo().mesh()), item_mat.clone());
    let shot_mesh = [item_mesh[0].clone(), item_mesh[1].clone(), meshes.add(Sphere::new(26.0 * SCALE).mesh().ico(1).unwrap())];
    let shot_mat = [item_mat.clone(), item_mat.clone(), unlit(materials, hex(0xff9a2a))];
    Shared {
        item_mesh,
        item_mat,
        icons,
        ring: meshes.add(Annulus::new(0.78, 1.0)),
        halo: meshes.add(bevy::prelude::Circle::new(1.0)),
        ring_mat,
        chest, lid, crate_body,
        chute: (meshes.add(Cone { radius: 220.0 * SCALE, height: 90.0 * SCALE }), translucent(materials, Color::srgba(1.0, 0.95, 0.5, 0.8))),
        beam: (meshes.add(Cylinder::new(9.0 * SCALE, 405.0 * SCALE)), translucent(materials, Color::srgba(0.85, 0.5, 1.0, 0.23))),
        shot_mesh, shot_mat,
        blast_mat: [translucent(materials, Color::srgba(1.0, 0.55, 0.15, 0.7)), translucent(materials, Color::srgba(1.0, 0.85, 0.4, 0.7)), translucent(materials, Color::srgba(1.0, 0.95, 0.3, 0.7))],
        wall: meshes.add(tube([0.55, 0.12, 0.85], 0.7, 0.05)),
        wall_mat: translucent(materials, Color::WHITE),
        next_wall: meshes.add(tube([1.0, 0.85, 0.34], 0.30, 0.0)),
        next_mat: translucent(materials, Color::WHITE),
        beam_tall: (meshes.add(Cylinder::new(30.0 * SCALE, 1.0)), translucent(materials, Color::srgba(1.0, 0.92, 0.45, 0.28))),
    }
}

fn place(q: &mut Query<(&mut Transform, &mut Visibility), With<Pooled>>, e: Entity, show: bool, pos: Vec3, rot: Quat, scale: Vec3) {
    let Ok((mut tf, mut vis)) = q.get_mut(e) else { return };
    let want = if show { Visibility::Inherited } else { Visibility::Hidden };
    if *vis != want {
        *vis = want;
    }
    if show {
        tf.translation = pos;
        tf.rotation = rot;
        tf.scale = scale;
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_render(
    mut minimal: ResMut<crate::hud::HudMinimal>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut fx: ResMut<crate::fx::pickup_fx::PickupFx>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    bridge: Res<LssBridge>,
    mut pools: ResMut<Pools>,
    mut q: Query<(&mut Transform, &mut Visibility), With<Pooled>>,
) {
    if !minimal.0 {
        minimal.0 = true;
    }
    if pools.shared.is_none() {
        pools.shared = Some(build_shared(&mut meshes, &mut materials, &mut images));
        pools.pick = vec![PickEnts::default(); PICKUP_SLOTS];
        pools.shot = vec![None; SHOT_SLOTS];
        pools.ring = (0..RING_SLOTS).map(|_| None).collect();
    }
    let pools = &mut *pools;
    let shared = pools.shared.as_ref().unwrap();
    let t = bridge.time;
    let eye = cam.single().map_or(bridge.viewer, GlobalTransform::translation);
    let hidden = |commands: &mut Commands, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>| commands.spawn((XpEntity, Pooled, Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::Hidden)).id();
    // Loot rings and blast rings drape over the floor (heights as before: loot 4 units up, blasts 12).
    let ring_at = |commands: &mut Commands, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, lift: f32| commands.spawn((XpEntity, Pooled, Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::Hidden, Drape::new(lift * SCALE))).id();

    // The Blight wall, the next-circle marker and the beam over its centre.
    if bridge.zone.active {
        let walls = *pools.wall.get_or_insert_with(|| [hidden(&mut commands, &shared.wall, &shared.wall_mat), hidden(&mut commands, &shared.next_wall, &shared.next_mat), hidden(&mut commands, &shared.beam_tall.0, &shared.beam_tall.1)]);
        let z = &bridge.zone;
        let base = z.base_y - 400.0;
        let (cr, nr) = (z.cur[2] * SCALE, z.next[2] * SCALE);
        place(&mut q, walls[0], true, Vec3::new(z.cur[0], base, z.cur[1]) * SCALE, Quat::IDENTITY, Vec3::new(cr, 9000.0 * SCALE, cr));
        place(&mut q, walls[1], z.show_next, Vec3::new(z.next[0], base, z.next[1]) * SCALE, Quat::IDENTITY, Vec3::new(nr, 960.0 * SCALE, nr));
        // The beam is a unit-height cylinder centred on its origin.
        place(&mut q, walls[2], z.show_next, Vec3::new(z.next[0], z.base_y + 3000.0, z.next[1]) * SCALE, Quat::IDENTITY, Vec3::new(1.0, 6000.0 * SCALE, 1.0));
    }
    // Pickups.
    let ring_rot = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    if let Some((map,e)) = pools.beacon {
        if map != bridge.stage {
            commands.entity(e).despawn();
            pools.beacon = None;
        }
    }
    let base = bridge.landmark.unwrap_or_default();
    let (_,beacon) = *pools.beacon.get_or_insert_with(|| {
        let mesh = meshes.add(loot::beacon(bridge.stage).mesh());
        (bridge.stage,hidden(&mut commands,&mesh,&shared.item_mat))
    });
    let center = base + Vec3::Y * (730. + 20. * (t * 1.7).sin()) * SCALE;
    let dir = eye - center;
    let spin = match bridge.stage {
        0 => Quat::from_rotation_z(t * 0.65),
        1 => Quat::from_rotation_y(t * 0.55),
        _ => Quat::from_rotation_z(-t * 0.4),
    };
    let show = bridge.landmark.is_some() && dir.length() > 550. * SCALE && (!bridge.hud.dropping || bridge.viewer.distance(center)>780.*SCALE);
    place(&mut q, beacon, show, center, Quat::from_rotation_y(dir.x.atan2(dir.z))*spin, Vec3::ONE);
    let [outline, charge] = *pools.vent.get_or_insert_with(|| {
        let mat = translucent(&mut materials,hex(0xff3729).with_alpha(0.86));
        [ring_at(&mut commands,&shared.ring,&mat,9.),ring_at(&mut commands,&shared.halo,&shared.ring_mat[0],13.)]
    });
    let warn = bridge.vent.is_some() && !bridge.intro;
    let progress = 1. - bridge.vent.unwrap_or_default() / (VENT_WARNING as f32 * DT);
    place(&mut q,outline,warn,base+Vec3::Y*9.*SCALE,ring_rot,Vec3::splat(VENT_RADIUS*SCALE));
    place(&mut q,charge,warn,base+Vec3::Y*13.*SCALE,ring_rot,Vec3::splat(VENT_RADIUS*SCALE*(0.12+progress)));
    for (i,e) in pools.trail.iter_mut().enumerate() {
        let id = *e.get_or_insert_with(|| hidden(&mut commands,&shared.item_mesh[3],&shared.item_mat));
        let at = bridge.trail.map(|path| path[i]).unwrap_or_default();
        let show = bridge.trail.is_some() && at.distance(bridge.viewer)<1150.*SCALE && !bridge.hud.dropping;
        let phase = t*3.6-i as f32*1.5;
        let facing = (eye.x-at.x).atan2(eye.z-at.z);
        place(&mut q,id,show,at+Vec3::Y*(57.+12.*phase.sin())*SCALE,Quat::from_rotation_y(facing),
            Vec3::splat(0.39 + 0.09 * phase.sin() + if i==2 {0.18} else {0.}));
    }
    for (i, point) in bridge.markers.iter().enumerate() {
        let point = point.filter(|_| !bridge.duel);
        if point.is_none() && pools.markers[i].is_none() { continue; }
        let [beam, ring] = *pools.markers[i].get_or_insert_with(|| {
            let mat = translucent(&mut materials, hex(MARKER_COLORS[i]).with_alpha(0.72));
            [hidden(&mut commands, &shared.beam_tall.0, &mat), ring_at(&mut commands, &shared.ring, &mat, 18.0)]
        });
        let p = Vec3::from_array(point.unwrap_or_default()) * SCALE;
        let h = if bridge.hud.dropping { 1500.0 } else { 720.0 };
        let r = if i == 2 { BLAST_RADIUS } else { 155.0 + 18.0 * (t * 5.0).sin() };
        place(&mut q, beam, point.is_some(), p + Vec3::Y * h * SCALE * 0.5, Quat::IDENTITY, Vec3::new(1.5, h * SCALE, 1.5));
        place(&mut q, ring, point.is_some(), p + Vec3::Y * 18.0 * SCALE, ring_rot, Vec3::splat(r * SCALE));
    }
    for (i, item) in bridge.pickups.iter().enumerate() {
        let slot = &mut pools.pick[i];
        if item.kind == 0 {
            for e in [slot.body, slot.ring.map(|r| r.0), slot.extra].into_iter().flatten() {
                place(&mut q, e, false, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
            }
            continue;
        }
        // A pickup slot can be reused for another item after a chest disappears.
        // Release the old lid or chute and rebind the rarity ring on that transition.
        let family = match item.kind { 11 => 10, 13 => 12, k => k };
        if slot.kind != family {
            for e in [slot.body, slot.extra].into_iter().flatten() { commands.entity(e).despawn(); }
            slot.body = None;
            slot.extra = None;
            slot.kind = family;
            slot.glint_at = t + (i % 13) as f32 * 0.047;
        }
        let phase = i as f32 * 2.4;
        let pulse = (t * 3.0 + phase).sin();
        let rarity = if family <= 9 { item.aux as usize % 3 } else { 2 };
        let (id, tier) = slot.ring.get_or_insert_with(|| (ring_at(&mut commands, &shared.halo, &shared.ring_mat[rarity], 4.0), rarity));
        let ring = *id;
        if *tier != rarity {
            commands.entity(ring).insert(MeshMaterial3d(shared.ring_mat[rarity].clone()));
            *tier = rarity;
        }
        let near = item.pos.distance_squared(bridge.viewer) < (1450.0 * SCALE).powi(2);
        if near && !bridge.intro && !matches!(item.kind, 11 | 13) && t >= slot.glint_at {
            let a = phase + t * 2.7;
            let height = if family <= 9 { item_lift(0, item.scale, pulse * 9.0) } else { 98.0 };
            let off = Vec3::new(a.cos() * 48.0, height + a.sin() * 30.0, a.sin() * 48.0);
            let color = [ [1.0, 0.97, 0.78], [0.44, 0.83, 1.0], [1.0, 0.62, 1.0] ][rarity];
            fx.glint(item.pos + off * SCALE, color, 29.0 + 7.0 * rarity as f32);
            slot.glint_at = t + [1.55, 0.88, 0.54][rarity];
        }
        match item.kind {
            1..=9 => {
                let k = (item.kind - 1) as usize;
                let body = *slot.body.get_or_insert_with(|| hidden(&mut commands, &shared.item_mesh[k], &shared.item_mat));
                // Rock about the view direction. A full spin hides the profile of a heart or flower.
                let to_eye = eye - item.pos;
                let spin = Quat::from_rotation_y(to_eye.x.atan2(to_eye.z) + 0.50 * (t * 1.7 + phase).sin());
                let lift = item_lift(k, item.scale, pulse * 9.0);
                place(&mut q, body, true, item.pos + Vec3::Y * lift * SCALE, spin, Vec3::splat(item.scale));
                // Keep the footprint stable so terrain projection can reuse its mesh.
                let radius = 64.0 + 5.0 * rarity as f32;
                place(&mut q, ring, true, item.pos + Vec3::Y * 4.0 * SCALE, ring_rot, Vec3::splat(radius * SCALE));
                if rarity == 2 {
                    let beam = *slot.extra.get_or_insert_with(|| hidden(&mut commands, &shared.beam.0, &shared.beam.1));
                    place(&mut q, beam, true, item.pos + Vec3::Y * 204.0 * SCALE, Quat::IDENTITY, Vec3::new(1.0 + pulse * 0.22, 1.0, 1.0 + pulse * 0.22));
                } else if let Some(e) = slot.extra {
                    place(&mut q, e, false, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
                }
            }
            10 | 11 => {
                let body = *slot.body.get_or_insert_with(|| hidden(&mut commands, &shared.chest.0, &shared.chest.1));
                let lid = *slot.extra.get_or_insert_with(|| hidden(&mut commands, &shared.lid.0, &shared.lid.1));
                let yaw = Quat::from_rotation_y(item.yaw);
                place(&mut q, body, true, item.pos + Vec3::Y * 31.0 * SCALE, yaw, Vec3::ONE);
                let open = item.kind == 11;
                let hinge = item.pos + yaw * (Vec3::new(0.0, 62.0, -42.0) * SCALE);
                let tilt = if open { lid_angle(item.aux) } else { 0.0 };
                place(&mut q, lid, true, hinge, yaw * Quat::from_rotation_x(tilt), Vec3::ONE);
                place(&mut q, ring, !open, item.pos + Vec3::Y * 4.0 * SCALE, ring_rot, Vec3::splat(110.0 * SCALE));
            }
            _ => {
                // Airdrop crate (+ parachute while falling, aux = height above its landing spot).
                let body = *slot.body.get_or_insert_with(|| hidden(&mut commands, &shared.crate_body.0, &shared.crate_body.1));
                let chute = *slot.extra.get_or_insert_with(|| hidden(&mut commands, &shared.chute.0, &shared.chute.1));
                let falling = item.aux > 40.0;
                place(&mut q, body, true, item.pos + Vec3::Y * 62.0 * SCALE, Quat::from_rotation_y(item.yaw), Vec3::splat(if item.kind == 13 { 0.8 } else { 1.0 }));
                place(&mut q, chute, falling, item.pos + Vec3::Y * 230.0 * SCALE, Quat::from_rotation_x(std::f32::consts::PI), Vec3::ONE);
                place(&mut q, ring, !falling && item.kind == 12, item.pos + Vec3::Y * 4.0 * SCALE, ring_rot, Vec3::splat(120.0 * SCALE));
            }
        }
    }
    // Shots: green shell, black bomb with a spark, fireball.
    for (i, item) in bridge.shots.iter().enumerate() {
        if let Some((k, e)) = pools.shot[i] {
            if k != item.kind {
                place(&mut q, e, false, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
                pools.shot_free[k as usize].push(e);
                pools.shot[i] = None;
            }
        }
        if item.kind == 0 {
            continue;
        }
        let e = match pools.shot[i] {
            Some((_, e)) => e,
            None => {
                let k = (item.kind - 1) as usize;
                let e = pools.shot_free[item.kind as usize].pop().unwrap_or_else(|| hidden(&mut commands, &shared.shot_mesh[k], &shared.shot_mat[k]));
                pools.shot[i] = Some((item.kind, e));
                e
            }
        };
        let squash = Vec3::splat(if item.kind == 1 { 0.82 } else { 1.0 });
        place(&mut q, e, true, item.pos, Quat::from_rotation_y(item.yaw), squash * item.scale);
    }
    // Blasts and shockwaves.
    for (i, item) in bridge.rings.iter().enumerate() {
        if item.kind == 0 && pools.ring[i].is_none() {
            continue;
        }
        let (e, mat) = pools.ring[i].get_or_insert_with(|| {
            let mat = translucent(&mut materials, Color::WHITE);
            (ring_at(&mut commands, &shared.ring, &mat, 12.0), mat)
        });
        if item.kind != 0 {
            if let Some(mut m) = materials.get_mut(&*mat) {
                let c = match item.kind {
                    1 => [1.0, 0.55, 0.15],
                    2 => [1.0, 0.9, 0.5],
                    _ => [1.0, 0.95, 0.3],
                };
                m.base_color = Color::srgba(c[0], c[1], c[2], 0.85 * item.aux);
            }
        }
        place(&mut q, *e, item.kind != 0, item.pos + Vec3::Y * 12.0 * SCALE, ring_rot, Vec3::splat(item.scale.max(0.01)));
    }
}

/// Entities are despawned by the framework on exit; forget the handles.
fn cleanup(mut pools: ResMut<Pools>, mut ui: ResMut<UiState>, mut minimal: ResMut<crate::hud::HudMinimal>, mut mode: ResMut<ModeButtons>) {
    // Only undo what this mode did (another experiment may own the flags now).
    if pools.shared.is_some() {
        mode.fill = [0.0; 3];
        mode.icons = default();
        if mode.active {
            mode.active = false;
        }
        if minimal.0 {
            minimal.0 = false;
        }
        *pools = Pools::default();
    }
    *ui = UiState::default();
}

// ---------------------------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------------------------

#[derive(Component)]
struct Overlay;
#[derive(Component)]
struct HudRoot;
#[derive(Component)]
struct CardRoot;
#[derive(Component)]
struct AliveText;
#[derive(Component)]
struct KillText;
#[derive(Component)]
struct ZoneText;
#[derive(Component)]
struct DistText;
#[derive(Component)]
struct HpFill;
#[derive(Component)]
struct HpText;
#[derive(Component)]
struct ShieldFill;
#[derive(Component)]
struct HintText;
#[derive(Component)]
struct StatusText;
#[derive(Component)]
struct Vignette;
#[derive(Component)]
struct FeedText(usize);
#[derive(Component)]
struct Hotbar;
#[derive(Component)]
struct SlotCell(usize);
#[derive(Component)]
struct SlotLabel(usize);
#[derive(Component)]
struct SlotPicture(usize);
#[derive(Component)]
struct LootPanel;
#[derive(Component)]
struct LootPicture;
#[derive(Component)]
struct LootLine(bool);
#[derive(Component)]
struct SpecBar;
#[derive(Component)]
struct SpecName;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum SpecButton {
    Prev,
    Next,
    Menu,
}
#[derive(Component)]
struct MapCur;
#[derive(Component)]
struct MapNext;
#[derive(Component)]
struct MapMe;
#[derive(Component)]
struct MapPtr;
#[derive(Component)]
struct TagNode(usize);
#[derive(Component)]
struct TagName(usize);
#[derive(Component)]
struct TagBar(usize);
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum CardButton {
    Retry,
    Spectate,
    Menu,
    Difficulty,
    Cap,
}

const MARKER_COLORS: [u32; 3] = [0xffcd30, 0x39ceff, 0xff382c];
#[derive(Component)]
struct Marker(usize);
#[derive(Component)]
struct Swap;
#[derive(Component)]
struct ArenaLine;

const MAP: f32 = 92.0;

/// Top edge of the minimap column: just under the touch pause button.
pub fn minimap_top(area: &SafeArea) -> f32 {
    MARGIN_Y.max(area.top) + PAUSE_TOP + PAUSE_SIZE + 6.0
}

/// Screen rectangle of the minimap and its distance label for a window of `size`.
pub fn minimap_rect(size: Vec2, area: &SafeArea) -> Rect {
    let right = MARGIN_X.max(area.right);
    let top = minimap_top(area);
    Rect::from_corners(Vec2::new(size.x - right - MAP, top), Vec2::new(size.x - right, top + MAP + 14.0))
}
const TAGS: usize = 6;
const FEED_LINES: usize = 5;

#[derive(Resource, Default)]
struct UiState {
    hud: Option<Entity>,
    card: Option<(Entity, u32)>,
}

fn root_node(area: &SafeArea) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        padding: UiRect { left: Val::Px(area.left), right: Val::Px(area.right), top: Val::Px(area.top), bottom: Val::Px(area.bottom) },
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn text(a: &UiAssets, s: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(clean(s.to_string())), font(&a.body, size), TextColor(color), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY })
}

fn abs(left: Option<f32>, right: Option<f32>, top: Option<f32>, bottom: Option<f32>) -> Node {
    let v = |x: Option<f32>| x.map_or(Val::Auto, Val::Px);
    Node { position_type: PositionType::Absolute, left: v(left), right: v(right), top: v(top), bottom: v(bottom), ..default() }
}

fn dot(size: f32, color: Color) -> (Node, BackgroundColor, BorderRadius) {
    (Node { position_type: PositionType::Absolute, width: Val::Px(size), height: Val::Px(size), ..default() }, BackgroundColor(color), BorderRadius::MAX)
}

fn spawn_hud(commands: &mut Commands, a: &UiAssets, area: &SafeArea) -> Entity {
    feedback::spawn(commands, a.hud());
    let a = a.hud(); // in-game heads-up element: keeps the pre-v3 look
    let left = MARGIN_X.max(area.left);
    let right = MARGIN_X.max(area.right);
    let top = MARGIN_Y.max(area.top).min(MARGIN_Y.max(area.top));
    let root = commands.spawn((XpEntity, Overlay, HudRoot, GlobalZIndex(12), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() })).id();
    commands.entity(root).with_children(|p| {
        // Danger tint while in the Blight.
        p.spawn((Vignette, abs(Some(0.0), Some(0.0), Some(0.0), Some(0.0)), BackgroundColor(Color::srgba(0.45, 0.05, 0.6, 0.0))));
        // Left column: health, shield, feed.
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(left), top: Val::Px(top), flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|c| {
            c.spawn(Node { width: Val::Px(188.0), height: Val::Px(20.0), ..default() }).with_children(|h| {
                h.spawn((Node { width: Val::Px(188.0), height: Val::Px(20.0), border: UiRect::all(Val::Px(3.0)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.03, 0.06, 0.2, 0.8)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(10.0))))
                    .with_children(|b| {
                        b.spawn((HpFill, Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(hex(0x39c24a))));
                    });
                h.spawn(abs(Some(0.0), Some(0.0), Some(0.0), Some(0.0))).insert(Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(0.0), bottom: Val::Px(0.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|t| {
                    t.spawn((HpText, text(a, "100", 12.0, Color::WHITE)));
                });
            });
            c.spawn((Node { width: Val::Px(188.0), height: Val::Px(6.0), ..default() }, BackgroundColor(Color::srgba(0.03, 0.06, 0.2, 0.6)), BorderRadius::all(Val::Px(3.0)))).with_children(|b| {
                b.spawn((ShieldFill, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(hex(0x4aa8ff)), BorderRadius::all(Val::Px(3.0))));
            });
            for i in 0..FEED_LINES {
                c.spawn((FeedText(i), text(a, "", 12.0, CREAM), Node { max_width: Val::Px(250.0), ..default() }));
            }
        });
        // Top centre: alive and kills, then the zone line.
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Percent(30.0), right: Val::Percent(30.0), top: Val::Px(top - 4.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|c| {
            c.spawn(Node { align_items: AlignItems::Baseline, column_gap: Val::Px(12.0), ..default() }).with_children(|r| {
                r.spawn((AliveText, Text::new("40"), font(&a.display, 26.0), TextColor(Color::WHITE), TextShadow { offset: Vec2::new(0.0, 3.0), color: NAVY }));
                r.spawn(text(a, "ALIVE", 11.0, CREAM));
                r.spawn((KillText, text(a, "0 KOs", 13.0, GOLD_HI)));
            });
            c.spawn((ZoneText, text(a, "", 13.0, CREAM), TextLayout::justify(Justify::Center)));
            c.spawn((ArenaLine, text(a, "", 14.0, GOLD_HI), TextLayout::justify(Justify::Center)));
            c.spawn((StatusText, Text::new(""), font(&a.display, 22.0), TextColor(RED_HI), TextShadow { offset: Vec2::new(0.0, 3.0), color: NAVY }));
            crate::hints::note("Hold A to dive fast. Land near loot. Tap B in the air to dive, Z to ground-pound.");
            c.spawn((HintText, text(a, "Hold A to dive fast. Land near loot. Tap B in the air to dive, Z to ground-pound.", 12.0, CREAM), Node { margin: UiRect::top(Val::Px(6.0)), max_width: Val::Px(360.0), ..default() }, TextLayout::justify(Justify::Center)));
        });
        // Minimap under the pause button.
        let map_top = minimap_top(area);
        p.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(right), top: Val::Px(map_top), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(1.0), ..default() }).with_children(|c| {
            c.spawn((Node { width: Val::Px(MAP), height: Val::Px(MAP), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(Color::srgba(0.30, 0.08, 0.42, 0.78)), BorderColor::from(Color::srgba(1.0, 1.0, 1.0, 0.6)), BorderRadius::MAX)).with_children(|m| {
                m.spawn((MapCur, Node { position_type: PositionType::Absolute, border: UiRect::all(Val::Px(1.5)), ..default() }, BackgroundColor(Color::srgba(0.45, 0.85, 0.55, 0.55)), BorderColor::from(Color::WHITE), BorderRadius::MAX));
                m.spawn((MapNext, Node { position_type: PositionType::Absolute, border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor::all(GOLD), BorderRadius::MAX));
                for (i, color) in MARKER_COLORS.iter().enumerate() {
                    m.spawn((Marker(i), dot(11.0, hex(*color))));
                }
                m.spawn((MapMe, dot(8.0, Color::srgb(1.0, 0.25, 0.2))));
                m.spawn((MapPtr, dot(7.0, GOLD)));
            });
            c.spawn((DistText, text(a, "", 11.0, GOLD_HI)));
        });
        // Name tags over the nearest rivals.
        for i in 0..TAGS {
            p.spawn((TagNode(i), Node { position_type: PositionType::Absolute, display: Display::None, width: Val::Px(90.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(1.0), ..default() })).with_children(|t| {
                t.spawn((TagName(i), text(a, "", 11.0, Color::WHITE)));
                t.spawn((Node { width: Val::Px(46.0), height: Val::Px(5.0), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)), BorderRadius::all(Val::Px(2.0)))).with_children(|b| {
                    b.spawn((TagBar(i), Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(hex(0xff5c4a)), BorderRadius::all(Val::Px(2.0))));
                });
            });
        }
        p.spawn((Swap, Button, Node { position_type: PositionType::Absolute, left: Val::Percent(50.0), margin: UiRect::left(Val::Px(-53.0)),
            width: Val::Px(106.0), height: Val::Px(44.0), bottom: Val::Px(MARGIN_Y.max(area.bottom)), align_items: AlignItems::Center,
            justify_content: JustifyContent::Center, ..default() }, BackgroundColor(NAVY.with_alpha(0.8)), BorderRadius::all(Val::Px(15.0))))
            .with_children(|r| { r.spawn(text(a, "SWAP  1 / 2", 13.0, GOLD_HI)); });
        // Hotbar (desktop; phones use the touch buttons).
        p.spawn((Hotbar, Node { position_type: PositionType::Absolute, left: Val::Percent(50.0), margin: UiRect::left(Val::Px(-96.0)), bottom: Val::Px(MARGIN_Y.max(area.bottom)), column_gap: Val::Px(6.0), ..default() })).with_children(|h| {
            for i in 0..3 {
                h.spawn((Button, SlotCell(i), Node { width: Val::Px(60.0), height: Val::Px(60.0), border: UiRect::all(Val::Px(3.0)), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::srgba(0.04, 0.08, 0.25, 0.8)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(12.0)))).with_children(|c| {
                    c.spawn((SlotPicture(i), ImageNode::default(), Node { width: Val::Px(37.0), height: Val::Px(37.0), ..default() }));
                    c.spawn((SlotLabel(i), Text::new(""), font(&a.body, 11.0), TextColor(Color::WHITE), TextLayout::justify(Justify::Center)));
                });
            }
        });
        // Reserve the lane above the hotbar for one brief, stable item explanation.
        p.spawn((LootPanel, Node { display: Display::None, position_type: PositionType::Absolute,
            bottom: Val::Px(MARGIN_Y.max(area.bottom) + 68.0), left: Val::Percent(50.0), margin: UiRect::left(Val::Px(-135.0)),
            width: Val::Px(270.0), min_height: Val::Px(50.0), padding: UiRect::axes(Val::Px(9.0), Val::Px(4.0)),
            column_gap: Val::Px(9.0), align_items: AlignItems::Center, border: UiRect::all(Val::Px(2.0)), ..default()
        }, BackgroundColor(NAVY.with_alpha(0.94)), BorderColor::all(GOLD), BorderRadius::all(Val::Px(14.0)))).with_children(|r| {
            r.spawn((LootPicture, ImageNode::default(), Node { width: Val::Px(38.0), height: Val::Px(38.0), flex_shrink: 0.0, ..default() }));
            r.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 1.0, ..default() }).with_children(|c| {
                c.spawn((LootLine(true), text(a, "", 13.0, GOLD_HI)));
                c.spawn((LootLine(false), text(a, "", 12.0, Color::WHITE)));
            });
        });
        // Spectate bar.
        p.spawn((SpecBar, Node { position_type: PositionType::Absolute, display: Display::None, left: Val::Percent(50.0), margin: UiRect::left(Val::Px(-170.0)), bottom: Val::Px(MARGIN_Y.max(area.bottom)), width: Val::Px(340.0), column_gap: Val::Px(8.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })).with_children(|b| {
            let mut btn = button(b, a, ButtonSpec::new(ButtonKind::Blue, Val::Px(42.0), Val::Px(38.0), 18.0), "<");
            btn.insert(SpecButton::Prev);
            b.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, min_width: Val::Px(120.0), ..default() }).with_children(|n| {
                n.spawn(text(a, "SPECTATING", 10.0, GOLD));
                n.spawn((SpecName, Text::new(""), font(&a.display, 17.0), TextColor(Color::WHITE), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY }));
            });
            let mut btn = button(b, a, ButtonSpec::new(ButtonKind::Blue, Val::Px(42.0), Val::Px(38.0), 18.0), ">");
            btn.insert(SpecButton::Next);
            let mut btn = button(b, a, ButtonSpec::new(ButtonKind::Red, Val::Px(78.0), Val::Px(38.0), 14.0), "LEAVE");
            btn.insert(SpecButton::Menu);
        });
    });
    root
}

fn spawn_card(commands: &mut Commands, a: &UiAssets, area: &SafeArea, c: &Card, window_h: f32) -> Entity {
    let mut node = root_node(area);
    node.justify_content = JustifyContent::Center;
    let root = commands.spawn((XpEntity, Overlay, CardRoot, GlobalZIndex(22), node, BackgroundColor(Color::srgba(0.06, 0.0, 0.1, 0.62)))).id();
    let compact = window_h < 460.0;
    commands.entity(root).with_children(|p| {
        panel(p, a, Node { padding: UiRect::axes(Val::Px(28.0), Val::Px(if compact { 8.0 } else { 14.0 })), row_gap: Val::Px(if compact { 3.0 } else { 6.0 }), width: Val::Px(400.0), align_items: AlignItems::Center, ..default() }).with_children(|k| {
            if !compact {
                kicker(k, a, "LAST STAR STANDING");
            }
            let (title, color) = match c.kind {
                CardKind::Win => ("LAST STAR STANDING!", GOLD),
                CardKind::Out => ("ELIMINATED", RED_HI),
                CardKind::End => ("MATCH OVER", CREAM),
            };
            outlined(k, a, title, if c.kind == CardKind::Win { 26.0 } else if compact { 30.0 } else { 36.0 }, color);
            let place = format!("#{} of {}", c.place, c.total);
            k.spawn((Text::new(clean(place)), font(&a.display, if compact { 34.0 } else { 46.0 }), TextColor(if c.place == 1 { GOLD } else { Color::WHITE }), TextShadow { offset: Vec2::new(0.0, 3.0), color: NAVY }));
            if c.kind == CardKind::End {
                k.spawn(text(a, &format!("{} wins", c.winner), 14.0, GOLD_HI));
            }
            let mut row = |label: &str, value: String, color: Color| {
                k.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                    r.spawn(text(a, label, 15.0, CREAM));
                    r.spawn((Text::new(clean(value)), font(&a.display, 19.0), TextColor(color), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY }));
                });
            };
            row("Knockouts", c.kills.to_string(), Color::WHITE);
            row("Survived", clock(c.secs), Color::WHITE);
            row(if c.new_best { "Best placement (new!)" } else { "Best placement" }, if c.best_place == 0 { "-".to_string() } else { format!("#{}", c.best_place) }, if c.new_best { GOLD } else { GOLD_HI });
            row("Wins / streak / best", format!("{} / {} / {}", c.wins, c.streak, c.longest), GOLD_HI);
            if !c.unlocks.is_empty() {
                let label = c.unlocks.join(" + ");
                let summary = if label.len() > 34 { format!("{} CAPS INCLUDING {}", c.unlocks.len(), c.cap) } else { label };
                k.spawn((Text::new(clean(format!("UNLOCKED  {summary}"))), font(&a.display, 15.0), TextColor(GOLD), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY }));
            }
            if !c.next_unlock.is_empty() && !compact {
                k.spawn(text(a, &format!("NEXT: {}", c.next_unlock), 12.0, CREAM));
            }
            k.spawn(Node { column_gap: Val::Px(8.0), margin: UiRect::top(Val::Px(6.0)), ..default() }).with_children(|r| {
                if c.can_spectate {
                    let mut b = button(r, a, ButtonSpec::new(ButtonKind::Blue, Val::Px(112.0), Val::Px(44.0), 15.0), "SPECTATE");
                    b.insert(CardButton::Spectate);
                }
                let mut b = button(r, a, ButtonSpec::new(ButtonKind::Gold, Val::Px(100.0), Val::Px(44.0), 19.0), "RETRY");
                b.insert(CardButton::Retry);
                let mut b = button(r, a, ButtonSpec::new(ButtonKind::Blue, Val::Px(112.0), Val::Px(44.0), 15.0), "MAIN MENU");
                b.insert(CardButton::Menu);
            });
            k.spawn(Node { column_gap: Val::Px(8.0), ..default() }).with_children(|r| {
                let label = format!("BOTS: {}", ["EASY", "NORMAL", "HARD"][c.difficulty.min(2) as usize]);
                let mut b = button(r, a, ButtonSpec::new(ButtonKind::Chip, Val::Px(150.0), Val::Px(28.0), 12.0), &label);
                b.insert(CardButton::Difficulty);
                let mut b = button(r, a, ButtonSpec::new(ButtonKind::Chip, Val::Px(170.0), Val::Px(28.0), 12.0), &format!("CAP: {}", c.cap));
                b.insert(CardButton::Cap);
            });
        });
    });
    root
}

#[allow(clippy::too_many_arguments)]
fn manage_ui(mut commands: Commands, bridge: Res<LssBridge>, assets: Option<Res<UiAssets>>, area: Res<SafeArea>, windows: Query<&Window, With<bevy::window::PrimaryWindow>>, mut ui: ResMut<UiState>) {
    let Some(a) = assets else { return };
    if ui.hud.is_none() {
        ui.hud = Some(spawn_hud(&mut commands, &a, &area));
    }
    let wh = windows.single().map_or(402.0, |w| w.height());
    match (ui.card.as_ref().map(|c| (c.0, c.1)), bridge.card.as_ref()) {
        (None, Some(c)) => ui.card = Some((spawn_card(&mut commands, &a, &area, c, wh), bridge.card_gen)),
        (Some((e, g)), Some(c)) if g != bridge.card_gen => {
            commands.entity(e).despawn();
            ui.card = Some((spawn_card(&mut commands, &a, &area, c, wh), bridge.card_gen));
        }
        (Some((e, _)), None) => {
            commands.entity(e).despawn();
            ui.card = None;
        }
        _ => {}
    }
}

fn set_text(t: &mut Text, s: String) {
    if t.0 != s {
        t.0 = s;
    }
}

fn set_display(n: &mut Node, show: bool) {
    let d = if show { Display::Flex } else { Display::None };
    if n.display != d {
        n.display = d;
    }
}

fn zone_line(h: &Hud) -> (String, Color) {
    let t = clock(h.zone_secs);
    if h.phase as usize == PHASES.len() && h.stage < 3 { return (format!("FINAL CIRCLE   {t}"), GOLD_HI); }
    match h.stage {
        0 if !h.dropping => (format!("Blight begins in {t}"), CREAM),
        0 => (format!("DROP IN! Glide to your landing spot  {}", t), CREAM),
        1 => (format!("Phase {} - the Blight moves in {}", h.phase, t), if h.zone_secs < 12.0 { GOLD_HI } else { CREAM }),
        2 => (format!("Phase {} - the Blight is closing  {}", h.phase, t), hex(0xff9be8)),
        _ => ("The last safe patch - fight!".to_string(), RED_HI),
    }
}

#[allow(clippy::type_complexity)]
fn update_hud(
    bridge: Res<LssBridge>,
    touch: Res<TouchControls>,
    time: Res<Time>,
    mut texts: ParamSet<(
        Query<&mut Text, With<AliveText>>,
        Query<&mut Text, With<KillText>>,
        Query<(&mut Text, &mut TextColor), With<ZoneText>>,
        Query<&mut Text, With<DistText>>,
        Query<&mut Text, With<HpText>>,
        Query<&mut Text, With<StatusText>>,
        Query<(&FeedText, &mut Text, &mut TextColor)>,
        Query<(&SlotLabel, &mut Text)>,
    )>,
    mut nodes: ParamSet<(
        Query<(&mut Node, &mut BackgroundColor), With<HpFill>>,
        Query<&mut Node, With<ShieldFill>>,
        Query<&mut Node, With<HintText>>,
        Query<&mut Node, With<Hotbar>>,
        Query<&mut Node, With<SpecBar>>,
        Query<&mut BackgroundColor, With<Vignette>>,
        Query<(&SlotCell, &mut BorderColor, &mut BackgroundColor)>,
    )>,
    mut mode: ResMut<ModeButtons>,
) {
    let h = bridge.hud;
    let spectating = bridge.spectate.is_some();
    let dead = spectating || bridge.card.as_ref().is_some_and(|c| c.kind != CardKind::Win && h.hp <= 0.0);
    for mut t in texts.p0().iter_mut() {
        set_text(&mut t, h.alive.to_string());
    }
    for mut t in texts.p1().iter_mut() {
        set_text(&mut t, format!("{} KOs", h.kills));
    }
    for (mut t, mut c) in texts.p2().iter_mut() {
        let (s, col) = zone_line(&h);
        set_text(&mut t, s);
        if c.0 != col {
            c.0 = col;
        }
    }
    for mut t in texts.p3().iter_mut() {
        set_text(&mut t, if h.stage == 3 || spectating { String::new() } else { format!("ZONE {}m", (h.zone_dist / 100.0) as i32) });
    }
    for mut t in texts.p4().iter_mut() {
        set_text(&mut t, format!("{}", h.hp.max(0.0).ceil() as i32));
    }
    for mut t in texts.p5().iter_mut() {
        set_text(&mut t, if h.outside && !dead && !h.dropping { "IN THE BLIGHT!".to_string() } else { String::new() });
    }
    for (f, mut t, mut c) in texts.p6().iter_mut() {
        // Newest at the bottom.
        let n = bridge.feed.len();
        let first = n.saturating_sub(FEED_LINES);
        match bridge.feed.get(first + f.0) {
            Some(line) => {
                set_text(&mut t, line.text.clone());
                let a = (1.0 - ((line.age - 5.0) / 2.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                let col = if line.mine { GOLD_HI } else { CREAM }.with_alpha(a);
                if c.0 != col {
                    c.0 = col;
                }
            }
            None => set_text(&mut t, String::new()),
        }
    }
    let frac = (h.hp / MAX_HP).clamp(0.0, 1.0);
    for (mut n, mut c) in nodes.p0().iter_mut() {
        let w = Val::Percent(frac * 100.0);
        if n.width != w {
            n.width = w;
        }
        let col = if frac > 0.5 { hex(0x39c24a) } else if frac > 0.25 { hex(0xf0b429) } else { hex(0xe5302a) };
        if c.0 != col {
            c.0 = col;
        }
    }
    for mut n in nodes.p1().iter_mut() {
        let w = Val::Percent((h.shield / 60.0).clamp(0.0, 1.0) * 100.0);
        if n.width != w {
            n.width = w;
        }
    }
    for mut n in nodes.p2().iter_mut() {
        set_display(&mut n, h.hint && !dead && crate::hints::show());
    }
    let touch_ui = touch.visible;
    for mut n in nodes.p3().iter_mut() {
        set_display(&mut n, !touch_ui && !dead && !bridge.intro && bridge.card.is_none());
    }
    for mut n in nodes.p4().iter_mut() {
        set_display(&mut n, spectating);
    }
    for mut bg in nodes.p5().iter_mut() {
        let pulse = 0.5 + 0.5 * (time.elapsed_secs() * 5.0).sin();
        let a = if h.outside && !dead && !h.dropping { 0.14 + 0.1 * pulse } else { 0.0 };
        let col = Color::srgba(0.45, 0.05, 0.6, a);
        if bg.0 != col {
            bg.0 = col;
        }
    }
    // Ammo is paired with the same silhouette the player just picked up.
    let labels: [String; 3] = std::array::from_fn(|i| {
        let s = bridge.slots[i];
        if s.kind == 0 { String::new() } else { format!("x{}", s.ammo) }
    });
    let tint: [Color; 3] = std::array::from_fn(|i| {
        let s = bridge.slots[i];
        match kind_of(s.kind) {
            None => Color::srgba(0.09, 0.14, 0.23, 0.6),
            Some(k) => kind_color(k).mix(&Color::srgb(0.05, 0.1, 0.25), 0.74).with_alpha(0.92),
        }
    });
    for (cell, mut border, mut bg) in nodes.p6().iter_mut() {
        let s = bridge.slots[cell.0];
        let b = if s.kind == 0 { NAVY } else { rarity_color(s.rarity) };
        if border.top != b {
            *border = BorderColor::all(b);
        }
        let ready = if s.cooldown > 0.0 { 0.55 } else { 1.0 };
        let col = tint[cell.0].with_alpha(0.85 * ready);
        if bg.0 != col {
            bg.0 = col;
        }
    }
    for (l, mut t) in texts.p7().iter_mut() {
        let key = ["[1]", "[2]", "[3]"][l.0];
        set_text(&mut t, format!("{key}  {}", labels[l.0]));
    }
    let want_touch = bridge.active && bridge.victory.is_none() && touch_ui && !dead && !bridge.intro && bridge.card.is_none();
    if mode.active != want_touch {
        mode.active = want_touch;
    }
    if want_touch {
        for i in 0..3 {
            if mode.labels[i] != labels[i] {
                mode.labels[i] = labels[i].clone();
            }
            let s = bridge.slots[i];
            mode.fill[i] = s.cooldown.clamp(0.0, 1.0);
            let c = if s.kind == 0 { Color::srgba(0.09, 0.14, 0.23, 0.6) } else { NAVY.mix(&rarity_color(s.rarity), 0.21).with_alpha(0.95) };
            if mode.tint[i] != Some(c) {
                mode.tint[i] = Some(c);
            }
        }
    }
}

/// Suppress repeated hints when standing over a full inventory. A collected item
/// lingers just long enough to read, even when the player runs straight through it.
#[derive(Default)]
pub struct Preview {
    last: Option<(usize, Kind, Rarity)>,
    until: f32,
    seen: f32,
}

impl Preview {
    fn track(&mut self, candidate: Option<(usize, Kind, Rarity)>, now: f32) -> Option<(Kind, Rarity)> {
        if let Some(next) = candidate {
            if self.last != candidate && (self.last.is_none() || now + 1.55 >= self.until) {
                self.last = Some(next);
                self.until = now + 2.4;
            }
            self.seen = now;
        } else if now - self.seen > 1.05 {
            self.last = None;
        }
        self.last.filter(|_| now < self.until).map(|(_, k, r)| (k, r))
    }
}

fn effect(k: Kind, r: Rarity) -> String {
    match k {
        Kind::Heart => format!("Restore {} HP", k.potency(r)),
        Kind::Cap => format!("Block {} damage for 15s", k.potency(r)),
        Kind::Boots => format!("Run faster for {}s", k.potency(r)),
        Kind::Flower => "Fire a stream of fireballs".into(),
        Kind::Bomb => "Lob a timed explosive".into(),
        Kind::Shell => "Bounce a shell off walls".into(),
        Kind::Quake => "Power up your next ground pound".into(),
        Kind::StarBurst => "Blast nearby rivals and gain immunity".into(),
        Kind::OneUp => k.hint().into(),
    }
}

fn loot_hud(
    mut bridge: ResMut<LssBridge>, pools: Res<Pools>, mut mode: ResMut<ModeButtons>,
    area: Res<SafeArea>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut slots: Query<(&SlotPicture, &mut ImageNode, &mut Node), Without<LootPanel>>,
    mut panel: Query<(&mut Node, &mut BorderColor), With<LootPanel>>,
    mut portrait: Query<&mut ImageNode, (With<LootPicture>, Without<SlotPicture>)>,
    mut lines: Query<(&LootLine, &mut Text, &mut TextColor)>,
) {
    let Some(shared) = &pools.shared else { return };
    let icon = |i: usize| bridge.slots[i].kind.checked_sub(1).and_then(|k| shared.icons.get(k as usize));
    for (slot, mut picture, mut node) in &mut slots {
        let image = icon(slot.0);
        set_display(&mut node, image.is_some());
        if let Some(handle) = image {
            if picture.image != *handle { picture.image = handle.clone(); }
        }
    }
    for i in 0..3 {
        let handle = if mode.active { icon(i) } else { None };
        if mode.icons[i].as_ref() != handle { mode.icons[i] = handle.cloned(); }
    }
    let playing = !bridge.intro && bridge.card.is_none() && bridge.spectate.is_none() && bridge.hud.hp > 0.0 && !bridge.hud.dropping;
    let mut closest = (560.0 * SCALE).powi(2);
    let mut candidate = None;
    if playing {
        if let Ok((camera, gt)) = cam.single() {
            for (i, p) in bridge.pickups.iter().enumerate() {
                let Some(k) = kind_of(p.kind) else { continue };
                let delta = p.pos - bridge.viewer;
                let d = delta.length_squared();
                if d >= closest || delta.y.abs() > 180.0 * SCALE { continue; }
                let Ok(screen) = camera.world_to_viewport(gt, p.pos + Vec3::Y * 80.0 * SCALE) else { continue };
                if !camera.logical_viewport_rect().is_some_and(|r| r.contains(screen)) { continue; }
                closest = d;
                candidate = Some((i, k, [Rarity::Common, Rarity::Rare, Rarity::Epic][p.aux as usize % 3]));
            }
        }
    }
    let time = bridge.time;
    let show = bridge.preview.track(candidate, time).filter(|_| playing);
    for (mut node, mut border) in &mut panel {
        set_display(&mut node, show.is_some());
        let bottom = Val::Px(MARGIN_Y.max(area.bottom) + if mode.active { 50.0 } else { 68.0 });
        if node.bottom != bottom { node.bottom = bottom; }
        if let Some((_, r)) = show { *border = BorderColor::all(rarity_color(r.idx() as u8)); }
    }
    let Some((k, r)) = show else { return };
    let handle = &shared.icons[ALL_KINDS.iter().position(|&v| v == k).unwrap()];
    for mut image in &mut portrait {
        if image.image != *handle { image.image = handle.clone(); }
    }
    for (line, mut label, mut color) in &mut lines {
        if line.0 {
            set_text(&mut label, format!("{}   {}", k.name(), r.label()));
            color.0 = rarity_color(r.idx() as u8).mix(&Color::WHITE, 0.38);
        } else {
            set_text(&mut label, effect(k, r));
        }
    }
}

fn update_map(
    bridge: Res<LssBridge>,
    mut map: ParamSet<(Query<&mut Node, With<MapCur>>, Query<&mut Node, With<MapNext>>, Query<&mut Node, With<MapMe>>, Query<&mut Node, With<MapPtr>>, Query<(&Marker, &mut Node)>)>,
) {
    let dead = bridge.spectate.is_some() || bridge.hud.hp <= 0.0;
    let m = bridge.map;
    let to =|p: [f32; 2]| -> (f32, f32) {
        let r = m.arena[2].max(1.0);
        let k = (MAP - 4.0) / 2.0 / r * 0.97;
        (MAP / 2.0 - 2.0 + (p[0] - m.arena[0]) * k, MAP / 2.0 - 2.0 + (p[1] - m.arena[1]) * k)
    };
    let circle = |n: &mut Node, c: [f32; 3], show: bool| {
        let r = m.arena[2].max(1.0);
        let k = (MAP - 4.0) / 2.0 / r * 0.97;
        let (x, y) = to([c[0], c[1]]);
        let rad = c[2] * k;
        n.left = Val::Px(x - rad);
        n.top = Val::Px(y - rad);
        n.width = Val::Px(rad * 2.0);
        n.height = Val::Px(rad * 2.0);
        set_display(n, show);
    };
    // `cur`/`next` are (x, z, r); the map's arena is (x, z, r) too.
    for mut n in map.p0().iter_mut() {
        circle(&mut n, [m.cur[0], m.cur[1], m.cur[2]], true);
    }
    for mut n in map.p1().iter_mut() {
        circle(&mut n, [m.next[0], m.next[1], m.next[2]], m.show_next);
    }
    for (marker, mut n) in map.p4().iter_mut() {
        let p = bridge.markers[marker.0];
        set_display(&mut n, p.is_some());
        if let Some([x, _, z]) = p {
            let (x, y) = to([x, z]);
            n.left = Val::Px(x - 5.5);
            n.top = Val::Px(y - 5.5);
        }
    }
    for mut n in map.p2().iter_mut() {
        let (x, y) = to(m.me);
        n.left = Val::Px(x - 4.0);
        n.top = Val::Px(y - 4.0);
    }
    for mut n in map.p3().iter_mut() {
        // A gold pip on the rim pointing at the next safe centre.
        let (cx, cy) = (m.next[0] - m.me[0], m.next[1] - m.me[1]);
        let l = cx.hypot(cy).max(1.0);
        let rim = MAP / 2.0 - 2.0;
        n.left = Val::Px(rim + cx / l * (rim - 3.0) - 3.5);
        n.top = Val::Px(rim + cy / l * (rim - 3.0) - 3.5);
        set_display(&mut n, m.show_next && !dead);
    }
}

fn update_spec(bridge: Res<LssBridge>, mut names: Query<&mut Text, With<SpecName>>) {
    for mut t in &mut names {
        set_text(&mut t, bridge.spectate.clone().unwrap_or_default());
    }
}

#[allow(clippy::type_complexity)]
fn update_tags(
    bridge: Res<LssBridge>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut nodes: Query<(&TagNode, &mut Node)>,
    mut names: Query<(&TagName, &mut Text, &mut TextColor)>,
    mut bars: Query<(&TagBar, &mut Node), Without<TagNode>>,
) {
    let Ok((camera, gt)) = cam.single() else { return };
    // The selected rival wins a crowded patch of screen, then the nearest rival.
    let mut labels: [Option<Vec2>; TAGS] = [None; TAGS];
    for (i, tag) in bridge.tags.iter().take(TAGS).enumerate() {
        let Ok(p) = camera.world_to_viewport(gt, tag.pos) else { continue };
        if !labels[..i].iter().flatten().any(|q| (q.x - p.x).abs() < 84.0 && (q.y - p.y).abs() < 23.0) {
            labels[i] = Some(p);
        }
    }
    for (n, mut node) in &mut nodes {
        let screen = labels[n.0];
        match screen {
            Some(s) => {
                set_display(&mut node, true);
                node.left = Val::Px(s.x - 45.0);
                node.top = Val::Px(s.y - 22.0);
            }
            None => set_display(&mut node, false),
        }
    }
    for (n, mut t, mut color) in &mut names {
        if let Some(tag) = bridge.tags.get(n.0) {
            let name = bridge.names.get(tag.id).map_or("", |s| s.as_str());
            let locked = bridge.target == Some(tag.id);
            color.0 = if locked { GOLD_HI } else { Color::WHITE };
            set_text(&mut t, if locked { format!("> {name} <") } else { name.to_string() });
        }
    }
    for (n, mut node) in &mut bars {
        if let Some(tag) = bridge.tags.get(n.0) {
            node.width = Val::Percent(tag.hp.clamp(0.0, 1.0) * 100.0);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------------------------

fn read_input(
    mut bridge: ResMut<LssBridge>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut touch: ResMut<TouchControls>,
    cells: Query<(&Interaction, &SlotCell), Changed<Interaction>>,
    spec: Query<(&Interaction, &SpecButton), Changed<Interaction>>,
    state: Res<AppState>,
    mut menu: MessageWriter<ReturnToMenu>,
) {
    if *state != AppState::Playing {
        return;
    }
    let bits = std::mem::take(&mut touch.mode_pressed);
    if bridge.intro || bridge.card.is_some() { return; }
    for (i, key) in [KeyCode::Digit1, KeyCode::Digit2].into_iter().enumerate() {
        bridge.slot_press[i] |= touch.is_held(crate::touch::Control::Mode(i as u8)) || keys.pressed(key);
    }
    for i in 0..3 {
        if bits & (1 << i) != 0 {
            bridge.slot_press[i] = true;
        }
    }
    for (k, i) in [(KeyCode::Digit1, 0), (KeyCode::Digit2, 1), (KeyCode::Digit3, 2)] {
        if keys.just_pressed(k) {
            bridge.slot_press[i] = true;
        }
    }
    for pad in &pads {
        bridge.dodge |= pad.just_pressed(GamepadButton::LeftTrigger);
        bridge.swap |= pad.just_pressed(GamepadButton::DPadDown);
        if pad.pressed(GamepadButton::DPadLeft) {
            bridge.slot_press[0] = true;
        }
        if pad.pressed(GamepadButton::DPadUp) {
            bridge.slot_press[1] = true;
        }
        if pad.just_pressed(GamepadButton::DPadRight) {
            bridge.slot_press[2] = true;
        }
    }
    for (i, c) in &cells {
        if *i == Interaction::Pressed {
            bridge.slot_press[c.0] = true;
        }
    }
    if bridge.spectate.is_some() {
        for (i, b) in &spec {
            if *i == Interaction::Pressed {
                match b {
                    SpecButton::Prev => bridge.spec_step = -1,
                    SpecButton::Next => bridge.spec_step = 1,
                    SpecButton::Menu => {
                        menu.write(ReturnToMenu);
                    }
                }
            }
        }
        if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyE) || pads.iter().any(|p| p.just_pressed(GamepadButton::RightTrigger)) {
            bridge.spec_step = 1;
        }
        if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyQ) || pads.iter().any(|p| p.just_pressed(GamepadButton::LeftTrigger)) {
            bridge.spec_step = -1;
        }
        if pads.iter().any(|p| p.just_pressed(GamepadButton::East)) {
            menu.write(ReturnToMenu);
        }
    }
}

fn arena_controls(
    mut bridge: ResMut<LssBridge>,
    mut line: Query<&mut Text, With<ArenaLine>>,
    mut swap: Query<(&mut Node, &ComputedNode, &UiGlobalTransform), With<Swap>>,
    touches: Res<Touches>, touch: Res<TouchControls>, mut focus: Local<bool>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    state: Res<AppState>, windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    area: Res<SafeArea>,
) {
    let playing = *state == AppState::Playing && bridge.victory.is_none() && !bridge.intro && bridge.card.is_none() && bridge.spectate.is_none() && bridge.hud.hp > 0.0;
    for mut t in &mut line {
        set_text(&mut t, if playing { [bridge.banner.as_str(), bridge.action.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n") } else { String::new() });
    }
    let show = playing && touch.visible && !bridge.hud.dropping && bridge.slots[..2].iter().any(|s| s.kind != 0);
    let mut rect = None;
    for (mut node, size, tr) in &mut swap {
        set_display(&mut node, show);
        let k = size.inverse_scale_factor();
        if show { rect = Some(Rect::from_center_size(tr.translation * k, size.size() * k)); }
    }
    bridge.dodge |= playing && touch.focus && !*focus;
    *focus = touch.focus;
    if !playing || bridge.hud.dropping { return; }
    let (Ok((camera, gt)), Ok(window)) = (cam.single(), windows.single()) else { return };
    for finger in touches.iter_just_pressed() {
        let p = finger.start_position();
        if rect.is_some_and(|r| r.contains(p)) {
            bridge.swap = true;
            continue;
        }
        let size = Vec2::new(window.width(), window.height());
        let inset = Vec3::new(area.left, area.right, area.bottom);
        if minimap_rect(size, &area).contains(p) || crate::touch::layout(size, inset).into_iter().chain(crate::touch::mode_layout(size, inset)).any(|(_,r)| r.contains(p)) { continue; }
        if let Some((id,_)) = bridge.tags.iter().filter_map(|tag| {
            let center = camera.world_to_viewport(gt, tag.pos).ok()? + Vec2::Y * 10.0;
            let d = center.distance(p);
            (d < 48.0).then_some((tag.id,d))
        }).min_by(|a,b|a.1.total_cmp(&b.1)) {
            bridge.lock = Some(id);
        }
    }
}

// Use the actual rendered bounds for multitouch, including offscreen cameras without mouse picking.
fn touch_actions(
    touches: Res<Touches>, state: Res<AppState>, mut bridge: ResMut<LssBridge>,
    buttons: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&CardButton>, Option<&SpecButton>), Or<(With<CardButton>, With<SpecButton>)>>,
    mut menu: MessageWriter<ReturnToMenu>,
) {
    if *state != AppState::Playing || bridge.intro { return; }
    for finger in touches.iter_just_pressed() {
        for (node, transform, visible, card, spec) in &buttons {
            let k = node.inverse_scale_factor();
            if !visible.get() || !Rect::from_center_size(transform.translation * k, node.size() * k).contains(finger.start_position()) { continue; }
            if bridge.card.is_some() && bridge.card_ready {
                match card {
                    Some(CardButton::Retry) => bridge.retry = true,
                    Some(CardButton::Spectate) => bridge.spectate_start = true,
                    Some(CardButton::Difficulty) => bridge.diff_press = true,
                    Some(CardButton::Cap) => bridge.cap_press = true,
                    Some(CardButton::Menu) => { menu.write(ReturnToMenu); }
                    _ => continue,
                }
            } else if bridge.spectate.is_some() && bridge.card.is_none() {
                match spec {
                    Some(SpecButton::Prev) => bridge.spec_step = -1,
                    Some(SpecButton::Next) => bridge.spec_step = 1,
                    Some(SpecButton::Menu) => { menu.write(ReturnToMenu); }
                    _ => continue,
                }
            }
            return;
        }
    }
}

fn card_input(mut bridge: ResMut<LssBridge>, buttons: Query<(&Interaction, &CardButton), Changed<Interaction>>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, state: Res<AppState>, mut menu: MessageWriter<ReturnToMenu>) {
    if bridge.card.is_none() || !bridge.card_ready || *state != AppState::Playing {
        return;
    }
    for (i, b) in &buttons {
        if *i == Interaction::Pressed {
            match b {
                CardButton::Retry => bridge.retry = true,
                CardButton::Spectate => bridge.spectate_start = true,
                CardButton::Difficulty => bridge.diff_press = true,
                CardButton::Cap => bridge.cap_press = true,
                CardButton::Menu => {
                    menu.write(ReturnToMenu);
                }
            }
        }
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::KeyR) || pads.iter().any(|p| p.just_pressed(GamepadButton::South)) {
        bridge.retry = true;
    }
    // Gamepad: X changes the bots' difficulty, Y spectates, B leaves (the card's other buttons).
    for pad in &pads {
        if pad.just_pressed(GamepadButton::West) {
            bridge.diff_press = true;
        }
        if pad.just_pressed(GamepadButton::North) {
            bridge.spectate_start = true;
        }
        if pad.just_pressed(GamepadButton::East) {
            menu.write(ReturnToMenu);
        }
    }
}

/// Menus (pause, settings) draw over the game; hide ours meanwhile so it cannot take their taps.
fn overlay_display(state: Res<AppState>, bridge: Res<LssBridge>, mut roots: Query<(&mut Node, Has<HudRoot>), With<Overlay>>) {
    for (mut n, hud) in &mut roots {
        let d = if *state == AppState::Playing && !(hud && (bridge.victory.is_some() || bridge.card.is_some())) { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_holds_then_expires_and_rearms() {
        let first = (0, Kind::Boots, Rarity::Epic);
        let second = (1, Kind::Cap, Rarity::Common);
        let mut p = Preview::default();
        assert_eq!(p.track(Some(first), 0.0), Some((Kind::Boots, Rarity::Epic)));
        assert_eq!(p.track(Some(second), 0.2), Some((Kind::Boots, Rarity::Epic)));
        assert_eq!(p.track(Some(second), 1.0), Some((Kind::Cap, Rarity::Common)));
        assert_eq!(p.track(None, 1.6), Some((Kind::Cap, Rarity::Common)));
        assert_eq!(p.track(Some(second), 3.5), None);
        assert_eq!(p.track(None, 5.0), None);
        assert!(p.track(Some(second), 5.1).is_some());
        for r in [Rarity::Common, Rarity::Rare, Rarity::Epic] {
            for k in [Kind::Heart, Kind::Boots, Kind::Cap] {
                assert!(effect(k, r).contains(&k.potency(r).to_string()));
            }
        }
    }

    #[test]
    fn chest_lid_opens_on_its_hinge_and_settles() {
        let tip = Vec3::Z * 84.0;
        assert_eq!(lid_angle(0.0), 0.0);
        assert!((Quat::from_rotation_x(lid_angle(0.1)) * tip).y > 70.0);
        assert!(lid_angle(0.28) < lid_angle(0.42));
        assert_eq!(lid_angle(0.42), lid_angle(4.9));
        assert!((Quat::from_rotation_x(lid_angle(0.42)) * tip).z < 0.0);
    }

    /// Measure the actual geometry, including trim, through a complete hover cycle.
    #[test]
    fn floor_items_clear_the_ground_through_their_bob() {
        for kind in 0..9 {
            let bottom = loot::pickup(ALL_KINDS[kind]).bounds().0.y;
            for scale in [0.7f32, 1.0, 1.15, 1.3] {
                for k in 0..20 {
                    let bob = (k as f32 * 0.4).sin() * 9.0;
                    let low = item_lift(kind, scale, bob) + bottom * scale;
                    assert!(low >= 9.9, "item {kind} at x{scale}: lowest point {low:.1} over the ground");
                }
            }
        }
    }

    #[test]
    fn bridge_reset_sizes_every_list_and_clears_state() {
        let mut b = LssBridge::default();
        b.slot_press = [true; 3];
        b.retry = true;
        b.feed.push(FeedLine { text: "x".into(), age: 0.0, mine: false });
        b.reset(vec!["YOU".into()]);
        assert_eq!((b.pickups.len(), b.shots.len(), b.rings.len()), (PICKUP_SLOTS, SHOT_SLOTS, RING_SLOTS));
        assert!(b.feed.is_empty() && !b.retry && b.slot_press == [false; 3] && b.card.is_none());
        assert!(b.pickups.iter().all(|p| p.kind == 0));
    }

    #[test]
    fn caps_are_distinct_and_text_is_ascii() {
        let caps: std::collections::HashSet<u32> = (0..MAX_FIGHTERS).map(cap_color).collect();
        assert_eq!(caps.len(), MAX_FIGHTERS, "every Mario needs his own cap colour");
        for n in NAMES {
            assert!(clean(n.to_string()).is_ascii(), "{n}");
        }
        for k in ALL_KINDS {
            assert!(clean(k.name().to_string()).is_ascii() && clean(k.hint().to_string()).is_ascii());
        }
        assert!(zone_line(&Hud { stage: 1, phase: 2, zone_secs: 20.0, ..default() }).0.is_ascii());
    }

    /// On phones (874x402 and friends, with notch insets) the slot buttons, minimap, pause and
    /// stick/action buttons must all fit the screen and never overlap each other.
    #[test]
    fn phone_hud_layout_has_no_overlaps() {
        use crate::touch::{layout, mode_layout, pause_rect};
        let phones = [
            (Vec2::new(874.0, 402.0), SafeArea { left: 62.0, right: 62.0, bottom: 21.0, top: 0.0 }),
            (Vec2::new(844.0, 390.0), SafeArea { left: 47.0, right: 47.0, bottom: 21.0, top: 0.0 }),
            (Vec2::new(932.0, 430.0), SafeArea { left: 62.0, right: 62.0, bottom: 21.0, top: 0.0 }),
            (Vec2::new(667.0, 375.0), SafeArea::default()),
        ];
        let overlaps = |a: Rect, b: Rect| a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y;
        for (size, area) in phones {
            let inset = Vec3::new(area.left, area.right, area.bottom);
            let mut rects: Vec<(String, Rect)> = layout(size, inset).into_iter().map(|(c, r)| (format!("{c:?}"), r)).collect();
            rects.extend(mode_layout(size, inset).into_iter().map(|(c, r)| (format!("{c:?}"), r)));
            rects.push(("pause".into(), pause_rect(size, area.right, area.top)));
            rects.push(("minimap".into(), minimap_rect(size, &area)));
            for (name, r) in &rects {
                assert!(r.min.x >= 0.0 && r.max.x <= size.x && r.min.y >= 0.0 && r.max.y <= size.y, "{name} off screen at {size}: {r:?}");
            }
            for i in 0..rects.len() {
                for j in i + 1..rects.len() {
                    assert!(!overlaps(rects[i].1, rects[j].1), "{} overlaps {} at {size}", rects[i].0, rects[j].0);
                }
            }
        }
    }

    #[test]
    fn zone_line_follows_the_stage() {
        for stage in 0..4 {
            let (s, _) = zone_line(&Hud { stage, phase: 3, zone_secs: 65.0, ..default() });
            assert!(!s.is_empty());
        }
        assert!(zone_line(&Hud { stage: 1, phase: 3, zone_secs: 65.0, ..default() }).0.contains("1:05"));
        assert!(zone_line(&Hud { stage: 2, phase: 3, zone_secs: 9.0, ..default() }).0.contains("closing"));
    }
}

#[cfg(test)]
mod pad_tests {
    use super::*;
    use crate::last_input::testing::*;

    fn card() -> Card {
        Card { kind: CardKind::Out, place: 3, total: 8, kills: 1, secs: 12.0, best_place: 2, wins: 0, streak: 0, longest: 0, new_best: false, winner: String::new(), can_spectate: true, difficulty: 1, unlocks: vec![], next_unlock: String::new(), cap: "CLASSIC".into() }
    }

    #[test]
    fn the_result_card_is_fully_reachable_with_a_gamepad() {
        let (mut app, pad) = base_app();
        app.init_resource::<LssBridge>().add_systems(Update, card_input);
        {
            let mut b = app.world_mut().resource_mut::<LssBridge>();
            b.card = Some(card());
            b.card_ready = true;
        }
        tap_update(&mut app, pad, GamepadButton::South);
        assert!(std::mem::take(&mut app.world_mut().resource_mut::<LssBridge>().retry), "A plays again");
        tap_update(&mut app, pad, GamepadButton::West);
        assert!(std::mem::take(&mut app.world_mut().resource_mut::<LssBridge>().diff_press), "X cycles the bot difficulty");
        tap_update(&mut app, pad, GamepadButton::North);
        assert!(std::mem::take(&mut app.world_mut().resource_mut::<LssBridge>().spectate_start), "Y spectates");
        tap_update(&mut app, pad, GamepadButton::East);
        assert!(left_to_hub(&mut app), "B leaves");
    }
}
