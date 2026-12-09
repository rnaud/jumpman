//! Wing Cap Glide: an endless one-finger flight. The hero wears the wing cap and flies on by himself; holding anywhere
//! climbs, letting go dives (diving gains speed, climbing spends it). The course ([`super::glide_core`], seeded and
//! deterministic) streams past in four zones built from the player's own SM64 import: Battlefield Hills (chain chomps on
//! their posts, bob-ombs under balloons, cannons firing bullet bills, the real Bob-omb Battlefield on the horizon),
//! Fortress Towers (stone towers with blocks hanging over the gates, thwomps that slam down, Whomp's Fortress beside the
//! way), Sky Islands (floating islands over a sea of cloud, Wing Mario over the Rainbow in the distance) and a Deep
//! Cavern whose low roof keeps you down. Coin trails and rings to fly through, red coins and the odd heart; a ring chain
//! raises the multiplier, a bump costs one of three hearts and breaks the chain.
//!
//! The flight is kinematic (the core's [`Flight`]): the player's SM64 simulation is held and the hero is posed each tick
//! in SM64's flying action (Mario's real wing-cap flying animation and wings, the wing cap music; other characters fly in
//! their own airborne pose).
//!
//! Test hooks: `JUMPMAN_GLIDE_AUTO=1` (the core's autopilot flies, for screenshots and soaks), `JUMPMAN_GLIDE_DIE=<secs>`
//! (the autopilot lets go after that long, so the run ends on the results card), `JUMPMAN_GLIDE_SEED=<n>`,
//! `JUMPMAN_GLIDE_AT=<metres>` (start further along), `JUMPMAN_GLIDE_WAIT=1` (stay on the "HOLD TO FLY UP" hint).
use super::arcade_hud::{CardButton, Goal, HelpRow, Icon, Intro, Meter, ResultRow, Results, Stat};
use super::glide_core::*;
use super::glide_core::Event;
use super::glide_view::{pointer_held, GlideHud};
use super::run_world::RunWorld;
use super::textures::{textured, tiled_box, tiled_top};
use super::{records, store, CamPose, Experiment, ExperimentId, Host, StepOverride};
use crate::render::{to_bevy, SCALE};
use crate::shell::theme::{ButtonKind, CREAM, GOLD, GOLD_HI, RED_HI};
use bevy::asset::RenderAssetUsages;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use jumpman_sim::state::*;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};

/// Far from every course object (the loaded course is hidden while the mode runs).
const ORIGIN_X: f64 = 300000.0;
const AHEAD: f64 = 16000.0;
const BEHIND: f64 = 3000.0;
const MISSION_KEY: &str = "jumpman.glide.missions";
const BEST_KEY: &str = "glide.score";
const BEST_M_KEY: &str = "glide.metres";
/// Ticks the results card ignores the button (a hold still down from the crash must not skip it).
const RETRY_LOCK: u32 = 24;

const THWOMP: &str = "actors/thwomp/thwomp_geo.glb";
const BILL: &str = "actors/bullet_bill/bullet_bill_geo.glb";
const CANNON_BASE: &str = "actors/cannon_base/cannon_base_geo.glb";
const CANNON_BARREL: &str = "actors/cannon_barrel/cannon_barrel_geo.glb";
const BOBOMB: &str = "actors/bobomb/black_bobomb_geo.glb";
const CHOMP: &str = "actors/chain_chomp/chain_chomp_geo.glb";
const POST: &str = "actors/poundable_pole/wooden_post_geo.glb";
const TREE: &str = "actors/tree/bubbly_tree_geo.glb";
const SPIKY: &str = "actors/tree/spiky_tree_geo.glb";
const HEART: &str = "actors/heart/heart_geo.glb";
/// The real courses on the horizon of each zone: (model, sideways distance, altitude).
const LANDMARKS: [(&str, f64, f64); 3] = [("levels/bob/bob_geo_000488.glb", 15000.0, -250.0), ("levels/wf/wf_geo_000BF8.glb", 9500.0, -150.0), ("levels/wmotr/wmotr_geo_0001F0.glb", 13000.0, -2600.0)];

/// The world position of course point (s, y) shifted `lat` to the side of the path.
fn world(s: f64, y: f64, lat: f64) -> [f64; 3] {
    [ORIGIN_X + s, y, path_z(s) + lat]
}

/// The rotation that lines a model's +X up with the path at `s`.
fn along(s: f64) -> Quat {
    Quat::from_rotation_y(-(path_slope(s).atan()) as f32)
}

fn hex(c: u32) -> Color {
    Color::srgb(((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0)
}

/// Per zone: skybox (`run_world` theme), clear colour, distance fog (colour, start, end), sky gradient.
fn zone_look(z: Zone) -> (usize, [f32; 3], [f32; 3], f64, f64, (u32, u32, u32)) {
    match z {
        Zone::Battlefield => (0, [0.56, 0.80, 0.96], [0.80, 0.90, 1.0], 9000.0, 32000.0, (0x2f7fd6, 0x8fcdf5, 0xe9f6ff)),
        Zone::Fortress => (0, [0.62, 0.78, 0.92], [0.86, 0.88, 0.92], 8000.0, 30000.0, (0x3a76c4, 0x9cc8ee, 0xf0f4ff)),
        Zone::Skyway => (2, [0.83, 0.88, 1.0], [0.93, 0.95, 1.0], 9000.0, 34000.0, (0x4a6fe0, 0xb8d0ff, 0xffffff)),
        Zone::Cavern => (2, [0.10, 0.08, 0.12], [0.16, 0.12, 0.14], 1200.0, 9000.0, (0x1a1420, 0x3a2a30, 0x5a4a40)),
    }
}

/// The intro card's goal line, about the picked character.
pub fn intro_goal(hero: &str) -> String {
    format!("{hero} has the wing cap. Hold to climb, let go to dive: thread the rings, dodge the hazards, fly as far as you can on three hearts.")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Intro,
    /// Waiting on the "HOLD TO FLY UP" hint.
    Ready,
    Flying,
    Over,
}

/// The entities of one streamed segment.
struct Built {
    entities: Vec<Entity>,
    items: Vec<Option<Entity>>,
    rings: Vec<(Entity, Handle<StandardMaterial>)>,
    /// Hazards drawn by `frame` as they move: (hazard index, entity).
    movers: Vec<(usize, Entity)>,
}

pub struct WingCapGlideExperiment {
    run: GlideRun,
    seed: u64,
    fixed_seed: bool,
    start_at: f64,
    state: State,
    built: HashMap<usize, Built>,
    mats: HashMap<(&'static str, u32), Handle<StandardMaterial>>,
    meshes: HashMap<(u32, u32, u32, u32), Handle<Mesh>>,
    coin: Option<(Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    world: Option<RunWorld>,
    streaks: Vec<(Entity, DVec3)>,
    streak_mat: Option<Handle<StandardMaterial>>,
    rand: u32,
    t: f64,
    cam_eye: DVec3,
    cam_look: DVec3,
    fov: f64,
    roll: f64,
    shake: f64,
    sky: [f32; 3],
    fog: [f32; 3],
    /// Ready / results: ticks in the state, whether the button was let go since it began, the last tick's button.
    state_ticks: u32,
    released: bool,
    was_held: bool,
    banner: (String, f64, Option<Color>),
    book: MissionBook,
    run_done: Vec<usize>,
    best: u32,
    best_m: f64,
    results: Option<Results>,
    runs: u32,
    flutter_cd: u32,
    auto: bool,
    auto_die: Option<f64>,
    wait: bool,
    milestone: u32,
    passed_best: bool,
    trees_ok: bool,
}

impl WingCapGlideExperiment {
    pub fn new() -> Self {
        let env_seed = std::env::var("JUMPMAN_GLIDE_SEED").ok().and_then(|s| s.parse::<u64>().ok());
        let start_at = std::env::var("JUMPMAN_GLIDE_AT").ok().and_then(|s| s.parse::<f64>().ok()).map_or(START_S, |m| START_S + m * 100.0);
        let seed = env_seed.unwrap_or(1);
        Self {
            run: GlideRun::new_at(seed, start_at),
            seed,
            fixed_seed: env_seed.is_some(),
            start_at,
            state: State::Intro,
            built: HashMap::new(),
            mats: HashMap::new(),
            meshes: HashMap::new(),
            coin: None,
            world: None,
            streaks: vec![],
            streak_mat: None,
            rand: 0x2545f491,
            t: 0.0,
            cam_eye: DVec3::ZERO,
            cam_look: DVec3::ZERO,
            fov: 60.0,
            roll: 0.0,
            shake: 0.0,
            sky: [0.56, 0.80, 0.96],
            fog: [0.80, 0.90, 1.0],
            state_ticks: 0,
            released: false,
            was_held: false,
            banner: (String::new(), 0.0, None),
            book: MissionBook::default(),
            run_done: vec![],
            best: 0,
            best_m: 0.0,
            results: None,
            runs: 0,
            flutter_cd: 0,
            auto: std::env::var_os("JUMPMAN_GLIDE_AUTO").is_some(),
            auto_die: std::env::var("JUMPMAN_GLIDE_DIE").ok().and_then(|s| s.parse().ok()),
            wait: std::env::var_os("JUMPMAN_GLIDE_WAIT").is_some(),
            milestone: 0,
            passed_best: false,
            trees_ok: false,
        }
    }

    fn rnd(&mut self) -> f64 {
        self.rand ^= self.rand << 13;
        self.rand ^= self.rand >> 17;
        self.rand ^= self.rand << 5;
        self.rand as f64 / u32::MAX as f64
    }

    fn show_banner(&mut self, text: &str, secs: f64, color: Option<Color>) {
        self.banner = (text.to_string(), self.t + secs, color);
    }

    fn mat(&mut self, host: &mut Host, tex: &'static str, tint: u32) -> Handle<StandardMaterial> {
        if let Some(m) = self.mats.get(&(tex, tint)) {
            return m.clone();
        }
        let m = if tex.is_empty() { host.materials.add(StandardMaterial { base_color: hex(tint), perceptual_roughness: 0.85, ..default() }) } else { textured(host, tex, hex(tint)) };
        self.mats.insert((tex, tint), m.clone());
        m
    }

    fn glow(&mut self, host: &mut Host, tint: u32) -> Handle<StandardMaterial> {
        if let Some(m) = self.mats.get(&("#glow", tint)) {
            return m.clone();
        }
        let c = hex(tint);
        let l = c.to_linear();
        let m = host.materials.add(StandardMaterial { base_color: c, emissive: LinearRgba::rgb(l.red * 0.6, l.green * 0.6, l.blue * 0.6), perceptual_roughness: 0.4, ..default() });
        self.mats.insert(("#glow", tint), m.clone());
        m
    }

    /// A textured box mesh, cached by size (quantised) and tile.
    fn boxm(&mut self, host: &mut Host, size: [f64; 3], tile: f64) -> Handle<Mesh> {
        let key = ((size[0] / 10.0).round() as u32, (size[1] / 10.0).round() as u32, (size[2] / 10.0).round() as u32, tile as u32);
        if let Some(m) = self.meshes.get(&key) {
            return m.clone();
        }
        let m = host.meshes.add(tiled_box([key.0 as f64 * 10.0, key.1 as f64 * 10.0, key.2 as f64 * 10.0], tile));
        self.meshes.insert(key, m.clone());
        m
    }

    fn spawn_box(&mut self, host: &mut Host, out: &mut Vec<Entity>, s: f64, y0: f64, y1: f64, len: f64, width: f64, side: (&'static str, u32), top: Option<(&'static str, u32)>) {
        let h = (y1 - y0).max(1.0);
        let mesh = self.boxm(host, [len, h, width], 240.0);
        let m = self.mat(host, side.0, side.1);
        let rot = along(s);
        out.push(host.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(to_bevy(world(s, (y0 + y1) / 2.0, 0.0))).with_rotation(rot))));
        if let Some(t) = top {
            let tm = self.mat(host, t.0, t.1);
            let quad = host.meshes.add(tiled_top(len, width, 240.0));
            out.push(host.spawn((Mesh3d(quad), MeshMaterial3d(tm), Transform::from_translation(to_bevy(world(s, y1 + 0.8, 0.0))).with_rotation(rot))));
        }
    }

    fn model(&self, host: &mut Host, out: &mut Vec<Entity>, path: &'static str, pos: [f64; 3], rot: Quat, scale: f32) -> Option<Entity> {
        if !host.asset_root.exists(path) {
            return None;
        }
        let k = if path.starts_with("levels/") { crate::zelda::glb::bevy_scale(&host.asset_root.0.join(path)) } else { 1.0 };
        let e = host.spawn((crate::render::scene(host.assets, path), Transform::from_translation(to_bevy(pos)).with_rotation(rot).with_scale(Vec3::splat(scale * k)), Visibility::Inherited));
        out.push(e);
        Some(e)
    }

    fn stream(&mut self, host: &mut Host) {
        let s = self.run.flight.s;
        let wanted: Vec<usize> = self.run.course.around(s - BEHIND, s + AHEAD).map(|g| g.index).collect();
        let gone: Vec<usize> = self.built.keys().copied().filter(|i| !wanted.contains(i)).collect();
        for i in gone {
            if let Some(b) = self.built.remove(&i) {
                for e in b.entities.iter().chain(b.items.iter().flatten()).chain(b.rings.iter().map(|r| &r.0)) {
                    host.commands.entity(*e).try_despawn();
                }
            }
        }
        for i in wanted {
            if !self.built.contains_key(&i) {
                let b = self.build(host, i);
                self.built.insert(i, b);
            }
        }
    }

    fn clear_world(&mut self, host: &mut Host) {
        for (_, b) in self.built.drain() {
            for e in b.entities.iter().chain(b.items.iter().flatten()).chain(b.rings.iter().map(|r| &r.0)) {
                host.commands.entity(*e).try_despawn();
            }
        }
    }

    fn build(&mut self, host: &mut Host, index: usize) -> Built {
        let seg = self.run.course.segs[index].clone();
        let mut out = vec![];
        // The ground, the cave roof.
        let (tex, tint) = match seg.zone {
            Zone::Battlefield => ("grassTop", 0xffffff),
            Zone::Fortress => ("grassTop", 0xe8f0d8),
            Zone::Skyway => ("cloud", 0xffffff),
            Zone::Cavern => ("rock", 0x9a8a80),
        };
        let gm = host.meshes.add(terrain_mesh(&self.run.course, &seg, false));
        let mat = if seg.zone == Zone::Skyway {
            let base = self.mat(host, tex, tint);
            let tex_img = host.materials.get(&base).and_then(|m| m.base_color_texture.clone());
            host.materials.add(StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.92), base_color_texture: tex_img, unlit: true, alpha_mode: AlphaMode::Blend, ..default() })
        } else {
            self.mat(host, tex, tint)
        };
        out.push(host.spawn((Mesh3d(gm), MeshMaterial3d(mat), Transform::default(), bevy::light::NotShadowCaster)));
        if seg.kind == Kind::Cave || self.run.course.segs.get(index + 1).is_some_and(|n| n.cave_from.is_some()) {
            let roof = terrain_mesh(&self.run.course, &seg, true);
            if roof.count_vertices() > 0 {
                let rm = host.meshes.add(roof);
                // Double sided: the mountainside over a cave mouth is seen from outside too.
                let base = self.mat(host, "rock", 0x7a6a64);
                let m = match host.materials.get(&base).cloned() {
                    Some(mut mm) => {
                        mm.cull_mode = None;
                        mm.double_sided = true;
                        host.materials.add(mm)
                    }
                    None => base,
                };
                out.push(host.spawn((Mesh3d(rm), MeshMaterial3d(m), Transform::default(), bevy::light::NotShadowCaster)));
            }
        }
        let mut movers = vec![];
        for (i, h) in seg.hazards.iter().enumerate() {
            match *h {
                Hazard::Tower { s, hw, base, top, cannon } => {
                    let width = hw * 2.0 + 60.0;
                    self.spawn_box(host, &mut out, s, base, top, hw * 2.0, width, ("stoneBrick", 0xffffff), Some(("flagstone", 0xffffff)));
                    if !cannon {
                        // Crenellations.
                        let m = self.mat(host, "stoneBrick", 0xe8e8e8);
                        let mesh = self.boxm(host, [hw * 0.45, 90.0, width * 0.22], 120.0);
                        for (ds, dz) in [(-0.6, -0.38), (0.6, -0.38), (-0.6, 0.38), (0.6, 0.38)] {
                            let p = world(s + ds * hw, top + 45.0, dz * width);
                            out.push(host.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), Transform::from_translation(to_bevy(p)).with_rotation(along(s)))));
                        }
                    } else {
                        self.cannon(host, &mut out, s, top);
                    }
                }
                Hazard::Island { s, hw, bottom, top, tree, cannon, stone } => {
                    let deck = if tree { top - 380.0 } else { top };
                    let width = hw * 2.0 + if stone { 80.0 } else { 300.0 };
                    if stone {
                        self.spawn_box(host, &mut out, s, bottom, deck, hw * 2.0, width, ("brick", 0xf0e8e0), Some(("flagstone", 0xffffff)));
                    } else {
                        self.spawn_box(host, &mut out, s, bottom + 60.0, deck, hw * 2.0, width, ("grassEdge", 0xffffff), Some(("grassTop", 0xffffff)));
                        // A rocky underside tapering away.
                        let under = host.meshes.add(Cone::new((hw.min(width / 2.0) * 0.95) as f32 * SCALE, 700.0 * SCALE).mesh().resolution(7));
                        let rock = self.mat(host, "", 0x6a5038);
                        out.push(host.spawn((Mesh3d(under), MeshMaterial3d(rock), Transform::from_translation(to_bevy(world(s, bottom - 290.0, 0.0))).with_rotation(Quat::from_rotation_x(PI)))));
                    }
                    if tree {
                        self.model(host, &mut out, TREE, world(s, deck, 0.0), Quat::IDENTITY, 0.46);
                    }
                    if cannon {
                        self.cannon(host, &mut out, s, deck);
                    }
                }
                Hazard::Thwomp { s, rest, land, base } => {
                    if land > base + 1.0 {
                        self.spawn_box(host, &mut out, s, base, land, PEDESTAL_HW * 2.0, PEDESTAL_HW * 2.0 + 40.0, ("stoneBrick", 0xd8d8e0), Some(("flagstone", 0xffffff)));
                    }
                    let y = thwomp_bottom(s, rest, land, self.run.flight.s);
                    if let Some(e) = self.model(host, &mut out, THWOMP, world(s, y, 0.0), along(s) * Quat::from_rotation_y(-FRAC_PI_2), 1.0) {
                        movers.push((i, e));
                    } else {
                        let m = self.mat(host, "", 0x8890a8);
                        let mesh = self.boxm(host, [THWOMP_HW * 2.0, THWOMP_H, THWOMP_HW * 2.0], 200.0);
                        let e = host.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(to_bevy(world(s, y + THWOMP_H / 2.0, 0.0)))));
                        out.push(e);
                        movers.push((i, e));
                    }
                }
                Hazard::Bill { cannon_s, y, .. } => {
                    let pos = world(cannon_s - MUZZLE, y, 0.0);
                    let e = self.model(host, &mut out, BILL, pos, along(cannon_s) * Quat::from_rotation_y(-FRAC_PI_2), 0.5).unwrap_or_else(|| {
                        let m = self.glow(host, 0x202020);
                        let mesh = host.meshes.add(Sphere::new(BILL_R as f32 * SCALE).mesh().ico(2).unwrap());
                        let e = host.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(to_bevy(pos))));
                        out.push(e);
                        e
                    });
                    host.commands.entity(e).insert(Visibility::Hidden);
                    movers.push((i, e));
                }
                Hazard::Bobomb { s, y } => {
                    let bob = self.model(host, &mut out, BOBOMB, world(s, y - 40.0, 0.0), along(s) * Quat::from_rotation_y(-FRAC_PI_2), 1.4);
                    if bob.is_none() {
                        let m = self.mat(host, "", 0x202028);
                        let mesh = host.meshes.add(Sphere::new(BOMB_R as f32 * SCALE).mesh().ico(2).unwrap());
                        out.push(host.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(to_bevy(world(s, y, 0.0))))));
                    }
                    let balloon = host.meshes.add(Sphere::new(BALLOON_R as f32 * SCALE).mesh().uv(16, 12));
                    let colors = [0xe83a3a, 0xf0c030, 0x3a8ae8, 0xe868c0];
                    let c = colors[i % colors.len()];
                    let m = self.glow(host, c);
                    out.push(host.spawn((Mesh3d(balloon), MeshMaterial3d(m), Transform::from_translation(to_bevy(world(s, y + BALLOON_UP, 0.0))).with_scale(Vec3::new(1.0, 1.15, 1.0)))));
                    let string = self.boxm(host, [6.0, BALLOON_UP - BALLOON_R - BOMB_R + 30.0, 6.0], 100.0);
                    let sm = self.mat(host, "", 0xf4f0e0);
                    out.push(host.spawn((Mesh3d(string), MeshMaterial3d(sm), Transform::from_translation(to_bevy(world(s, y + (BOMB_R + BALLOON_UP - BALLOON_R) / 2.0, 0.0))))));
                }
                Hazard::Chomp { s, ground, post_top, .. } => {
                    let post_h = post_top - ground + 100.0;
                    if self.model(host, &mut out, POST, world(s, ground - 100.0, 0.0), Quat::IDENTITY, 1.0).is_some() {
                        // The import's post is 410 tall: stretch it to this one.
                        if let Some(e) = out.last().copied() {
                            host.commands.entity(e).insert(Transform::from_translation(to_bevy(world(s, ground - 100.0, 0.0))).with_scale(Vec3::new(0.6, (post_h / 410.0) as f32, 0.6)));
                        }
                    } else {
                        self.spawn_box(host, &mut out, s, ground - 100.0, post_top, POST_HW * 2.0, POST_HW * 2.0, ("planks", 0xffffff), None);
                    }
                    let cy = post_top + CHOMP_R + 20.0;
                    let e = self.model(host, &mut out, CHOMP, world(s, cy, 0.0), along(s) * Quat::from_rotation_y(-FRAC_PI_2), 1.0).unwrap_or_else(|| {
                        let m = self.mat(host, "", 0x18181c);
                        let mesh = host.meshes.add(Sphere::new(CHOMP_R as f32 * SCALE).mesh().ico(2).unwrap());
                        let e = host.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(to_bevy(world(s, cy, 0.0)))));
                        out.push(e);
                        e
                    });
                    movers.push((i, e));
                    // The chain: dark links from the post top to the chomp.
                    let link = host.meshes.add(Sphere::new(26.0 * SCALE).mesh().ico(1).unwrap());
                    let lm = self.mat(host, "", 0x303038);
                    for k in 0..4 {
                        let e = host.spawn((Mesh3d(link.clone()), MeshMaterial3d(lm.clone()), Transform::from_translation(to_bevy(world(s, post_top + 20.0, 0.0)))));
                        out.push(e);
                        movers.push((usize::MAX - k, e));
                    }
                    // Remember which chomp the links belong to.
                    movers.push((usize::MAX - 100 - i, Entity::PLACEHOLDER));
                }
            }
        }
        // Pickups.
        let (cm, gold, red) = self.coin_assets(host);
        let mut items = vec![];
        for (i, it) in seg.items.iter().enumerate() {
            if self.run.taken.contains(&(index, i)) {
                items.push(None);
                continue;
            }
            let pos = world(it.s, it.y, 0.0);
            let e = match it.kind {
                ItemKind::Coin => host.spawn((Mesh3d(cm.clone()), MeshMaterial3d(gold.clone()), Transform::from_translation(to_bevy(pos)))),
                ItemKind::Red => host.spawn((Mesh3d(cm.clone()), MeshMaterial3d(red.clone()), Transform::from_translation(to_bevy(pos)).with_scale(Vec3::splat(1.25)))),
                ItemKind::Heart => {
                    let mut tmp = vec![];
                    match self.model(host, &mut tmp, HEART, pos, along(it.s) * Quat::from_rotation_y(-FRAC_PI_2), 2.2) {
                        Some(e) => e,
                        None => {
                            let m = self.glow(host, 0xff3050);
                            let mesh = host.meshes.add(Sphere::new(70.0 * SCALE).mesh().ico(2).unwrap());
                            host.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(to_bevy(pos))))
                        }
                    }
                }
            };
            items.push(Some(e));
        }
        let mut rings = vec![];
        for ring in &seg.rings {
            let torus = host.meshes.add(Torus::new((ring.r - 16.0) as f32 * SCALE, (ring.r + 16.0) as f32 * SCALE).mesh().minor_resolution(10).major_resolution(36));
            let m = host.materials.add(StandardMaterial { base_color: hex(0xffd040), emissive: LinearRgba::rgb(0.9, 0.6, 0.05), perceptual_roughness: 0.3, metallic: 0.2, ..default() });
            let rot = along(ring.s) * Quat::from_rotation_z(FRAC_PI_2);
            let e = host.spawn((Mesh3d(torus), MeshMaterial3d(m.clone()), Transform::from_translation(to_bevy(world(ring.s, ring.y, 0.0))).with_rotation(rot), bevy::light::NotShadowCaster));
            rings.push((e, m));
        }
        self.decorate(host, &seg, &mut out);
        Built { entities: out, items, rings, movers }
    }

    fn cannon(&mut self, host: &mut Host, out: &mut Vec<Entity>, s: f64, deck: f64) {
        let rot = along(s);
        if self.model(host, out, CANNON_BASE, world(s, deck + 60.0, 0.0), rot, 1.3).is_none() {
            let m = self.mat(host, "", 0x404048);
            let mesh = self.boxm(host, [200.0, 120.0, 200.0], 100.0);
            out.push(host.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(to_bevy(world(s, deck + 60.0, 0.0))))));
        }
        // The barrel lies down pointing back along the course, at the player.
        if self.model(host, out, CANNON_BARREL, world(s - 20.0, deck + 110.0, 0.0), rot * Quat::from_rotation_z(FRAC_PI_2), 1.3).is_none() {
            let m = self.mat(host, "", 0x202028);
            let mesh = host.meshes.add(Cylinder::new(70.0 * SCALE, 260.0 * SCALE));
            out.push(host.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(to_bevy(world(s - 40.0, deck + 110.0, 0.0))).with_rotation(rot * Quat::from_rotation_z(FRAC_PI_2)))));
        }
    }

    fn coin_assets(&mut self, host: &mut Host) -> (Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>) {
        if let Some(c) = &self.coin {
            return c.clone();
        }
        let mesh = host.meshes.add(Cylinder::new(48.0 * SCALE, 12.0 * SCALE));
        let gold = host.materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.8, 0.12), emissive: LinearRgba::rgb(0.55, 0.36, 0.02), metallic: 0.25, perceptual_roughness: 0.35, ..default() });
        let red = host.materials.add(StandardMaterial { base_color: Color::srgb(0.95, 0.12, 0.1), emissive: LinearRgba::rgb(0.6, 0.04, 0.03), metallic: 0.25, perceptual_roughness: 0.35, ..default() });
        self.coin = Some((mesh, gold, red));
        self.coin.clone().unwrap()
    }

    /// Set dressing: trees on the hills, clouds in the sky, the real course of each zone on the horizon.
    fn decorate(&mut self, host: &mut Host, seg: &Segment, out: &mut Vec<Entity>) {
        let mut r = Rng::new(self.seed ^ 0x51ed, seg.index as u64 * 7 + 3);
        match seg.zone {
            Zone::Battlefield | Zone::Fortress => {
                let n = if seg.zone == Zone::Battlefield { 10 } else { 5 };
                for _ in 0..n {
                    let s = r.range(seg.start, seg.end);
                    let side = if r.chance(0.5) { 1.0 } else { -1.0 };
                    let lat = side * r.range(1300.0, 5200.0);
                    let y = terrain_height(seg, s, lat);
                    let path = if seg.zone == Zone::Fortress || r.chance(0.25) { SPIKY } else { TREE };
                    let k = r.range(0.9, 1.5) as f32;
                    if self.model(host, out, path, world(s, y - 10.0, lat), Quat::from_rotation_y(r.range(0.0, 6.0) as f32), k).is_some() {
                        self.trees_ok = true;
                    }
                }
            }
            Zone::Skyway => {
                let cloud = match self.mats.get(&("#cloud", 0)) {
                    Some(m) => m.clone(),
                    None => {
                        let m = host.materials.add(StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.9), unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
                        self.mats.insert(("#cloud", 0), m.clone());
                        m
                    }
                };
                let puff = host.meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap());
                for _ in 0..7 {
                    let s = r.range(seg.start, seg.end);
                    let side = if r.chance(0.5) { 1.0 } else { -1.0 };
                    let lat = side * r.range(1800.0, 7000.0);
                    let y = r.range(-500.0, 2600.0);
                    for _ in 0..4 {
                        let k = r.range(250.0, 520.0) as f32;
                        let p = world(s + r.range(-500.0, 500.0), y + r.range(-120.0, 120.0), lat + r.range(-400.0, 400.0));
                        out.push(host.spawn((Mesh3d(puff.clone()), MeshMaterial3d(cloud.clone()), Transform::from_translation(to_bevy(p)).with_scale(Vec3::new(1.5, 0.75, 1.0) * k * SCALE), bevy::light::NotShadowCaster)));
                    }
                }
            }
            Zone::Cavern => {}
        }
        // A real course on the horizon, every other segment, alternating sides.
        if seg.index % 2 == 0 && seg.zone != Zone::Cavern {
            let (path, lat, y) = LANDMARKS[match seg.zone {
                Zone::Battlefield => 0,
                Zone::Fortress => 1,
                _ => 2,
            }];
            let side = if (seg.index / 2) % 2 == 0 { 1.0 } else { -1.0 };
            let s = (seg.start + seg.end) / 2.0;
            self.model(host, out, path, world(s, y, side * lat), Quat::from_rotation_y(r.range(0.0, 6.28) as f32), 1.0);
        }
    }

    fn start_run(&mut self, host: &mut Host, first: bool) {
        self.clear_world(host);
        if !first && !self.fixed_seed {
            self.seed = 1 + (jumpman_sim::math::random() * 999_999.0) as u64;
        }
        self.run = GlideRun::new_at(self.seed, self.start_at);
        self.state = if first { State::Intro } else { State::Ready };
        self.state_ticks = 0;
        self.released = false;
        self.results = None;
        self.run_done.clear();
        self.milestone = 0;
        self.passed_best = false;
        self.book = MissionBook::from_json(store::get(MISSION_KEY).as_ref());
        self.best = records::best(BEST_KEY).unwrap_or(0.0) as u32;
        self.best_m = records::best(BEST_M_KEY).unwrap_or(0.0);
        self.runs += 1;
        self.cam_eye = DVec3::ZERO;
        self.stream(host);
        self.pose_hero(host, true);
    }

    /// Pose the player's hero in SM64's flying action at the glider's place.
    fn pose_hero(&mut self, host: &mut Host, snap: bool) {
        let f = self.run.flight;
        let bob = if self.state == State::Ready || self.state == State::Intro { (self.t * 2.2).sin() * 25.0 } else { 0.0 };
        let pos = world(f.s, f.y + bob, 0.0);
        let slope = path_slope(f.s);
        let to_s16 = |r: f64| (r * 32768.0 / std::f64::consts::PI).round();
        let yaw = to_s16(1.0f64.atan2(slope));
        // Bank into the path's turns, and a little with the dive.
        let curve = (path_slope(f.s + 400.0) - path_slope(f.s - 400.0)) / 800.0;
        let roll = (curve * 6000.0).clamp(-0.35, 0.35);
        let pitch = if self.state == State::Over { f.pitch.min(-0.2) } else { f.pitch };
        let m = &mut host.sim.mario;
        m.pos = pos;
        m.face_angle = [to_s16(pitch), yaw, to_s16(roll)];
        m.action = ACT_FLYING;
        m.action_state = 1.0;
        m.action_arg = 0.0;
        m.action_timer = 0.0;
        m.forward_vel = f.speed;
        m.vel = [f.speed * f.pitch.cos(), f.vy(), f.speed * f.pitch.cos() * slope];
        m.flags |= MARIO_WING_CAP | MARIO_CAP_ON_HEAD;
        m.wing_cap_timer = 1e6;
        m.invinc_timer = self.run.invuln as f64;
        m.peak_height = pos[1];
        let sim = &mut *host.sim;
        sim.ticks += 1;
        sim.prev_visual = sim.visual;
        sim.visual = crate::game::sm64_animation::visual_rotation(&crate::game::sm64_animation::AnimInput::from_mario(&sim.mario));
        sim.visual_continuous = !snap;
        sim.refresh_view();
        if snap {
            sim.prev = sim.curr.clone();
            sim.prev_pose = sim.pose;
        }
    }

    fn handle_events(&mut self, host: &mut Host) {
        let events: Vec<Event> = self.run.events.drain(..).collect();
        let me = host.sim.mario.pos;
        for e in events {
            match e {
                Event::Pickup { seg, item, kind } => {
                    let Some(b) = self.built.get_mut(&seg) else { continue };
                    if let Some(Some(ent)) = b.items.get_mut(item).map(|x| x.take()) {
                        host.commands.entity(ent).try_despawn();
                    }
                    let it = self.run.course.segs[seg].items[item];
                    let p = world(it.s, it.y, 0.0);
                    match kind {
                        ItemKind::Coin => {
                            host.fx("coin", p);
                            host.add_coins(1);
                        }
                        ItemKind::Red => {
                            host.fx("sparks", p);
                            host.shell.cues.push(crate::audio::SfxCue::RedCoin(self.run.score.reds.saturating_sub(1).min(7)));
                            self.show_banner(&format!("RED COIN  +{}", RED_POINTS * self.run.score.mult()), 1.2, Some(RED_HI));
                        }
                        ItemKind::Heart => {
                            host.fx("one_up", p);
                            self.show_banner("HEART!", 1.0, Some(RED_HI));
                        }
                    }
                }
                Event::Ring { seg, ring, mult_up } => {
                    if let Some((_, m)) = self.built.get(&seg).and_then(|b| b.rings.get(ring)) {
                        if let Some(mut mm) = host.materials.get_mut(m) {
                            mm.base_color = hex(0x60ff90);
                            mm.emissive = LinearRgba::rgb(0.2, 1.4, 0.4);
                        }
                    }
                    let chain = self.run.score.chain;
                    host.shell.cues.push(crate::audio::SfxCue::RedCoin((chain.saturating_sub(1) % 8).min(7)));
                    let r = self.run.course.segs[seg].rings[ring];
                    host.particles.sparks(world(r.s, r.y, 0.0), 10);
                    if mult_up {
                        let m = self.run.score.mult();
                        self.show_banner(&format!("RING CHAIN  x{m}!"), 1.1, Some(GOLD_HI));
                        host.fx("star_sound", me);
                    }
                }
                Event::RingMissed { seg, ring, lost } => {
                    if let Some((e, _)) = self.built.get(&seg).and_then(|b| b.rings.get(ring)) {
                        host.commands.entity(*e).insert(Visibility::Hidden);
                    }
                    if lost {
                        self.show_banner("CHAIN BROKEN", 1.0, Some(CREAM));
                    }
                }
                Event::Hit { kind, .. } => {
                    self.shake = 1.0;
                    host.fx(if kind == HitKind::Bobomb || kind == HitKind::Bill { "explosion" } else { "bonk" }, me);
                    host.fx("hurt", me);
                    host.particles.sparks(me, 14);
                    let text = match kind {
                        HitKind::Ground => "TOO LOW!",
                        HitKind::Ceiling => "MIND THE ROOF!",
                        HitKind::Thwomp => "THWOMPED!",
                        HitKind::Bill => "BULLET BILL!",
                        HitKind::Bobomb => "KABOOM!",
                        HitKind::Chomp => "CHOMPED!",
                        HitKind::Wall => "OUCH!",
                    };
                    if self.run.hearts > 0 {
                        self.show_banner(text, 1.0, Some(RED_HI));
                    }
                }
                Event::ThwompLanded { seg, hazard } => {
                    if let Hazard::Thwomp { s, land, .. } = self.run.course.segs[seg].hazards[hazard] {
                        let p = world(s, land, 0.0);
                        host.particles.dust(p, 14);
                        host.fx("break_box", p);
                        self.shake = self.shake.max(0.45);
                    }
                }
                Event::BillFired { seg, hazard } => {
                    if let Hazard::Bill { cannon_s, y, .. } = self.run.course.segs[seg].hazards[hazard] {
                        let p = world(cannon_s - MUZZLE, y, 0.0);
                        host.fx("cannon_fire", p);
                        host.particles.burst(p, crate::fx::particles::BurstOptions { count: 10, color: 0xd0d0d0, speed: 140.0, ..Default::default() });
                    }
                }
                Event::Zone(z) => {
                    self.show_banner(&z.name().to_uppercase(), 2.0, Some(Color::WHITE));
                }
                Event::Over => self.game_over(host),
            }
        }
    }

    fn progress_check(&mut self, host: &mut Host) {
        let p = self.run.progress();
        let set = self.book.missions();
        for i in self.book.check(&p) {
            self.run_done.push(i);
            if !self.auto {
                store::set(MISSION_KEY, self.book.to_json());
            }
            host.toast(&format!("MISSION COMPLETE: {}", set[i].text().to_uppercase()), 2.2);
            host.fx("star_sound", host.sim.mario.pos);
        }
        let hundreds = (p.metres / 100.0).floor() as u32;
        if hundreds > self.milestone {
            self.milestone = hundreds;
            if hundreds % 5 == 0 {
                self.show_banner(&format!("{} M!", hundreds * 100), 1.2, None);
            }
        }
        if self.best > 0 && !self.passed_best && self.run.total() > self.best {
            self.passed_best = true;
            self.show_banner("NEW BEST!", 1.8, Some(GOLD));
            host.fx("star_sound", host.sim.mario.pos);
        }
    }

    fn game_over(&mut self, host: &mut Host) {
        self.state = State::Over;
        self.state_ticks = 0;
        let p = self.run.progress();
        let score = self.run.total();
        let metres = p.metres.floor();
        let (prev, record) = if self.auto { (Some(self.best as f64), score > self.best) } else { records::submit(BEST_KEY, score as f64, false) };
        if !self.auto {
            records::submit(BEST_M_KEY, metres, false);
        }
        let prev = prev.unwrap_or(0.0) as u32;
        if record {
            self.best = score;
        }
        self.best_m = self.best_m.max(metres);
        let goals = self.mission_goals();
        let mut unlocks = vec![];
        if self.book.advance() {
            if !self.auto {
                store::set(MISSION_KEY, self.book.to_json());
            }
            unlocks.push(format!("MISSION SET {} - NEW GOALS NEXT FLIGHT", self.book.level + 1));
        }
        let medal = MEDALS.iter().zip([("GOLD", GOLD), ("SILVER", Color::srgb(0.82, 0.85, 0.92)), ("BRONZE", Color::srgb(0.85, 0.55, 0.3))]).find(|(t, _)| score >= **t).map(|(_, (n, c))| (n.to_string(), c));
        self.results = Some(Results {
            kicker: "WING CAP GLIDE".into(),
            title: if record { "WHAT A FLIGHT!".into() } else { "GROUNDED!".into() },
            title_color: Some(if record { GOLD } else { RED_HI }),
            big: score.to_string(),
            big_label: format!("POINTS  -  {} M INTO {}", metres, self.run.zone.name().to_uppercase()),
            record,
            medal,
            rows: vec![
                ResultRow::new("Distance", format!("{metres} m"), Color::WHITE),
                ResultRow::new("Coins", format!("{}  (+{} red)", self.run.score.coins, self.run.score.reds), GOLD_HI),
                ResultRow::new("Rings", format!("{}  (best chain {}, x{})", self.run.score.rings, self.run.score.best_chain, (1 + self.run.score.best_chain / CHAIN_STEP).min(MAX_MULT)), Color::WHITE),
                ResultRow::new(if record { "Best score (new!)" } else { "Best score" }, if record && prev > 0 { format!("{}  (was {prev})", self.best) } else { self.best.to_string() }, if record { GOLD } else { GOLD_HI }),
            ],
            goals_head: "MISSIONS".into(),
            goals,
            unlocks,
            buttons: vec![CardButton::new("FLY AGAIN", KeyCode::Enter, ButtonKind::Gold)],
        });
        host.fx(if record { "star_sound" } else { "bonk" }, host.sim.mario.pos);
    }

    fn mission_goals(&self) -> Vec<Goal> {
        self.book.missions().iter().zip(self.book.done).map(|(m, d)| Goal { text: m.text(), done: d }).collect()
    }

    fn intro_card(&self, host: &Host) -> Intro {
        let k = |keys: &'static str, touch: &'static str, pad: &'static str| host.prompt(keys, touch, pad).to_string();
        Intro {
            kicker: "ONE FINGER FLIGHT".into(),
            title: "WING CAP GLIDE".into(),
            goal: intro_goal(host.character.hero_name()),
            rows: vec![
                HelpRow::new(&k("HOLD SPACE", "HOLD", "HOLD A"), 0x2f8a4a, "HOLD TO FLY UP", "Hold anywhere on the screen to climb. Climbing slows you down."),
                HelpRow::new(&k("LET GO", "LET GO", "LET GO"), 0xd23a2a, "LET GO TO DIVE", "Dive to pick up speed, then pull up to zoom over the next hazard."),
                HelpRow::new("RINGS", 0xb8860b, "CHAIN RINGS", "Every 3 rings in a row raise the multiplier, up to x5. A bump breaks it."),
                HelpRow::new("3 HEARTS", 0x8a2a5a, "AVOID HAZARDS", "The ground, towers, thwomps, bullet bills, bob-ombs, chomps and cave roofs."),
            ],
            goals_head: format!("MISSIONS  (set {})", self.book.level + 1),
            goals: self.mission_goals(),
            note: if self.best > 0 { format!("BEST {} POINTS  -  {} M", self.best, self.best_m) } else { "HOLD TO FLY UP".into() },
            buttons: vec![CardButton::new("FLY!", KeyCode::Enter, ButtonKind::Gold)],
        }
    }

    fn publish(&mut self, host: &mut Host) {
        let intro = (self.state == State::Intro).then(|| self.intro_card(host));
        let touch = host.touch;
        let hud = &mut *host.hud;
        hud.active = true;
        let sc = self.run.score;
        let mult = sc.mult();
        let mult_color = [CREAM, GOLD_HI, GOLD, hex(0xff9a3c), RED_HI][(mult as usize).clamp(1, 5) - 1];
        let total = self.run.total();
        hud.corner = Some(Stat::new("SCORE", total.to_string(), Color::WHITE));
        hud.meter = Some(Meter { label: format!("x{mult} RINGS"), frac: sc.frac(), color: mult_color });
        hud.left = vec![Stat::new("M", format!("{}", self.run.metres().floor()), Color::WHITE)];
        hud.center = None;
        let ratio = self.run.flight.speed / self.run.cruise();
        hud.right = vec![Stat::new("COINS", sc.coins.to_string(), GOLD_HI).icon(Icon::Coin), Stat::new("SPEED", format!("{:.0}", self.run.flight.speed * 30.0 / 100.0 * 3.6), if ratio > 1.3 { GOLD_HI } else { Color::WHITE })];
        // No progress track: on a phone in landscape it would sit over the hero.
        hud.track = None;
        let (banner, color, sub) = match self.state {
            State::Ready => {
                let pulse = 0.75 + 0.25 * (self.t * 5.0).sin().abs() as f32;
                ("HOLD TO FLY UP".to_string(), Some(GOLD_HI.with_alpha(pulse)), if touch { "hold anywhere on the screen - let go to dive" } else { "hold space, the mouse button or A - let go to dive" }.to_string())
            }
            State::Flying if self.run.ticks < 25 && self.runs <= 1 && self.t > self.banner.1 => ("GO!".to_string(), Some(GOLD), String::new()),
            _ if self.t < self.banner.1 => (self.banner.0.clone(), self.banner.2, String::new()),
            _ => (String::new(), None, String::new()),
        };
        hud.banner = banner;
        hud.banner_color = color;
        hud.sub = sub;
        hud.intro = intro;
        hud.results = if self.state == State::Over && self.state_ticks > 12 { self.results.clone() } else { None };
        let gh = GlideHud { active: matches!(self.state, State::Ready | State::Flying), hearts: self.run.hearts, max: HEARTS };
        host.commands.queue(move |w: &mut World| {
            if let Some(mut r) = w.get_resource_mut::<GlideHud>() {
                if *r != gh {
                    *r = gh;
                }
            }
        });
    }

    /// Wind streaks rushing past the camera, stronger with speed.
    fn streaks(&mut self, host: &mut Host, eye: DVec3, speed_k: f64, dt: f64) {
        if self.streaks.is_empty() {
            let m = host.materials.add(StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.0), unlit: true, alpha_mode: AlphaMode::Blend, fog_enabled: false, ..default() });
            let cube = host.meshes.add(Cuboid::new(1.0, 1.0, 1.0));
            for _ in 0..30 {
                let e = host.spawn((Mesh3d(cube.clone()), MeshMaterial3d(m.clone()), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
                let p = DVec3::new(self.rnd() * 3600.0, -400.0 + self.rnd() * 900.0, (self.rnd() - 0.5) * 2400.0);
                self.streaks.push((e, p));
            }
            self.streak_mat = Some(m);
        }
        let strength = (((speed_k - 0.95) / 0.5).clamp(0.0, 1.0) * if self.state == State::Flying { 1.0 } else { 0.25 }) as f32;
        if let Some(mut m) = self.streak_mat.as_ref().and_then(|h| host.materials.get_mut(h)) {
            m.base_color = Color::srgba(1.0, 1.0, 1.0, 0.1 + 0.3 * strength);
        }
        let rush = (2400.0 + 3200.0 * strength as f64) * dt;
        let len = 200.0 + 520.0 * strength as f64;
        for i in 0..self.streaks.len() {
            let mut p = self.streaks[i].1;
            p.x -= rush;
            if p.x < -200.0 {
                let side = if self.rnd() < 0.5 { -1.0 } else { 1.0 };
                p = DVec3::new(2800.0 + self.rnd() * 1200.0, -420.0 + self.rnd() * 950.0, side * (180.0 + self.rnd() * 1100.0));
            }
            self.streaks[i].1 = p;
            let t = Transform::from_translation(to_bevy([eye.x + p.x, eye.y + p.y, eye.z + p.z])).with_scale(Vec3::new(len as f32, 3.0, 3.0) * SCALE);
            host.commands.entity(self.streaks[i].0).insert((t, Visibility::Inherited));
        }
    }

    fn autopilot_hold(&self) -> bool {
        if self.auto_die.is_some_and(|d| self.run.ticks as f64 / 30.0 > d) {
            return false;
        }
        bot_hold(&self.run)
    }
}

impl Experiment for WingCapGlideExperiment {
    fn id(&self) -> ExperimentId {
        ExperimentId::Glide
    }
    fn replaces_course(&self) -> bool {
        true
    }
    fn freezes_player(&self) -> bool {
        true
    }

    fn enter(&mut self, host: &mut Host) {
        host.hud.clear();
        host.set_clear(Color::srgb(self.sky[0], self.sky[1], self.sky[2]));
        host.cam.fog = Some((Color::srgb(self.fog[0], self.fog[1], self.fog[2]), 9000.0, 32000.0));
        host.shell.plain_camera = true;
        self.world = Some(RunWorld::spawn(host));
        let world = jumpman_sim::collision::CollisionWorld::new(1024.0, 1e9);
        host.set_mario_world(std::sync::Arc::new(world), jumpman_sim::mario_runtime::SpawnPoint { action: None, pos: world_pos(START_S, START_Y), face_yaw: 0x4000 as f64 }, -1e9);
        host.place_mario(world_pos(START_S, START_Y), Some(0x4000 as f64));
        self.start_run(host, true);
        if host.shell.direct {
            self.state = State::Ready;
        }
    }

    fn exit(&mut self, host: &mut Host) {
        self.clear_world(host);
        let m = &mut host.sim.mario;
        m.flags &= !MARIO_WING_CAP;
        m.wing_cap_timer = 0.0;
        m.invinc_timer = 0.0;
        host.restore_mario_world();
        host.sim.mario.reset_to_spawn();
        host.cam.pose = None;
        host.cam.fog = None;
        self.world = None;
        host.hud.clear();
        host.commands.queue(|w: &mut World| {
            if let Some(mut r) = w.get_resource_mut::<GlideHud>() {
                *r = GlideHud::default();
            }
        });
    }

    fn keydown(&mut self, host: &mut Host, key: KeyCode) -> bool {
        match (self.state, key) {
            (State::Intro, KeyCode::Space | KeyCode::Enter) => {
                self.state = State::Ready;
                self.state_ticks = 0;
                self.released = false;
                true
            }
            (State::Over, KeyCode::Space | KeyCode::Enter | KeyCode::KeyR) if self.state_ticks > RETRY_LOCK => {
                self.start_run(host, false);
                true
            }
            _ => false,
        }
    }

    fn before_step(&mut self, host: &mut Host, controller: &ControllerSnapshot) -> StepOverride {
        let held = controller.button_down & A_BUTTON != 0 || pointer_held();
        let pressed = held && !self.was_held;
        self.was_held = held;
        self.state_ticks += 1;
        if !held {
            self.released = true;
        }
        match self.state {
            State::Intro => {
                if pressed || (self.auto && self.state_ticks > 45) {
                    self.state = State::Ready;
                    self.state_ticks = 0;
                    self.released = !held;
                }
            }
            State::Ready => {
                let go = if self.auto { self.state_ticks > 30 && !self.wait } else { held && (self.released || self.state_ticks > 20) && self.state_ticks > 6 };
                if go {
                    self.state = State::Flying;
                    self.state_ticks = 0;
                    host.fx("flutter", host.sim.mario.pos);
                }
            }
            State::Flying => {
                let hold = if self.auto { self.autopilot_hold() } else { held };
                if hold && self.flutter_cd == 0 && self.run.flight.pitch < 0.0 {
                    host.fx("flutter", host.sim.mario.pos);
                    self.flutter_cd = 36;
                }
                self.flutter_cd = self.flutter_cd.saturating_sub(1);
                self.run.step(hold);
            }
            State::Over => {
                if self.state_ticks > RETRY_LOCK && (pressed || (self.auto && self.state_ticks > 150)) {
                    self.start_run(host, false);
                }
            }
        }
        StepOverride { controller: Some(ControllerSnapshot::default()), camera_yaw: Some(0xc000) }
    }

    fn after_step(&mut self, host: &mut Host) {
        if self.state == State::Over {
            // A slow, nose-down drop after the last bump, kept off the ground.
            let f = &mut self.run.flight;
            let g = self.run.course.ground(f.s) + R + 20.0;
            f.y = (f.y - 14.0).max(g);
            f.pitch = -0.5;
        }
        self.handle_events(host);
        if self.state == State::Flying {
            self.progress_check(host);
        }
        self.stream(host);
        self.pose_hero(host, false);
        // Sparkles off the wing tips when the dive is fast.
        let f = self.run.flight;
        if self.state == State::Flying && f.speed > self.run.cruise() * 1.12 {
            let p = host.sim.mario.pos;
            for side in [-1.0, 1.0] {
                let q = [p[0] - 40.0, p[1] + 60.0, p[2] + side * 70.0];
                host.particles.puff(q, [-120.0, 10.0, side as f32 * 20.0], 0xffffff, 9.0, 0.45);
            }
        }
    }

    fn frame(&mut self, host: &mut Host, dt: f64) {
        self.t += dt;
        let render = DVec3::from(host.render_pos());
        let f = self.run.flight;
        let slope = path_slope(f.s);
        let fwd = DVec3::new(1.0, 0.0, slope).normalize();
        // The chase camera: behind and a little above, easing on height, leaning into the dive and the climb.
        let speed_k = f.speed / self.run.cruise();
        let back = 720.0 + 160.0 * (speed_k - 1.0).clamp(-0.4, 0.75);
        let lift = 300.0 - f.pitch * 200.0;
        let mut desired = render - fwd * back + DVec3::new(0.0, lift, 0.0);
        let s_eye = desired.x - ORIGIN_X;
        // Inside a cave the camera stays under the roof and over the floor.
        let floor = self.run.course.ground(s_eye) + 70.0;
        if let Some(c) = self.run.course.ceil(s_eye) {
            desired.y = desired.y.min(c - 80.0).max(floor);
        } else {
            desired.y = desired.y.max(floor);
        }
        let look = render + fwd * 1500.0 + DVec3::new(0.0, f.vy() * 10.0 + 120.0, 0.0);
        if self.cam_eye == DVec3::ZERO || self.cam_eye.distance(desired) > 4000.0 {
            self.cam_eye = desired;
            self.cam_look = look;
        }
        let k = 1.0 - (-dt * 6.0).exp();
        self.cam_eye.x = desired.x;
        self.cam_eye.y += (desired.y - self.cam_eye.y) * (1.0 - (-dt * 4.0).exp());
        self.cam_eye.z += (desired.z - self.cam_eye.z) * k;
        self.cam_look = self.cam_look.lerp(look, k);
        let fov_target = if self.state == State::Flying { 60.0 + 20.0 * (speed_k - 1.0).clamp(-0.3, 0.75) } else { 58.0 };
        self.fov += (fov_target - self.fov) * (1.0 - (-dt * 2.5).exp());
        let curve = (path_slope(f.s + 600.0) - path_slope(f.s - 600.0)) / 1200.0;
        let bank = (curve * 2600.0).clamp(-0.12, 0.12);
        self.roll += (bank - self.roll) * (1.0 - (-dt * 2.0).exp());
        self.shake = (self.shake - dt * 2.5).max(0.0);
        let jolt = if self.shake > 0.0 { DVec3::new(0.0, (self.t * 47.0).sin() * 22.0 * self.shake, (self.t * 39.0).cos() * 22.0 * self.shake) } else { DVec3::ZERO };
        let up = DVec3::new(0.0, 1.0, self.roll).normalize();
        host.cam.pose = Some(CamPose { eye: self.cam_eye + jolt, look: self.cam_look + jolt * 0.5, up, fov: self.fov, near: 8.0, far: 90000.0 });
        // The zone's sky, fog and clear colour (the cave darkens once its roof is overhead).
        let zone = self.run.course.at(f.s).zone;
        let inside = self.run.course.ceil(f.s).is_some() && self.run.course.at(f.s).kind == Kind::Cave;
        let look_zone = if zone == Zone::Cavern && !inside { Zone::Skyway } else { zone };
        let (theme, clear, fog, fs, fe, (a, b, c)) = zone_look(look_zone);
        let blend = (dt * 1.2).min(1.0) as f32;
        for i in 0..3 {
            self.sky[i] += (clear[i] - self.sky[i]) * blend;
            self.fog[i] += (fog[i] - self.fog[i]) * blend;
        }
        host.set_clear(Color::srgb(self.sky[0], self.sky[1], self.sky[2]));
        let mut palette = *host.palette;
        palette.lerp_to(&crate::fx::sky::SkyPalette::from_hex(a, b, c).with_clouds(0.5), blend);
        host.set_sky(palette);
        let (old_s, old_e) = host.cam.fog.map_or((fs, fe), |(_, s, e)| (s, e));
        host.cam.fog = Some((Color::srgb(self.fog[0], self.fog[1], self.fog[2]), old_s + (fs - old_s) * blend as f64, old_e + (fe - old_e) * blend as f64));
        let eye = self.cam_eye;
        if let Some(w) = self.world.as_mut() {
            w.update(host, eye, theme, dt);
        }
        self.streaks(host, eye, speed_k, dt);
        // Moving hazards follow the player's distance; coins spin; passed coins and rings get out of the camera's way.
        let sp = f.s;
        let spin = Quat::from_rotation_y(self.t as f32 * 4.0) * Quat::from_rotation_x(FRAC_PI_2);
        let mut chomp_at: Option<(f64, f64, f64)> = None;
        for (&index, b) in self.built.iter() {
            let seg = &self.run.course.segs[index];
            for &(i, e) in &b.movers {
                if i >= usize::MAX - 200 {
                    if i > usize::MAX - 100 {
                        // A chain link: placed after its chomp (below).
                        if let Some((s, from, to)) = chomp_at {
                            let k = (usize::MAX - i) as f64 + 1.0;
                            let y = from + (to - from) * k / 5.0;
                            host.commands.entity(e).insert(Transform::from_translation(to_bevy(world(s, y, 0.0))));
                        }
                    }
                    continue;
                }
                match seg.hazards[i] {
                    Hazard::Thwomp { s, rest, land, .. } => {
                        let y = thwomp_bottom(s, rest, land, sp);
                        host.commands.entity(e).insert(Transform::from_translation(to_bevy(world(s, y, 0.0))).with_rotation(along(s) * Quat::from_rotation_y(-FRAC_PI_2)));
                    }
                    Hazard::Bill { cannon_s, y, trig, .. } => match bill_s(cannon_s, trig, sp) {
                        Some(bs) if bs > sp - 3000.0 => {
                            host.commands.entity(e).insert((Transform::from_translation(to_bevy(world(bs, y, 0.0))).with_rotation(along(bs) * Quat::from_rotation_y(-FRAC_PI_2)).with_scale(Vec3::splat(0.5)), Visibility::Inherited));
                        }
                        _ => {
                            host.commands.entity(e).insert(Visibility::Hidden);
                        }
                    },
                    Hazard::Chomp { s, post_top, lunge, .. } => {
                        let y = post_top + CHOMP_R + 20.0 + chomp_lift(s, lunge, sp);
                        let wob = (self.t * 9.0 + s).sin() * 0.15;
                        host.commands.entity(e).insert(Transform::from_translation(to_bevy(world(s, y, 0.0))).with_rotation(along(s) * Quat::from_rotation_y(-FRAC_PI_2) * Quat::from_rotation_x(wob as f32)));
                        chomp_at = Some((s, post_top + 20.0, y));
                    }
                    _ => {}
                }
            }
            for (i, it) in seg.items.iter().enumerate() {
                let Some(Some(e)) = b.items.get(i) else { continue };
                if (it.s - sp).abs() > AHEAD {
                    continue;
                }
                let passed = it.s < sp - 120.0;
                let p = world(it.s, it.y + if it.kind == ItemKind::Heart { (self.t * 3.0).sin() * 20.0 } else { 0.0 }, 0.0);
                let tf = match it.kind {
                    ItemKind::Heart => Transform::from_translation(to_bevy(p)).with_rotation(along(it.s) * Quat::from_rotation_y(-FRAC_PI_2)).with_scale(Vec3::splat(2.2)),
                    ItemKind::Red => Transform::from_translation(to_bevy(p)).with_rotation(spin).with_scale(Vec3::splat(1.25)),
                    ItemKind::Coin => Transform::from_translation(to_bevy(p)).with_rotation(spin),
                };
                host.commands.entity(*e).insert((tf, if passed { Visibility::Hidden } else { Visibility::Inherited }));
            }
            for (i, ring) in seg.rings.iter().enumerate() {
                if ring.s < sp - 200.0 {
                    if let Some((e, _)) = b.rings.get(i) {
                        host.commands.entity(*e).insert(Visibility::Hidden);
                    }
                }
            }
        }
        // The coins glow in time.
        if let Some((_, gold, _)) = self.coin.clone() {
            if let Some(mut m) = host.materials.get_mut(&gold) {
                let k = 1.0 + 0.6 * (self.t as f32 * 5.0).sin();
                m.emissive = LinearRgba::rgb(0.55 * k, 0.36 * k, 0.02 * k);
            }
        }
        self.publish(host);
    }

    fn debug(&self) -> String {
        let f = self.run.flight;
        format!(
            "seed={} state={:?} s={:.0} y={:.0} speed={:.1} pitch={:.2} m={:.0} score={} hearts={} coins={} rings={} chain={} zone={:?} kind={:?} built={}",
            self.seed,
            self.state,
            f.s,
            f.y,
            f.speed,
            f.pitch,
            self.run.metres(),
            self.run.total(),
            self.run.hearts,
            self.run.score.coins,
            self.run.score.rings,
            self.run.score.chain,
            self.run.zone,
            self.run.course.at(f.s).kind,
            self.built.len()
        )
    }
}

impl Default for WingCapGlideExperiment {
    fn default() -> Self {
        Self::new()
    }
}

fn world_pos(s: f64, y: f64) -> [f64; 3] {
    world(s, y, 0.0)
}

/// Sideways rows of the terrain strip (distance from the path).
const LATS: [f64; 17] = [-12000.0, -8000.0, -5600.0, -4000.0, -2900.0, -2100.0, -1400.0, -800.0, 0.0, 800.0, 1400.0, 2100.0, 2900.0, 4000.0, 5600.0, 8000.0, 12000.0];

/// The terrain's height `lat` to the side of the path: the course's ground along it, rising into hills or cave walls
/// to the sides.
pub fn terrain_height(seg: &Segment, s: f64, lat: f64) -> f64 {
    let g = seg.ground_at(s);
    let a = lat.abs();
    let edge = |from: f64, to: f64| ((a - from) / (to - from)).clamp(0.0, 1.0);
    let smooth = |t: f64| t * t * (3.0 - 2.0 * t);
    match seg.zone {
        Zone::Battlefield => g + smooth(edge(1200.0, 7000.0)) * (900.0 + 500.0 * (s / 3100.0 + lat / 2700.0).sin()) + 90.0 * (s / 900.0 + lat / 700.0).sin() * edge(700.0, 2500.0),
        Zone::Fortress => g + smooth(edge(1600.0, 8000.0)) * 500.0 + 40.0 * (s / 700.0 + lat / 500.0).sin() * edge(900.0, 2500.0),
        Zone::Skyway => g + 60.0 * (s / 1300.0 + lat / 900.0).sin(),
        Zone::Cavern => g + smooth(edge(900.0, 2600.0)) * 2600.0,
    }
}

/// The cave roof `lat` to the side: the course's roof over the path, coming down into walls.
fn roof_height(course: &Course, s: f64, lat: f64) -> Option<f64> {
    let c = course.ceil(s)?;
    let a = lat.abs();
    // Over the path the roof keeps its height; to the sides it comes down into walls that meet the terrain, so a cave
    // mouth is a hole in a mountainside, not a slab in the sky.
    let t = ((a - 900.0) / 2600.0).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let floor = terrain_height(course.at(s), s, lat) - 40.0;
    Some(c + (floor - c) * t + 240.0 * (s / 500.0 + lat / 400.0).sin() * t * (1.0 - t))
}

/// A strip of terrain (or of cave roof, facing down) along a segment, in Bevy units, with world-tiling UVs.
pub fn terrain_mesh(course: &Course, seg: &Segment, roof: bool) -> Mesh {
    let tile = 300.0;
    let rows = ((seg.end - seg.start) / 160.0).ceil().max(1.0) as usize;
    let cols = LATS.len();
    let mut pos: Vec<[f32; 3]> = vec![];
    let mut uv: Vec<[f32; 2]> = vec![];
    let mut ok: Vec<bool> = vec![];
    for i in 0..=rows {
        let s = seg.start + (seg.end - seg.start) * i as f64 / rows as f64;
        for &lat in &LATS {
            let (y, there) = if roof {
                match roof_height(course, s, lat) {
                    Some(y) => (y, true),
                    None => (0.0, false),
                }
            } else {
                (terrain_height(seg, s, lat), true)
            };
            let p = world(s, y, lat);
            pos.push(to_bevy(p).to_array());
            uv.push([(p[0] / tile) as f32, (p[2] / tile) as f32]);
            ok.push(there);
        }
    }
    let mut idx = vec![];
    for i in 0..rows {
        for j in 0..cols - 1 {
            let (a, b, c, d) = (i * cols + j, i * cols + j + 1, (i + 1) * cols + j, (i + 1) * cols + j + 1);
            if !(ok[a] && ok[b] && ok[c] && ok[d]) {
                continue;
            }
            // Up-facing ground; the roof is wound the other way so it faces down.
            if roof {
                idx.extend([a as u32, c as u32, b as u32, b as u32, c as u32, d as u32]);
            } else {
                idx.extend([a as u32, b as u32, c as u32, b as u32, d as u32, c as u32]);
            }
        }
    }
    // Smooth normals from the triangles.
    let mut nor = vec![Vec3::ZERO; pos.len()];
    for t in idx.chunks(3) {
        let (a, b, c) = (Vec3::from(pos[t[0] as usize]), Vec3::from(pos[t[1] as usize]), Vec3::from(pos[t[2] as usize]));
        let n = (b - a).cross(c - a);
        for &k in t {
            nor[k as usize] += n;
        }
    }
    let nor: Vec<[f32; 3]> = nor.iter().map(|n| n.normalize_or(if roof { Vec3::NEG_Y } else { Vec3::Y }).to_array()).collect();
    if idx.is_empty() {
        return Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_intro_names_the_chosen_hero() {
        use crate::characters::{smash::Fighter, Character};
        assert!(intro_goal(Character::Smash(Fighter::Luigi).hero_name()).starts_with("Luigi has the wing cap"));
        assert!(intro_goal(Character::Mario.hero_name()).starts_with("Mario has the wing cap"));
    }

    /// The terrain strip follows the course's ground under the path, rises to the sides, and its faces point up (the
    /// roof's down); the path itself (where the hero flies) is never under the terrain.
    #[test]
    fn the_terrain_lies_under_the_band() {
        let mut course = Course::new(9);
        course.segment(24);
        for seg in course.segs.clone() {
            for k in 0..40 {
                let s = seg.start + (seg.end - seg.start) * k as f64 / 40.0;
                let (lo, hi) = seg.lo_hi(s);
                assert!(terrain_height(&seg, s, 0.0) < lo - R, "seg {} at {s}", seg.index);
                for lat in [-500.0, 0.0, 500.0] {
                    assert!(terrain_height(&seg, s, lat) < lo - R);
                    if let Some(r) = roof_height(&course, s, lat) {
                        assert!(r > hi + R, "roof over the band");
                    }
                }
            }
            let m = terrain_mesh(&course, &seg, false);
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
            assert!(n.iter().filter(|v| v[1] > 0.0).count() > n.len() * 9 / 10, "ground faces up");
            if seg.cave_from.is_some() {
                let r = terrain_mesh(&course, &seg, true);
                let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) = r.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
                assert!(n.iter().filter(|v| v[1] < 0.0).count() > n.len() / 2, "the roof faces down");
            }
        }
    }
}
