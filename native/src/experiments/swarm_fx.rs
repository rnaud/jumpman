//! Star Swarm attack visuals in the shared N64 look (`fx::n64`). `swarm_view::sync_render` keeps owning the pooled
//! entities and their transforms; this module runs right after it and swaps each pooled effect entity onto an
//! [`N64Fx`] material (once per entity), re-meshes the ones that want a different shape (rings become low-poly rings,
//! discs, pie slices or camera-facing sprites), and drives the per-frame state from the same bridge lists. It also owns
//! a few extra pooled layers the old look never had: lightning bolts over strike rings, kill pops, and the level-up
//! and chest bursts. With `JUMPMAN_FX_QUALITY=off` none of this runs and the original flat materials stay.
//!
//! Everything is pooled (fixed arrays sized once), materials are shared per weapon where they carry no per-effect
//! state, and an asset is only written when its state actually changed.
use super::swarm_core::*;
use super::swarm_view::{Pools, SwarmBridge};
use super::XpEntity;
use crate::fx::n64::{self, pat, Mount, N64Fx, N64Meshes};
use crate::render::SCALE;
use bevy::mesh::MeshTag;
use crate::render::drape::Drape;
use bevy::prelude::*;

/// A pickup's sprite: (ICON variant, sRGB colour, sprite half size in SM64 units) by its look (gem tiers 0..=2, heart,
/// chest, magnet, bomb).
fn gem_look(look: u8) -> (u32, [f32; 3], f32) {
    match look {
        // The colours of the old flat pickups, so a tier still reads at a glance.
        0 => (0, [1.0, 0.85, 0.1], 40.0),
        1 => (0, [0.3, 0.65, 1.0], 44.0),
        2 => (0, [1.0, 0.3, 0.3], 48.0),
        3 => (1, [1.0, 0.45, 0.65], 44.0),
        4 => (2, [1.0, 0.72, 0.15], 70.0),
        5 => (3, [0.35, 0.95, 1.0], 44.0),
        _ => (4, [0.95, 0.25, 0.1], 44.0),
    }
}

const POPS: usize = 28;
/// Pickup sparkles alive at once (a magnet sweep collects dozens of gems: the extra ones go unmarked).
const SPARKLES: usize = 24;
/// A pickup taken closer than this to the player (world units) sparkles; one that just went out of draw range does not.
const SPARKLE_RANGE: f32 = 3.0;

/// An XP gem (tiers 0..=2) is drawn as a lit crystal; the other pickups stay sprites.
fn is_crystal(look: u8) -> bool {
    look <= 2
}

/// A shot's trail: (half width, length) in world units for a bolt of drawn scale `scale` (1 = a 42-unit bolt). The tip is
/// as wide as the ribbon and round (`pat_trail`); the tail behind it is about one and a half tips long.
fn trail_size(scale: f32) -> (f32, f32) {
    // Capped: a big Area/Power-Tome fireball keeps a small tip (the hit is the same; a wide tip hid the hero).
    let half = (42.0 * scale * 0.45).min(24.0) * SCALE;
    (half, half * 5.0)
}

/// How many of the player's own ring-list effects (novas, quakes, slashes, blasts, frost, ground zones) can be on screen at
/// full strength; past it they all dim together so a late build does not white out the hero and the foes. The swarm's
/// threats (meteor warnings) are not counted and never dim.
const OWN_FX_BUDGET: f32 = 5.0;
/// Bolt sprites at full strength; past it the shared bolt materials dim.
const BOLT_BUDGET: f32 = 14.0;

/// The dimming of a layer with `n` live effects against a `budget` (never below a floor, so nothing vanishes).
pub fn crowd_dim(n: usize, budget: f32) -> f32 {
    if (n as f32) <= budget { 1.0 } else { (budget / n as f32).sqrt().max(0.4) }
}

/// A ring-list kind the player's own weapons make (as opposed to the swarm's warnings).
fn own_effect(kind: u8) -> bool {
    !matches!(kind, 0 | 9 | 13 | 14)
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Ring,
    Disc,
    Sector,
}

/// How a ring-list kind is drawn.
#[derive(Clone, Copy)]
struct Look {
    pattern: f32,
    variant: u32,
    color: [f32; 3],
    additive: bool,
    shape: Shape,
}

fn ring_look(kind: u8) -> Look {
    let l = |pattern, variant, color, additive, shape| Look { pattern, variant, color, additive, shape };
    match kind {
        // The player's rings and zones: a bright edge over a faint inside (`pat::SOFT`), so the foes and the ground stay
        // readable under them. The swarm's meteor warning keeps its solid danger band.
        1 => l(pat::RING, pat::SOFT, [0.5, 0.95, 1.0], true, Shape::Ring),
        2 => l(pat::RING, 1 + pat::SOFT, [1.0, 0.65, 0.2], true, Shape::Ring),
        4 => l(pat::RING, 2 + pat::SOFT, [1.0, 0.95, 0.45], true, Shape::Ring),
        5 => l(pat::RING, 4 + pat::SOFT, [0.95, 0.97, 1.0], true, Shape::Ring),
        // An explosion: a flash, a thin ring and a few sparks instead of a cloud.
        6 => l(pat::BLAST, 0, [1.0, 0.6, 0.2], true, Shape::Disc),
        7 => l(pat::SLASH, 0, [0.42, 0.78, 1.0], true, Shape::Sector),
        8 => l(pat::RING, 3 + pat::SOFT, [0.55, 0.85, 1.0], true, Shape::Ring),
        9 => l(pat::RING, 2, [1.0, 0.2, 0.12], true, Shape::Ring),
        // Attack warnings: the blast circle in the meteor's danger band, a charge lane as a red stretched zone.
        13 => l(pat::RING, 2, [0.95, 0.1, 0.06], false, Shape::Ring),
        14 => l(pat::ZONE, 4, [0.95, 0.1, 0.06], false, Shape::Disc),
        10 => l(pat::ZONE, pat::SOFT, [1.0, 0.42, 0.1], true, Shape::Disc),
        11 => l(pat::ZONE, 1 + pat::SOFT, [0.45, 0.9, 0.25], false, Shape::Disc),
        12 => l(pat::ZONE, 2 + pat::SOFT, [0.5, 0.2, 0.85], false, Shape::Disc),
        _ => l(pat::RING, pat::SOFT, [1.0, 0.5, 0.8], true, Shape::Ring),
    }
}

fn ring_material(look: &Look, slot: usize) -> N64Fx {
    let c = look.color;
    N64Fx::new(look.pattern, Color::srgb(c[0], c[1], c[2]), look.additive).mount(Mount::Mesh).snap(3.0).variant(look.variant).seed(slot as f32 * 0.173 % 1.0)
}

#[derive(Clone, Copy, Default)]
struct Sparkle {
    on: bool,
    born: f32,
    pos: Vec3,
    color: [f32; 3],
}

#[derive(Clone, Copy, Default)]
struct Pop {
    on: bool,
    born: f32,
    life: f32,
    pos: Vec3,
    size: f32,
    color: [f32; 3],
}

#[derive(Resource, Default)]
pub struct SwarmFx {
    built: bool,
    bolt: Vec<Handle<N64Fx>>,
    orb: Handle<N64Fx>,
    orbit: Handle<N64Fx>,
    boom: Handle<N64Fx>,
    marker: Handle<N64Fx>,
    /// XP gems, hearts, chests, magnets and bombs: one tagged sprite material for all of them.
    icon: Handle<N64Fx>,
    post: Handle<N64Fx>,
    beacon: Vec<Handle<N64Fx>>,
    /// One material per ring slot (a slot changes kind when it is reused).
    ring: Vec<Handle<N64Fx>>,
    ring_kind: Vec<u8>,
    /// Lightning over strike rings, one per ring slot.
    bolts: Vec<(Entity, Handle<N64Fx>)>,
    pops: Vec<(Entity, Handle<N64Fx>)>,
    pop_state: [Pop; POPS],
    prev_kind: Vec<u8>,
    prev_pos: Vec<Vec3>,
    prev_level: u32,
    prev_chests: u32,
    /// The bolt materials' current crowd dimming.
    bolt_dim: f32,
    /// Each bolt slot's last position and heading (a trail points back along it).
    bolt_prev: Vec<(u8, Vec3, Vec3)>,
    /// XP crystals, their ground shadows and halos (all tagged, one material each).
    crystal: Handle<N64Fx>,
    shadow: Handle<N64Fx>,
    glow: Handle<N64Fx>,
    /// Per gem slot: its shadow and halo entities (spawned the first time the slot is used).
    gem_extra: Vec<Option<(Entity, Entity)>>,
    /// Per gem slot: what it showed last frame (kind, position, look), to sparkle the ones the player picks up.
    prev_gem: Vec<(u8, Vec3, u8)>,
    sparkles: Vec<Entity>,
    sparkle_state: [Sparkle; SPARKLES],
    /// The set of pickups picked up: one tagged star material.
    sparkle: Handle<N64Fx>,
}

/// Forget the handles once the mode is left (the entities go with the experiment).
pub fn reset(mut fx: ResMut<SwarmFx>) {
    if fx.built {
        *fx = SwarmFx::default();
    }
}

impl SwarmFx {
    fn spawn_sparkle(&mut self, now: f32, pos: Vec3, color: [f32; 3]) {
        if let Some(i) = self.sparkle_state.iter().position(|p| !p.on) {
            self.sparkle_state[i] = Sparkle { on: true, born: now, pos, color };
        }
    }
    fn spawn_pop(&mut self, now: f32, pos: Vec3, size: f32, life: f32, color: [f32; 3]) {
        if let Some(i) = self.pop_state.iter().position(|p| !p.on) {
            self.pop_state[i] = Pop { on: true, born: now, life, pos, size, color };
        }
    }
}

fn build(fx: &mut SwarmFx, commands: &mut Commands, mats: &mut Assets<N64Fx>, meshes: &N64Meshes, bridge: &SwarmBridge) {
    let c = |r, g, b| Color::srgb(r, g, b);
    // Shots: a small hot tip with a short thin tail (star shot, fireball, missile, sword beam).
    fx.bolt = vec![
        mats.add(N64Fx::new(pat::TRAIL, c(1.0, 0.9, 0.3), true).mount(Mount::Ribbon).snap(2.0)),
        mats.add(N64Fx::new(pat::TRAIL, c(1.0, 0.5, 0.12), true).mount(Mount::Ribbon).snap(2.0).variant(1).seed(0.4)),
        mats.add(N64Fx::new(pat::TRAIL, c(1.0, 0.32, 0.3), true).mount(Mount::Ribbon).snap(2.0)),
        mats.add(N64Fx::new(pat::TRAIL, c(0.55, 0.95, 1.0), true).mount(Mount::Ribbon).snap(2.0)),
    ];
    fx.bolt_prev = vec![(0, Vec3::ZERO, Vec3::Z); bridge.bolts.len()];
    fx.crystal = mats.add(N64Fx::new(pat::GEM, Color::WHITE, false).snap(2.0).tagged());
    fx.shadow = mats.add(N64Fx::new(pat::SHADOW, Color::WHITE, false).tagged());
    fx.glow = mats.add(N64Fx::new(pat::GLOW, Color::WHITE, true).mount(Mount::Sprite).snap(2.0).tagged());
    fx.sparkle = mats.add(N64Fx::new(pat::STAR, Color::WHITE, true).mount(Mount::Sprite).snap(2.0).spin(5.0).tagged());
    fx.gem_extra = vec![None; bridge.gems.len()];
    fx.prev_gem = vec![(0, Vec3::ZERO, 0); bridge.gems.len()];
    fx.orb = mats.add(N64Fx::new(pat::ORB, c(0.85, 0.35, 1.0), false).mount(Mount::Sprite).snap(2.0));
    fx.orbit = mats.add(N64Fx::new(pat::BLADE, c(0.45, 0.95, 1.0), true).mount(Mount::Sprite).snap(2.0).spin(7.0));
    fx.boom = mats.add(N64Fx::new(pat::BOOM, c(0.55, 1.0, 0.8), true).mount(Mount::Sprite).snap(2.0));
    fx.icon = mats.add(N64Fx::new(pat::ICON, Color::WHITE, false).mount(Mount::Sprite).snap(2.0).tagged());
    fx.marker = mats.add(N64Fx::new(pat::RING, c(0.7, 1.0, 1.0), true).variant(6).snap(2.0));
    fx.post = mats.add(N64Fx::new(pat::PILLAR, c(1.0, 0.45, 0.12), true).extent(1.0 / (380.0 * SCALE)));
    fx.beacon = vec![mats.add(N64Fx::new(pat::PILLAR, c(1.0, 0.3, 0.2), true).extent(1.0 / (750.0 * SCALE)).seed(0.3)), mats.add(N64Fx::new(pat::PILLAR, c(1.0, 0.85, 0.2), true).extent(1.0 / (750.0 * SCALE)).seed(0.6))];
    fx.ring = (0..bridge.rings.len()).map(|i| mats.add(ring_material(&ring_look(1), i))).collect();
    fx.ring_kind = vec![0; bridge.rings.len()];
    // The extra layers carry their mesh and material from the start (`adopt` only restyles entities that have a mesh).
    let hidden = |commands: &mut Commands, mesh: &Handle<Mesh>, m: &Handle<N64Fx>| commands.spawn((XpEntity, Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster)).id();
    fx.bolts = (0..RING_SLOTS)
        .map(|i| {
            let m = mats.add(N64Fx::new(pat::BEAM, c(1.0, 0.95, 0.5), true).mount(Mount::Ribbon).seed(i as f32 * 0.31 % 1.0));
            (hidden(commands, &meshes.ribbon, &m), m)
        })
        .collect();
    fx.pops = (0..POPS)
        .map(|i| {
            let m = mats.add(N64Fx::new(pat::POP, c(1.0, 0.95, 0.6), true).mount(Mount::Sprite).snap(2.0).variant(1).seed(i as f32 * 0.137 % 1.0));
            (hidden(commands, &meshes.quad, &m), m)
        })
        .collect();
    fx.sparkles = (0..SPARKLES)
        .map(|i| {
            let e = hidden(commands, &meshes.quad, &fx.sparkle);
            commands.entity(e).insert(MeshTag::new(n64::pack_tag([1.0; 3], 0.0, 0.0, 0, i as f32 * 0.29)));
            e
        })
        .collect();
    fx.prev_kind = vec![0; bridge.enemies.len()];
    fx.prev_pos = vec![Vec3::ZERO; bridge.enemies.len()];
    fx.built = true;
}

/// Put `e` on `mat` (and `mesh` when given); legacy materials are dropped once.
fn adopt(commands: &mut Commands, e: Entity, mesh: Option<&Handle<Mesh>>, mat: &Handle<N64Fx>, look: &Query<(&Mesh3d, Has<MeshMaterial3d<StandardMaterial>>, Option<&MeshMaterial3d<N64Fx>>, Option<&Drape>)>) {
    let Ok((m, legacy, cur, drape)) = look.get(e) else { return };
    let new_mat = cur.is_none_or(|c| c.0 != *mat);
    // A ground effect shows a draped copy of its flat mesh: compare against the mesh it was draped from.
    let new_mesh = mesh.filter(|h| !Drape::shows(drape, &m.0, h));
    if !legacy && !new_mat && new_mesh.is_none() {
        return;
    }
    let mut ec = commands.entity(e);
    if legacy {
        ec.remove::<MeshMaterial3d<StandardMaterial>>();
    }
    if new_mat {
        ec.insert(MeshMaterial3d(mat.clone()));
    }
    if let Some(h) = new_mesh {
        ec.insert(Mesh3d(h.clone()));
    }
}

/// Set an entity's `MeshTag` (only when it changed; inserted the first time).
fn set_tag(commands: &mut Commands, tags: &mut Query<&mut MeshTag>, e: Entity, tag: u32) {
    match tags.get_mut(e) {
        Ok(mut t) => {
            if t.value != tag {
                t.value = tag;
            }
        }
        Err(_) => {
            commands.entity(e).insert(MeshTag::new(tag));
        }
    }
}

fn touch(mats: &mut Assets<N64Fx>, h: &Handle<N64Fx>, color: [f32; 3], k: f32, intensity: f32) {
    if mats.get(h).is_some_and(|m| {
        let mut probe = m.clone();
        probe.set(color, k, intensity)
    }) {
        if let Some(mut m) = mats.get_mut(h) {
            m.set(color, k, intensity);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn style(
    mut commands: Commands,
    mut fx: ResMut<SwarmFx>,
    meshes: Res<N64Meshes>,
    mut mats: ResMut<Assets<N64Fx>>,
    bridge: Res<SwarmBridge>,
    pools: Res<Pools>,
    time: Res<Time>,
    look: Query<(&Mesh3d, Has<MeshMaterial3d<StandardMaterial>>, Option<&MeshMaterial3d<N64Fx>>, Option<&Drape>)>,
    mut tfs: Query<(&mut Transform, &mut Visibility)>,
    mut tags: Query<&mut MeshTag>,
) {
    if !pools.ready() {
        return;
    }
    // The pooled extras vanish with the experiment's entities (a retry): rebuild then.
    if fx.built && fx.pops.first().is_some_and(|(e, _)| !tfs.contains(*e)) {
        *fx = SwarmFx::default();
    }
    if !fx.built {
        // The extra layers spawned here show up next frame; the pooled entities are restyled right away.
        build(&mut fx, &mut commands, &mut mats, &meshes, &bridge);
    }
    let fx = &mut *fx;
    let now = time.elapsed_secs();

    // Bolts: star shot, fireball, missile, sword beam as a hot tip on a short tail pointing back the way it came (dimmer
    // when there are many).
    for (i, slot) in pools.bolt.iter().enumerate() {
        let Some((e, which)) = *slot else { continue };
        adopt(&mut commands, e, Some(&meshes.ribbon), &fx.bolt[which as usize], &look);
        let item = bridge.bolts[i];
        let (pk, ppos, pdir) = fx.bolt_prev[i];
        if item.kind == 0 {
            fx.bolt_prev[i].0 = 0;
            continue;
        }
        let step = Vec3::new(item.pos.x - ppos.x, 0.0, item.pos.z - ppos.z);
        // A fresh shot has no past yet: it keeps the slot's last heading for its first frame.
        let dir = if pk == item.kind && step.length_squared() > 1e-6 { step.normalize() } else { pdir };
        fx.bolt_prev[i] = (item.kind, item.pos, dir);
        if let Ok((mut tf, _)) = tfs.get_mut(e) {
            let (half, len) = trail_size(tf.scale.x);
            tf.rotation = Quat::from_rotation_arc(Vec3::Z, dir);
            tf.scale = Vec3::new(half, 1.0, len);
            tf.translation = item.pos - dir * len * 0.3;
        }
    }
    let live_bolts = bridge.bolts.iter().filter(|b| b.kind != 0).count();
    // The player's shots and rings also follow the EFFECTS OPACITY setting.
    let bolt_dim = crowd_dim(live_bolts, BOLT_BUDGET) * crate::fx::n64::opacity();
    if (bolt_dim - fx.bolt_dim).abs() > 0.03 || fx.bolt_dim == 0.0 {
        fx.bolt_dim = bolt_dim;
        for h in &fx.bolt {
            if mats.get(h).is_some_and(|m| m.clone().set_intensity(bolt_dim)) {
                if let Some(mut m) = mats.get_mut(h) {
                    m.set_intensity(bolt_dim);
                }
            }
        }
    }
    for (i, e) in pools.orb.iter().enumerate() {
        let Some(e) = *e else { continue };
        adopt(&mut commands, e, Some(&meshes.quad), &fx.orb, &look);
        if bridge.orbs[i].kind != 0 {
            if let Ok((mut tf, _)) = tfs.get_mut(e) {
                // A foe's shot: still the darkest thing on screen, but no wider than a Goomba.
                tf.scale *= 38.0 * SCALE * 1.05;
            }
        }
    }
    for (i, e) in pools.orbit.iter().enumerate() {
        let Some(e) = *e else { continue };
        adopt(&mut commands, e, Some(&meshes.quad), &fx.orbit, &look);
        if bridge.orbit[i].kind != 0 {
            if let Ok((mut tf, _)) = tfs.get_mut(e) {
                tf.scale *= 52.0 * SCALE * 1.5;
            }
        }
    }
    for (i, e) in pools.boom.iter().enumerate() {
        let Some(e) = *e else { continue };
        adopt(&mut commands, e, Some(&meshes.quad), &fx.boom, &look);
        if bridge.booms[i].kind != 0 {
            if let Ok((mut tf, _)) = tfs.get_mut(e) {
                tf.scale *= 60.0 * SCALE * 1.5;
            }
        }
    }
    // Pickups: XP gems are small lit crystals turning over a ground shadow in a faint halo; hearts, chests, magnets and
    // bombs are 16-texel sprites that turn like the console's. A gem the player picks up leaves a sparkle.
    let me = bridge.marker.pos;
    for (i, slot) in pools.gem.iter().enumerate() {
        let Some((e, _)) = *slot else { continue };
        let item = bridge.gems[i];
        let look_id = item.aux as u8;
        let (prev_kind, prev_pos, prev_look) = fx.prev_gem[i];
        if prev_kind != 0 && item.kind == 0 && prev_pos.distance_squared(me) < SPARKLE_RANGE * SPARKLE_RANGE {
            fx.spawn_sparkle(now, prev_pos, gem_look(prev_look).1);
        }
        fx.prev_gem[i] = (item.kind, item.pos, look_id);
        let crystal = item.kind != 0 && is_crystal(look_id);
        let extra = *fx.gem_extra[i].get_or_insert_with(|| {
            let sh = commands.spawn((XpEntity, Mesh3d(meshes.quad.clone()), MeshMaterial3d(fx.shadow.clone()), MeshTag::new(0), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster)).id();
            let gl = commands.spawn((XpEntity, Mesh3d(meshes.quad.clone()), MeshMaterial3d(fx.glow.clone()), MeshTag::new(0), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster)).id();
            (sh, gl)
        });
        let want = if item.kind != 0 { Visibility::Inherited } else { Visibility::Hidden };
        let want_glow = if crystal { Visibility::Inherited } else { Visibility::Hidden };
        if item.kind == 0 {
            for x in [extra.0, extra.1] {
                if let Ok((_, mut v)) = tfs.get_mut(x) {
                    if *v != Visibility::Hidden {
                        *v = Visibility::Hidden;
                    }
                }
            }
            continue;
        }
        let (variant, color, radius) = gem_look(look_id);
        let half = if crystal { super::swarm::GEM_CRYSTAL_HALF } else { radius };
        adopt(&mut commands, e, Some(if crystal { &meshes.crystal } else { &meshes.quad }), if crystal { &fx.crystal } else { &fx.icon }, &look);
        let mut size = 0.0;
        if let Ok((mut tf, _)) = tfs.get_mut(e) {
            tf.scale *= half * SCALE;
            size = tf.scale.y;
            if crystal {
                tf.rotation = Quat::from_rotation_y(bridge.time * 2.4 + i as f32 * 0.7) * Quat::from_rotation_z(0.18);
            }
        }
        let tag = n64::pack_tag(color, 1.0, 0.0, variant, i as f32 * 0.137);
        set_tag(&mut commands, &mut tags, e, tag);
        // The shadow lies on the floor under it (`yaw` carries the floor height), smaller as the gem bobs higher.
        if let Ok((mut tf, mut v)) = tfs.get_mut(extra.0) {
            if *v != want {
                *v = want;
            }
            let hover = (item.pos.y - size - item.yaw).max(0.0);
            let r = size * if crystal { 0.85 } else { 0.7 } / (1.0 + hover * 2.0);
            tf.translation = Vec3::new(item.pos.x, item.yaw + 0.03, item.pos.z);
            tf.rotation = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            tf.scale = Vec3::new(r, r, 1.0);
        }
        set_tag(&mut commands, &mut tags, extra.0, n64::pack_tag([0.0; 3], 1.0, 0.0, 0, 0.0));
        if let Ok((mut tf, mut v)) = tfs.get_mut(extra.1) {
            if *v != want_glow {
                *v = want_glow;
            }
            tf.translation = item.pos;
            tf.rotation = Quat::IDENTITY;
            tf.scale = Vec3::splat(size * 2.0);
        }
        if crystal {
            set_tag(&mut commands, &mut tags, extra.1, n64::pack_tag(color, 0.5, 0.0, 0, i as f32 * 0.137));
        }
    }
    // Pickup sparkles: a small star in the gem's colour that pops and shrinks where it was taken.
    for (i, sp) in fx.sparkle_state.iter_mut().enumerate() {
        let e = fx.sparkles[i];
        let Ok((mut tf, mut v)) = tfs.get_mut(e) else { continue };
        let k = (now - sp.born) / 0.32;
        if !sp.on || k >= 1.0 {
            sp.on = false;
            if *v != Visibility::Hidden {
                *v = Visibility::Hidden;
            }
            continue;
        }
        if *v != Visibility::Inherited {
            *v = Visibility::Inherited;
        }
        tf.translation = sp.pos + Vec3::Y * (0.25 + k * 0.35);
        tf.scale = Vec3::splat(0.42 * (1.0 + 0.4 * (1.0 - k)));
        set_tag(&mut commands, &mut tags, e, n64::pack_tag(sp.color, 1.0 - k * k, k, 0, i as f32 * 0.29));
    }
    if let Some(e) = pools.marker {
        adopt(&mut commands, e, Some(&meshes.ring), &fx.marker, &look);
    }
    for e in pools.post.iter().flatten() {
        adopt(&mut commands, *e, None, &fx.post, &look);
    }
    for (e, which) in pools.beacon.iter().flatten() {
        adopt(&mut commands, *e, None, &fx.beacon[*which as usize & 1], &look);
    }

    // Rings and ground zones.
    let own = bridge.rings.iter().filter(|r| own_effect(r.kind)).count();
    let own_dim = crowd_dim(own, OWN_FX_BUDGET) * crate::fx::n64::opacity();
    for (i, slot) in pools.ring.iter().enumerate() {
        let Some((e, _, _)) = slot else { continue };
        let item = bridge.rings[i];
        let strike = &fx.bolts[i.min(RING_SLOTS - 1)];
        if item.kind == 0 {
            if i < RING_SLOTS {
                if let Ok((_, mut v)) = tfs.get_mut(strike.0) {
                    if *v != Visibility::Hidden {
                        *v = Visibility::Hidden;
                    }
                }
            }
            continue;
        }
        let kind = item.kind;
        let lk = ring_look(kind);
        if fx.ring_kind[i] != kind {
            fx.ring_kind[i] = kind;
            if let Some(mut m) = mats.get_mut(&fx.ring[i]) {
                *m = ring_material(&lk, i);
            }
        }
        let mesh = match lk.shape {
            Shape::Ring => &meshes.ring,
            Shape::Disc => &meshes.disc,
            Shape::Sector => &meshes.sector,
        };
        adopt(&mut commands, *e, Some(mesh), &fx.ring[i], &look);
        let k = 1.0 - item.aux;
        let intensity = match kind {
            10 => 0.75,
            11 => 0.7,
            12 => 0.9,
            // Swings overlap in heavy runs: kept below full so stacked additive arcs stay blue, not white.
            7 => (item.aux * 1.2).min(0.7),
            // A big-clear flash is a cue, not a wall of light.
            3 => (item.aux * 0.9).min(0.6),
            // A blast's flash is brief by itself; the ring and sparks fade out behind it.
            6 => (0.35 + item.aux * 0.65).min(0.9),
            9 => (item.aux * 1.4).min(1.0),
            // Warnings brighten and throb faster as the hit nears (`aux` is how far along the wind-up is).
            13 | 14 => (0.6 + 0.4 * item.aux) * (0.85 + 0.15 * (now * (8.0 + 16.0 * item.aux)).sin()),
            _ => (item.aux * 1.4).min(1.0),
        } * if own_effect(kind) { own_dim } else { 1.0 };
        touch(&mut mats, &fx.ring[i], lk.color, k, intensity);
        // A strike's lightning: a bolt from the sky onto the footprint.
        if kind == 4 && i < RING_SLOTS {
            let (se, sm) = (fx.bolts[i].0, fx.bolts[i].1.clone());
            if let Ok((mut tf, mut v)) = tfs.get_mut(se) {
                let height = 9.0;
                tf.translation = item.pos + Vec3::Y * height * 0.5;
                tf.rotation = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                tf.scale = Vec3::new((item.scale * 0.55).max(0.3), 1.0, height);
                if *v != Visibility::Inherited {
                    *v = Visibility::Inherited;
                }
            }
            adopt(&mut commands, se, Some(&meshes.ribbon), &sm, &look);
            touch(&mut mats, &sm, [1.0, 0.95, 0.5], k, (item.aux * 1.6).min(1.0));
        } else if i < RING_SLOTS {
            if let Ok((_, mut v)) = tfs.get_mut(strike.0) {
                if *v != Visibility::Hidden {
                    *v = Visibility::Hidden;
                }
            }
        }
    }

    // Kill pops: a foe slot that goes empty near the player. Level-up and chest bursts.
    for (i, item) in bridge.enemies.iter().enumerate() {
        if i >= fx.prev_kind.len() {
            break;
        }
        if fx.prev_kind[i] != 0 && item.kind == 0 && fx.prev_pos[i].distance_squared(me) < 14.0 * 14.0 {
            let p = fx.prev_pos[i];
            fx.spawn_pop(now, p + Vec3::Y * 0.5, 0.55, 0.26, [1.0, 0.95, 0.8]);
        }
        fx.prev_kind[i] = item.kind;
        if item.kind != 0 {
            fx.prev_pos[i] = item.pos;
        }
    }
    let (level, chests) = (bridge.hud.level, bridge.hud.chests);
    if bridge.marker.kind != 0 {
        if level > fx.prev_level && fx.prev_level > 0 {
            fx.spawn_pop(now, me + Vec3::Y * 1.0, 2.4, 0.7, [1.0, 0.9, 0.3]);
            fx.spawn_pop(now, me + Vec3::Y * 1.0, 1.5, 0.5, [0.5, 1.0, 1.0]);
        }
        if chests > fx.prev_chests {
            fx.spawn_pop(now, me + Vec3::Y * 1.0, 2.0, 0.6, [1.0, 0.78, 0.2]);
        }
        fx.prev_level = level;
        fx.prev_chests = chests;
    }
    let (pops, pop_state) = (&fx.pops, &mut fx.pop_state);
    for (i, p) in pop_state.iter_mut().enumerate() {
        let (e, h) = &pops[i];
        let Ok((mut tf, mut v)) = tfs.get_mut(*e) else { continue };
        let k = (now - p.born) / p.life.max(0.01);
        if !p.on || k >= 1.0 {
            p.on = false;
            if *v != Visibility::Hidden {
                *v = Visibility::Hidden;
            }
            continue;
        }
        if *v != Visibility::Inherited {
            *v = Visibility::Inherited;
        }
        tf.translation = p.pos;
        tf.scale = Vec3::splat(p.size);
        adopt(&mut commands, *e, Some(&meshes.quad), h, &look);
        touch(&mut mats, h, p.color, k, 1.0 - k * k);
    }
}

/// `JUMPMAN_FX_GALLERY=1`: every ring and zone kind laid out round the player on a loop, plus a level-up every few
/// seconds, so the rarely seen effects (strike lightning, frost ring, fire zone, black hole, level-up and chest bursts)
/// can be screenshotted without a long run (test hook; runs between the experiment and `sync_render`).
pub fn gallery(mut bridge: ResMut<SwarmBridge>) {
    let t = bridge.time;
    let me = bridge.marker.pos;
    let kinds: [u8; 8] = [1, 2, 4, 5, 6, 7, 8, 9];
    for (i, item) in bridge.rings.iter_mut().enumerate() {
        item.kind = 0;
        let kind = if i < RING_SLOTS { kinds.get(i).copied() } else { [10u8, 11, 12].get(i - RING_SLOTS).copied() };
        let Some(kind) = kind else { continue };
        let n = if i < RING_SLOTS { kinds.len() } else { 3 };
        let j = if i < RING_SLOTS { i } else { i - RING_SLOTS };
        let a = j as f32 / n as f32 * std::f32::consts::TAU + if i < RING_SLOTS { 0.0 } else { 0.5 };
        let r = if i < RING_SLOTS { 5.5 } else { 9.0 };
        let life = if kind >= 10 { 1.0 } else { 0.4 + (t * 0.7 + j as f32 * 0.37) % 0.6 };
        *item = super::swarm_view::RItem { kind, pos: me + Vec3::new(a.cos() * r, 0.1, a.sin() * r), yaw: a, scale: if kind >= 10 { 2.6 } else { 2.0 }, aux: 1.0 - (t * 0.9 + j as f32 * 0.29) % 1.0 * life };
    }
    // The attack warnings: a blast circle and a charge lane, their wind-up looping.
    let w = RING_SLOTS + ZONE_SLOTS;
    let p = (t * 0.6) % 1.0;
    for (j, (dx, dz)) in [(6.0, 0.0), (-6.0, 0.0), (0.0, 6.0), (0.0, -6.0)].into_iter().enumerate() {
        let lane = j % 2 == 1;
        bridge.rings[w + j] = super::swarm_view::RItem { kind: if lane { 14 } else { 13 }, pos: me + Vec3::new(dx, 0.1, dz), yaw: 0.6, scale: if lane { 4.0 } else { 2.2 }, aux: p };
    }
    // A level-up and a chest every 3 s.
    let beat = (t / 3.0) as u32;
    bridge.hud.level += beat;
    bridge.hud.chests += beat / 2;
}

/// Cheap sanity checks of the look tables.
#[cfg(test)]
mod tests {
    use super::*;

    /// The sprite icon's lowest texel (shader `pat_icon`, y up: gem 0.78, heart 0.57, chest 0.62, coin and ball 0.85 of the
    /// half size) stays above the floor: `gem_half` covers it, so a pickup never dips into the ground.
    #[test]
    fn pickup_sprites_stand_on_the_floor() {
        // An XP crystal's mesh spans y -1..1 of its half height, which is `gem_half` itself.
        assert!(n64::crystal().attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).unwrap().iter().all(|p| p[1] >= -1.0));
        for look in 0..=6u8 {
            if is_crystal(look) {
                assert_eq!(super::super::swarm::gem_half(look), super::super::swarm::GEM_CRYSTAL_HALF);
                continue;
            }
            let (variant, _, r) = gem_look(look);
            let low = [0.78f32, 0.57, 0.62, 0.85, 0.85][variant as usize] * r;
            assert!(super::super::swarm::gem_half(look) >= low - 0.5, "look {look}: the icon reaches {low:.1} below its centre");
        }
    }

    #[test]
    fn a_trail_is_longer_than_its_tip() {
        let (half, len) = trail_size(1.0);
        assert!(len > half * 4.0 && half > 0.0);
    }

    #[test]
    fn every_pickup_has_a_sprite() {
        for look in 0..=6u8 {
            let (v, c, r) = gem_look(look);
            assert!(v <= 4 && r > 0.0 && c.iter().all(|x| (0.0..=1.0).contains(x)), "look {look}");
        }
    }

    #[test]
    fn every_ring_kind_has_a_look() {
        for kind in [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12] {
            let l = ring_look(kind);
            assert!(l.pattern >= 0.0 && l.color.iter().all(|c| (0.0..=1.0).contains(c)), "kind {kind}");
        }
    }

    #[test]
    fn a_reused_slot_gets_a_fresh_material_for_its_kind() {
        let fire = ring_material(&ring_look(10), 3);
        let frost = ring_material(&ring_look(8), 3);
        assert_ne!(fire, frost);
        assert!(fire.is_additive());
        assert!(!ring_material(&ring_look(11), 0).is_additive(), "poison blends");
        let _ = n64::quality();
    }
}
