//! Endless Run (`runner.ts`): Mario auto-runs down a generated track using his real SM64
//! physics. You change lanes, jump and slide; one fall ends the run.
//!
//! Daily runs record your best attempt and replay it as a blue ghost Mario (a second skinned
//! Mario fed from recorded frames). Blocks use the real SM64 textures, per theme, with distance
//! fog that follows the theme; decor = trees on islands / towers / spinning cubes.
//! Not ported: the dome's cloud layer (palette blends per theme) and the coin glb.
//!
//! The run speeds up with distance (`runner_gen::speed_at`, Canabalt-style: fast at first, then less and less, capped):
//! Mario's own SM64 run is carried that much further each tick, and the generator widens gaps and stretches obstacle
//! runs by the same factor, so a jump that clears a gap at the start clears the gaps placed at any later speed. Coins in
//! a row build a multiplier (`runner_meta::CoinChain`) that a knock resets; three saved missions at a time; the arcade
//! HUD, an intro card and a results card (`arcade_hud`); the SM64 skybox of each themed section (`run_world`); the set
//! dressing streaming past the track, the ground far below, wind streaks, motes and dust (`runner_scenery`), with a
//! chase camera that widens its view with the speed, banks into sidesteps and sways with the stride.
//!
//! Test hooks: `JUMPMAN_RUN_SEED=<n>` (a random track), `JUMPMAN_RUN_AUTO=1` (an autopilot runs: screenshots, soak),
//! `JUMPMAN_RUN_DIE=<secs>` (the autopilot stops jumping after that long, so the run ends on the results card),
//! `JUMPMAN_RUN_GOD=1` (a fall puts Mario back on the track ahead: screenshots of every section).
use super::arcade_hud::{ArcadeHud, CardButton, Goal, HelpRow, Icon, Intro, Meter, ResultRow, Results, Stat, Track};
use super::run_world::{RunWorld, THEME_FOG};
use super::runner_scenery::{speed_fov, Paint, RunFx, Scenery};
use super::runner_meta::{run_score, CoinChain, MissionBook, RunProgress};
use crate::shell::theme::{ButtonKind, CREAM, GOLD, GOLD_HI, RED_HI};
use super::crowd::{init_clips, spawn_body, CrowdLook, CrowdMario};
use super::dock::DockItem;
use super::geometry::{add_box_collision, add_face};
use super::textures::{textured, tiled_box, tiled_top};
use super::runner_gen::*;
use super::runner_touch::{self, SwipeDriver};
use super::{store, CamPose, Experiment, ExperimentId, Host, StepOverride};
use crate::render::to_bevy;
use bevy::math::DVec3;
use bevy::prelude::*;
use jumpman_sim::collision::{Surface, SurfaceOptions};
use jumpman_sim::state::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Far from every course object, so nothing in the hidden course reaches Mario.
const ORIGIN_X: f64 = 120000.0;
const ORIGIN_TOP: f64 = 1000.0;
const AHEAD: f64 = 9000.0;
const BEHIND: f64 = 2500.0;
/// Ticks of "READY..." before the first run of a visit; a retry only gets a short beat (death to running again in under
/// 2 s, `MINIGAMES_AUDIT_3.md`).
const COUNTDOWN: u32 = 45;
const RETRY_COUNTDOWN: u32 = 12;
/// A run is over once Mario is this far below the last floor he stood on (block bottoms are 260 below their tops, so this
/// is clearly under the track; it was 1300, which spent most of a second watching the fall).
const FALL_OUT: f64 = 800.0;
/// Ticks after the fall before A starts the next run (a jump press still held from the fall must not skip the result).
const RETRY_LOCK: u32 = 8;

/// Mario's body for the boulders: a 37-unit cylinder 160 tall (SM64's hitbox).
const MARIO_R: f64 = 37.0;
const MARIO_H: f64 = 160.0;

fn hits_obstacle(b: &Block, feet: [f64; 3], sliding: bool) -> bool {
    let [x, y, z] = feet;
    let h = if sliding { 90. } else { MARIO_H };
    x + MARIO_R >= b.x0 && x - MARIO_R <= b.x1 && (z - b.z).abs() < b.width / 2. + MARIO_R
        && y < b.top && y + h > b.top - b.height
}

/// The horizontal move (x, z) that puts Mario (feet at `m`) outside a boulder (a sphere centred at `c`, radius `r`), or
/// `None` when they do not touch. He leaves sideways, away from the ball's centre (straight back down the track when dead
/// centre), also when he jumps into its upper half (the ball has no collision surfaces: he would sink into it). The body
/// is [`super::body::SQUEEZE`] of the contact reach, so the knock-back touch still lands first.
pub fn boulder_push(m: [f64; 3], c: [f64; 3], r: f64) -> Option<[f64; 2]> {
    // Closest point of Mario's vertical axis to the centre.
    let y = c[1].clamp(m[1], m[1] + MARIO_H);
    let dy = c[1] - y;
    let reach = (r + MARIO_R) * super::body::SQUEEZE as f64;
    if dy.abs() >= reach {
        return None;
    }
    let want = (reach * reach - dy * dy).sqrt();
    let (dx, dz) = (m[0] - c[0], m[2] - c[2]);
    let d = dx.hypot(dz);
    if d >= want {
        return None;
    }
    let (ux, uz) = if d > 0.01 { (dx / d, dz / d) } else { (-1.0, 0.0) };
    Some([c[0] + ux * want - m[0], c[2] + uz * want - m[2]])
}

/// Countdown ticks for the `runs`-th run of this visit (1-based).
pub fn countdown_for(runs: u32) -> u32 {
    if runs <= 1 { COUNTDOWN } else { RETRY_COUNTDOWN }
}

/// `SKIES` (top, mid, bottom) of the TS runner.
const SKY_STOPS: [(u32, u32, u32); 3] = [(0x2f7fd6, 0x8fcdf5, 0xe9f6ff), (0x3a3f8f, 0xf29a5c, 0xffe0b0), (0x3b1d73, 0xd48cff, 0xffd0ec)];
const SKY: [[f32; 3]; 3] = [[0.56, 0.80, 0.96], [0.95, 0.60, 0.36], [0.83, 0.55, 1.0]];

/// Today's shared seed: everyone runs the same track on the same day (UTC).
pub fn daily_seed_from_days(days_since_epoch: i64) -> f64 {
    // Civil-from-days (Howard Hinnant).
    let z = days_since_epoch + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y * 10000 + m * 100 + d) as f64
}

/// Score of a finished run: whole metres, and whether it beats `best`.
pub fn score_run(distance: f64, best: f64) -> (f64, bool) {
    let score = distance.floor();
    (score, score > best)
}

pub fn daily_seed() -> f64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    daily_seed_from_days(secs.div_euclid(86400))
}

fn surface_id(s: &Arc<Surface>) -> usize {
    Arc::as_ptr(s) as usize
}

struct Built {
    segment: Segment,
    entities: Vec<Entity>,
    surfaces: HashSet<usize>,
    coins: Vec<CoinEntry>,
    hazards: Vec<(Hazard, Entity, f64)>,
    obstacles: Vec<(usize, Entity)>,
}

struct CoinEntry {
    entity: Entity,
    pos: [f64; 3],
    taken: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunState {
    Ready,
    Running,
    Over,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Daily,
    Random,
}

pub struct EndlessRunnerExperiment {
    track: Option<RunnerTrack>,
    seed: f64,
    mode: Mode,
    run_ticks: u32,
    hits: u32,
    built: HashMap<usize, Built>,
    state: RunState,
    ticks: u32,
    coins: u32,
    best: f64,
    distance: f64,
    theme: i32,
    runs: u32,
    last_top: f64,
    cam_pos: DVec3,
    cam_look: DVec3,
    sky: [f32; 3],
    coin_mesh: Option<Handle<Mesh>>,
    coin_mat: Option<Handle<StandardMaterial>>,
    boulder: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    t: f64,
    tex: HashMap<(&'static str, u32), Handle<StandardMaterial>>,
    recording: Vec<Frame>,
    ghost_frames: Vec<Frame>,
    ghost: Option<CrowdMario>,
    spinners: Vec<(Entity, [f64; 3], Vec3, f32)>,
    tree_ok: bool,
    /// Ticks since the run ended (the result screen ignores the jump that was still held when Mario fell).
    over_ticks: u32,
    /// Hundreds of metres already announced this run, and whether the run has passed the stored best.
    milestone: u32,
    passed_best: bool,
    chain: CoinChain,
    book: MissionBook,
    /// Metres at the start of the current knock-free stretch, and the longest such stretch this run.
    clean_from: f64,
    clean_best: f64,
    best_score: u32,
    /// Missions finished during this run (indices into the book's set at the time).
    run_done: Vec<usize>,
    /// The intro card is up (the first run of a visit waits for the player).
    intro: bool,
    /// The results of the last run (the card is up while the run is over).
    results: Option<Results>,
    /// A brief announcement in the lane panel and its expiry (seconds of `t`).
    banner: (String, f64),
    world: Option<RunWorld>,
    /// `JUMPMAN_RUN_AUTO` / `_DIE`: the autopilot, and when it stops jumping.
    auto: bool,
    auto_die: Option<f64>,
    /// `JUMPMAN_RUN_GOD`: a fall puts Mario back on the track ahead instead of ending the run.
    god: bool,
    /// Seconds spent on the intro card (the autopilot starts the run after a beat).
    intro_t: f64,
    /// Set dressing per segment (`runner_scenery`) and the camera-side layer (ground, wind, motes).
    scenery: Scenery,
    fx: Option<RunFx>,
    /// Mario was airborne last tick (a landing kicks up dust), and ticks since the last running footfall puff.
    was_air: bool,
    stride: u32,
    /// The chase camera's eased field of view, bank (radians) and Mario's last rendered z (for the bank).
    fov: f64,
    roll: f64,
    last_z: f64,
    /// Shared fixed-step lane and move controller.
    swipe: SwipeDriver,
}

/// One recorded tick: x, y, z, yaw, action, arg, state, timer, speed, vy.
type Frame = [f64; 10];

const GHOST_KEY: &str = "jumpman.runner.ghost.lanes";
const MISSION_KEY: &str = "jumpman.runner.missions";
const PASTELS: [u32; 5] = [0xffb3d9, 0xb3e5ff, 0xd4b3ff, 0xfff0a3, 0xb3ffd1];
const TREE: &str = "actors/tree/bubbly_tree_geo.glb";

/// (top, side) texture per theme and block kind (`LOOK`).
fn look(theme: usize, kind: BlockKind) -> (&'static str, &'static str) {
    match (theme, kind) {
        (0, BlockKind::Floor) => ("grassTop", "grassEdge"),
        (1, BlockKind::Floor) => ("flagstone", "brick"),
        (_, BlockKind::Floor) => ("checker", "whiteBrick"),
        (2, BlockKind::Bridge) => ("rainbow", "rainbow"),
        (_, BlockKind::Bridge) => ("planks", "planks"),
        _ => unreachable!("obstacles have their own models"),
    }
}

/// The intro card's goal line, about the character the player picked; `swipes` = the one-finger touch controls are on.
pub fn intro_goal(hero: &str, swipes: bool) -> String {
    let how = if swipes { "Swipe sideways, tap to jump, swipe down to slide." } else { "Dodge, jump and slide." };
    format!("{hero} runs automatically. {how}")
}

fn hex(c: u32) -> Color {
    Color::srgb(((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0)
}

fn record_frame(m: &jumpman_sim::mario_runtime::MarioRuntime) -> Frame {
    [m.pos[0].round(), m.pos[1].round(), m.pos[2].round(), m.face_angle[1], m.action as f64, m.action_arg, m.action_state, m.action_timer, m.forward_vel.round(), m.vel[1].round()]
}

impl EndlessRunnerExperiment {
    pub fn new(seed: Option<f64>) -> Self {
        Self {
            track: None,
            seed: seed.unwrap_or_else(daily_seed),
            mode: if seed.is_some() { Mode::Random } else { Mode::Daily },
            run_ticks: 0,
            hits: 0,
            built: HashMap::new(),
            state: RunState::Ready,
            ticks: 0,
            coins: 0,
            best: 0.0,
            distance: 0.0,
            theme: -1,
            runs: 0,
            last_top: ORIGIN_TOP,
            cam_pos: DVec3::ZERO,
            cam_look: DVec3::ZERO,
            sky: SKY[0],
            coin_mesh: None,
            coin_mat: None,
            boulder: None,
            t: 0.0,
            tex: HashMap::new(),
            recording: vec![],
            ghost_frames: vec![],
            ghost: None,
            spinners: vec![],
            tree_ok: false,
            over_ticks: 0,
            milestone: 0,
            passed_best: false,
            chain: CoinChain::default(),
            book: MissionBook::default(),
            clean_from: 0.0,
            clean_best: 0.0,
            best_score: 0,
            run_done: vec![],
            intro: true,
            results: None,
            banner: (String::new(), 0.0),
            world: None,
            auto: std::env::var_os("JUMPMAN_RUN_AUTO").is_some(),
            auto_die: std::env::var("JUMPMAN_RUN_DIE").ok().and_then(|s| s.parse().ok()),
            god: std::env::var_os("JUMPMAN_RUN_GOD").is_some(),
            intro_t: 0.0,
            scenery: Scenery::default(),
            fx: None,
            was_air: false,
            stride: 0,
            fov: 60.0,
            roll: 0.0,
            last_z: 0.0,
            swipe: SwipeDriver::default(),
        }
    }

    fn best_key(&self) -> String {
        if self.mode == Mode::Daily {
            format!("jumpman.runner.best.daily.{}", self.seed)
        } else {
            "jumpman.runner.best".into()
        }
    }

    /// Textured material for a block face (`tint` is the theme-2 pastel or white).
    fn material(&mut self, host: &mut Host, texture: &'static str, tint: u32) -> Handle<StandardMaterial> {
        if let Some(m) = self.tex.get(&(texture, tint)) {
            return m.clone();
        }
        let m = textured(host, texture, hex(tint));
        self.tex.insert((texture, tint), m.clone());
        m
    }

    fn stream(&mut self, host: &mut Host, x: f64) {
        // Build every segment that starts within reach ahead; retire those far behind.
        let mut i = 0;
        loop {
            let seg = self.track.as_mut().unwrap().segment(i).clone();
            if seg.start > x + AHEAD {
                break;
            }
            if seg.end < x - BEHIND {
                self.retire(host, i);
            } else if !self.built.contains_key(&i) {
                self.build(host, seg);
            }
            i += 1;
        }
    }

    fn build(&mut self, host: &mut Host, segment: Segment) {
        let mut built = Built { segment: segment.clone(), entities: vec![], surfaces: HashSet::new(), coins: vec![], hazards: vec![], obstacles: vec![] };
        let mut lowest = f64::INFINITY;
        for (n, block) in segment.blocks.iter().enumerate() {
            if !matches!(block.kind, BlockKind::Floor | BlockKind::Bridge) {
                built.obstacles.push((n, self.scenery.obstacle(host, block)));
                continue;
            }
            let center = [(block.x0 + block.x1) / 2.0, block.top - block.height / 2.0, block.z];
            let size = [block.x1 - block.x0, block.height, block.width];
            let (top_tex, side_tex) = look(block.theme, block.kind);
            let tint = if block.theme == 2 && block.kind != BlockKind::Bridge { PASTELS[(segment.index + n) % PASTELS.len()] } else { 0xffffff };
            let side = self.material(host, side_tex, if block.kind == BlockKind::Floor && block.theme == 2 { 0xffffff } else { tint });
            let tile = if block.kind == BlockKind::Bridge { 140.0 } else { 240.0 };
            let mesh = host.meshes.add(tiled_box(size, tile));
            let e = host.spawn((Mesh3d(mesh), MeshMaterial3d(side), Transform::from_translation(to_bevy(center))));
            built.entities.push(e);
            // The top face gets its own texture (grass on top, dirt on the sides).
            let top_mat = self.material(host, top_tex, tint);
            let top_mesh = host.meshes.add(tiled_top(size[0], size[2], tile));
            let skin = host.spawn((Mesh3d(top_mesh), MeshMaterial3d(top_mat), Transform::from_translation(to_bevy([center[0], block.top + 0.6, center[2]]))));
            built.entities.push(skin);
            let mut faces = vec![];
            add_box_collision(host.world_mut(), center, size, 0.0, &mut faces, &SurfaceOptions::default());
            for face in &faces {
                built.surfaces.insert(surface_id(face));
            }
            lowest = lowest.min(block.top);
        }
        let (coin_mesh, coin_mat) = match (&self.coin_mesh, &self.coin_mat) {
            (Some(a), Some(b)) => (a.clone(), b.clone()),
            _ => {
                let mesh = host.meshes.add(Cylinder::new(45.0 * crate::render::SCALE, 12.0 * crate::render::SCALE));
                // Lit gold that glows a little: the spin catches the light instead of reading as a flat yellow blob.
                let mat = host.materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.8, 0.12), emissive: LinearRgba::rgb(0.5, 0.33, 0.02), metallic: 0.25, perceptual_roughness: 0.35, ..default() });
                self.coin_mesh = Some(mesh.clone());
                self.coin_mat = Some(mat.clone());
                (mesh, mat)
            }
        };
        for p in &segment.coins {
            let e = host.spawn((Mesh3d(coin_mesh.clone()), MeshMaterial3d(coin_mat.clone()), Transform::from_translation(to_bevy(*p)).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
            built.coins.push(CoinEntry { entity: e, pos: *p, taken: false });
        }
        let (bm, bmat) = match &self.boulder {
            Some(b) => b.clone(),
            None => {
                let b = (host.meshes.add(Sphere::new(150.0 * crate::render::SCALE).mesh().ico(2).unwrap()), host.lit(Color::srgb(0.69, 0.63, 0.56)));
                self.boulder = Some(b.clone());
                b
            }
        };
        for h in &segment.hazards {
            let e = host.spawn((Mesh3d(bm.clone()), MeshMaterial3d(bmat.clone()), Transform::from_translation(to_bevy([h.x, h.top + h.radius, 0.0]))));
            built.hazards.push((h.clone(), e, 0.0));
        }
        self.decorate(host, &mut built);
        self.scenery.spawn_segment(host, &segment, self.seed, &mut built.entities);
        // A catch floor far below keeps Mario's floor query valid while he falls.
        let y = lowest - 3500.0;
        let mut catch = vec![];
        add_face(
            host.world_mut(),
            &[[segment.start - 3000.0, y, -6000.0], [segment.end + 3000.0, y, -6000.0], [segment.end + 3000.0, y, 6000.0], [segment.start - 3000.0, y, 6000.0]],
            [0.0, 1.0, 0.0],
            &mut catch,
            &SurfaceOptions::default(),
        );
        built.surfaces.extend(catch.iter().map(surface_id));
        self.built.insert(segment.index, built);
    }

    fn retire(&mut self, host: &mut Host, index: usize) {
        let Some(built) = self.built.remove(&index) else { return };
        host.world_mut().remove_surfaces(&|s| built.surfaces.contains(&(s as *const Surface as usize)));
        for (_, entity) in built.obstacles {
            host.commands.entity(entity).despawn();
        }
        // The segment's spinning cubes go with it (turning a despawned cube used to end the app in the sky section).
        let gone: HashSet<Entity> = built.entities.iter().copied().collect();
        self.spinners.retain(|s| !gone.contains(&s.0));
        for e in built.entities.iter().chain(built.coins.iter().filter(|c| !c.taken).map(|c| &c.entity)).chain(built.hazards.iter().map(|h| &h.1)) {
            host.commands.entity(*e).despawn();
        }
    }

    /// Trees on islands beside the track, towers, spinning pastel cubes (`decorate`).
    fn decorate(&mut self, host: &mut Host, built: &mut Built) {
        let segment = built.segment.clone();
        let mut state = segment.index as f64 * 7919.0 + self.seed;
        let mut random = move || {
            state = (state * 16807.0) % 2147483647.0;
            state / 2147483647.0
        };
        let mut x = segment.start + 400.0;
        while x < segment.end {
            let side = if random() < 0.5 { -1.0 } else { 1.0 };
            match segment.theme {
                0 => {
                    let z = side * (1700.0 + random() * 2500.0);
                    let y = segment.exit_top - 300.0 - random() * 900.0;
                    let edge = self.material(host, "grassEdge", 0xffffff);
                    let mesh = host.meshes.add(tiled_box([700.0, 200.0, 700.0], 240.0));
                    built.entities.push(host.spawn((Mesh3d(mesh), MeshMaterial3d(edge), Transform::from_translation(to_bevy([x, y - 100.0, z])))));
                    let grass = self.material(host, "grassTop", 0xffffff);
                    let top = host.meshes.add(tiled_top(700.0, 700.0, 240.0));
                    built.entities.push(host.spawn((Mesh3d(top), MeshMaterial3d(grass), Transform::from_translation(to_bevy([x, y + 0.6, z])))));
                    let height = 380.0 + random() * 220.0;
                    if host.asset_root.exists(TREE) {
                        self.tree_ok = true;
                        // The glb tree is roughly 400 units tall at scale 1.
                        let k = (height / 400.0) as f32;
                        built.entities.push(host.spawn((crate::render::scene(host.assets, TREE), Transform::from_translation(to_bevy([x, y, z])).with_scale(Vec3::splat(k)), Visibility::Inherited)));
                    }
                }
                1 => {
                    let height = 1800.0 + random() * 2400.0;
                    let z = side * (2000.0 + random() * 3000.0);
                    let wall = self.material(host, "sandstone", 0xffffff);
                    let tower = host.meshes.add(Cylinder::new(280.0 * crate::render::SCALE, height as f32 * crate::render::SCALE));
                    let cy = segment.exit_top - 1800.0 + height / 2.0;
                    built.entities.push(host.spawn((Mesh3d(tower), MeshMaterial3d(wall), Transform::from_translation(to_bevy([x, cy, z])))));
                    let roof = host.meshes.add(Cone::new(340.0 * crate::render::SCALE, 460.0 * crate::render::SCALE));
                    let red = self.scenery.paint(host, Paint::Flat(0xbf382b));
                    built.entities.push(host.spawn((Mesh3d(roof), MeshMaterial3d(red), Transform::from_translation(to_bevy([x, cy + height / 2.0 + 230.0, z])))));
                }
                _ => {
                    let size = 300.0 + random() * 600.0;
                    let tint = PASTELS[(random() * PASTELS.len() as f64).floor() as usize % PASTELS.len()];
                    let mat = self.material(host, "checker", tint);
                    let mesh = host.meshes.add(tiled_box([size; 3], 200.0));
                    let y = segment.exit_top + (random() - 0.3) * 2400.0;
                    let z = side * (1500.0 + random() * 3500.0);
                    let rot = Vec3::new(random() as f32 * 3.0, random() as f32 * 3.0, 0.0);
                    let spin = 0.2 + random() as f32 * 0.5;
                    let e = host.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(to_bevy([x, y, z])).with_rotation(Quat::from_euler(EulerRot::XYZ, rot.x, rot.y, 0.0))));
                    built.entities.push(e);
                    self.spinners.push((e, [x, y, z], rot, spin));
                }
            }
            x += 900.0 + random() * 900.0;
        }
        self.landmarks(host, built, &mut random);
    }

    /// The far layer, well off the track: floating grass islands with trees, sandstone pyramids rising out of the dunes,
    /// banks of cloud: the world goes on past the track instead of stopping at the blocks.
    fn landmarks(&mut self, host: &mut Host, built: &mut Built, random: &mut impl FnMut() -> f64) {
        let segment = built.segment.clone();
        let mut x = segment.start + random() * 1500.0;
        while x < segment.end {
            let side = if random() < 0.5 { -1.0 } else { 1.0 };
            let z = side * (6500.0 + random() * 7000.0);
            match segment.theme {
                0 => {
                    let (w, d) = (1800.0 + random() * 2200.0, 1600.0 + random() * 1800.0);
                    let y = segment.exit_top - 600.0 + (random() - 0.5) * 2600.0;
                    let edge = self.material(host, "grassEdge", 0xffffff);
                    let grass = self.material(host, "grassTop", 0xffffff);
                    let body = host.meshes.add(tiled_box([w, 700.0, d], 300.0));
                    built.entities.push(host.spawn((Mesh3d(body), MeshMaterial3d(edge.clone()), Transform::from_translation(to_bevy([x, y - 350.0, z])))));
                    // A rocky underside tapering away below.
                    let under = host.meshes.add(Cone::new((w.min(d) * 0.5) as f32 * crate::render::SCALE, 1400.0 * crate::render::SCALE).mesh().resolution(7));
                    built.entities.push(host.spawn((Mesh3d(under), MeshMaterial3d(edge), Transform::from_translation(to_bevy([x, y - 1400.0, z])).with_rotation(Quat::from_rotation_x(std::f32::consts::PI)))));
                    let top = host.meshes.add(tiled_top(w, d, 300.0));
                    built.entities.push(host.spawn((Mesh3d(top), MeshMaterial3d(grass), Transform::from_translation(to_bevy([x, y + 0.6, z])))));
                    if self.tree_ok {
                        for _ in 0..3 {
                            let (tx, tz) = (x + (random() - 0.5) * w * 0.7, z + (random() - 0.5) * d * 0.7);
                            let k = (2.0 + random() * 1.2) as f32;
                            built.entities.push(host.spawn((crate::render::scene(host.assets, TREE), Transform::from_translation(to_bevy([tx, y, tz])).with_scale(Vec3::splat(k)), Visibility::Inherited)));
                        }
                    }
                }
                1 => {
                    let r = 1600.0 + random() * 2200.0;
                    let h = r * (1.1 + random() * 0.4);
                    let sand = self.material(host, "sandstone", 0xffffff);
                    let pyramid = host.meshes.add(Cone::new(r as f32 * crate::render::SCALE, h as f32 * crate::render::SCALE).mesh().resolution(4));
                    let base = segment.exit_top - 2600.0;
                    built.entities.push(host.spawn((Mesh3d(pyramid), MeshMaterial3d(sand), Transform::from_translation(to_bevy([x, base + h / 2.0, z])).with_rotation(Quat::from_rotation_y(random() as f32)))));
                }
                _ => {
                    let cloud = self.scenery.paint(host, Paint::Cloud);
                    let puff = host.meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap());
                    let y = segment.exit_top - 1500.0 - random() * 1200.0;
                    for _ in 0..5 {
                        let r = 700.0 + random() * 900.0;
                        let p = [x + (random() - 0.5) * 2600.0, y + random() * 500.0, z + (random() - 0.5) * 1500.0];
                        built.entities.push(host.spawn((Mesh3d(puff.clone()), MeshMaterial3d(cloud.clone()), Transform::from_translation(to_bevy(p)).with_scale(Vec3::new(1.4, 0.7, 1.0) * r as f32 * crate::render::SCALE))));
                    }
                }
            }
            x += 2600.0 + random() * 2600.0;
        }
    }

    fn load_ghost(&self) -> Vec<Frame> {
        if self.mode != Mode::Daily {
            return vec![];
        }
        let Some(serde_json::Value::Array(rows)) = store::get(&format!("{GHOST_KEY}.{}", self.seed)) else { return vec![] };
        rows.iter()
            .filter_map(|r| {
                let a = r.as_array()?;
                let mut f = [0.0; 10];
                for (i, v) in a.iter().take(10).enumerate() {
                    f[i] = v.as_f64()?;
                }
                Some(f)
            })
            .collect()
    }

    /// Show frame `t` of the recorded ghost (fractional ticks interpolate position).
    fn show_ghost(&mut self, host: &mut Host, dt: f64) {
        let t = self.run_ticks as f64;
        let showing = self.state == RunState::Running && !self.ghost_frames.is_empty() && t < self.ghost_frames.len() as f64 - 1.0;
        let Some(ghost) = self.ghost.as_mut() else { return };
        let Some(entity) = ghost.entity else { return };
        if !showing {
            host.commands.entity(entity).insert(Visibility::Hidden);
            return;
        }
        let (i, k) = (t.floor() as usize, 0.0);
        let (a, b) = (self.ghost_frames[i], self.ghost_frames[(i + 1).min(self.ghost_frames.len() - 1)]);
        let r = &mut ghost.runtime;
        r.pos = [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
        r.face_angle[1] = a[3];
        r.action = a[4] as u32;
        r.action_arg = a[5];
        r.action_state = a[6];
        r.action_timer = a[7];
        r.forward_vel = a[8];
        r.intended_mag = a[8].abs();
        r.vel = [0.0, a[9], 0.0];
        ghost.sync_previous();
        ghost.update_pose();
        host.commands.entity(entity).insert(Visibility::Inherited);
        let eye = host.rig.eye;
        ghost.render(host.commands, 1.0, dt, (DVec3::from(ghost.runtime.pos) - DVec3::new(eye.x, eye.y, eye.z)).length());
    }

    fn dock(&self, host: &mut Host) {
        let mut daily = DockItem::new("Daily", KeyCode::KeyM, 0);
        daily.selected = self.mode == Mode::Daily;
        let mut random = DockItem::new("Random", KeyCode::KeyM, 0);
        random.selected = self.mode == Mode::Random;
        host.set_dock(vec![daily, random, DockItem::new("Run again", KeyCode::Space, 1).primary()]);
    }

    fn start_run(&mut self, host: &mut Host) {
        for index in self.built.keys().copied().collect::<Vec<_>>() {
            self.retire(host, index);
        }
        self.spinners.clear();
        self.ghost_frames = self.load_ghost();
        self.recording.clear();
        self.dock(host);
        self.best = store::get_f64(&self.best_key()).unwrap_or(0.0);
        self.run_ticks = 0;
        self.hits = 0;
        self.track = Some(RunnerTrack::new(self.seed, ORIGIN_X, ORIGIN_TOP));
        let world = jumpman_sim::collision::CollisionWorld::new(1024.0, 1e9);
        let face_yaw = 0x4000 as f64; // +X
        host.set_mario_world(Arc::new(world), jumpman_sim::mario_runtime::SpawnPoint { action: None, pos: [ORIGIN_X, ORIGIN_TOP + 300.0, 0.0], face_yaw }, -1e9);
        self.stream(host, ORIGIN_X);
        host.place_mario([ORIGIN_X, ORIGIN_TOP, 0.0], Some(face_yaw));
        self.state = RunState::Ready;
        self.ticks = 0;
        self.coins = 0;
        self.distance = 0.0;
        self.milestone = 0;
        self.passed_best = false;
        self.banner = Default::default();
        self.chain = CoinChain::default();
        self.clean_from = 0.0;
        self.clean_best = 0.0;
        self.run_done.clear();
        self.results = None;
        self.swipe = SwipeDriver::default();
        self.best_score = store::get_f64(&self.score_key()).unwrap_or(0.0) as u32;
        self.book = MissionBook::from_json(store::get(MISSION_KEY).as_ref());
        self.last_top = ORIGIN_TOP;
        self.theme = -1;
        self.runs += 1;
        self.cam_pos = DVec3::ZERO;
        if !self.intro && !self.ghost_frames.is_empty() && self.runs <= 2 {
            host.toast("BEAT YOUR GHOST", 1.4);
        }
        host.status("");
    }

    fn score_key(&self) -> String {
        format!("{}.score", self.best_key())
    }

    /// The knock-free stretch ends here (a boulder, a stumble at a hurdle): the multiplier goes too.
    fn knocked(&mut self, host: &mut Host) {
        self.clean_best = self.clean_best.max(self.distance - self.clean_from);
        self.clean_from = self.distance;
        if self.chain.hit() {
            self.show_banner("CHAIN BROKEN", 1.0);
            host.fx("bonk", host.sim.mario.pos);
        }
    }

    fn show_banner(&mut self, text: &str, secs: f64) {
        self.banner = (text.to_string(), self.t + secs);
    }

    fn progress(&self) -> RunProgress {
        RunProgress { metres: self.distance, coins: self.coins, clean_metres: self.clean_best.max(self.distance - self.clean_from), best_mult: self.chain.best_mult.max(1), score: run_score(self.distance, &self.chain) }
    }

    /// Missions met during the run are ticked (and saved) at once.
    fn check_missions(&mut self, host: &mut Host) {
        if self.state != RunState::Running {
            return;
        }
        let p = self.progress();
        let set = self.book.missions();
        for i in self.book.check(&p) {
            self.run_done.push(i);
            if !self.auto {
                store::set(MISSION_KEY, self.book.to_json());
            }
            host.toast(&format!("MISSION COMPLETE: {}", set[i].text().to_uppercase()), 2.2);
            host.fx("star_sound", host.sim.mario.pos);
        }
    }

    fn mission_goals(&self) -> Vec<Goal> {
        self.book.missions().iter().zip(self.book.done).map(|(m, d)| Goal { text: m.text(), done: d }).collect()
    }

    fn intro_card(&self, host: &Host) -> Intro {
        let k = |keys: &'static str, touch: &'static str, pad: &'static str| host.prompt(keys, touch, pad).to_string();
        // The touch text names the swipes (`runner_touch`): on a touch screen they replace the stick and the buttons.
        let swipes = host.touch && !host.pad;
        let track = if self.mode == Mode::Daily { format!("TODAY'S TRACK {}", self.seed) } else { "RANDOM TRACK".to_string() };
        let best = if self.best > 0.0 { format!("BEST {} m  -  {track}", self.best) } else { track };
        Intro {
            kicker: "ENDLESS RUN".into(),
            title: "ENDLESS RUN".into(),
            goal: intro_goal(host.character.hero_name(), swipes),
            rows: vec![
                HelpRow::new(&k("A / D", "SWIPE", "STICK"), 0xc32442, "CHANGE LANE", "Left or right moves one lane, even in the air. Dodge red blocks."),
                HelpRow::new(&k("SPACE", "TAP", "A"), 0xf46719, "JUMP", "Clear orange hurdles and gaps. Follow the high coins."),
                HelpRow::new(&k("S / CTRL", "SWIPE DOWN", "Z"), 0x1975d9, "SLIDE", "Duck under blue gates. In the air, drop into a slide."),
                HelpRow::new("COINS", 0xb8860b, "CHAIN COINS", "10 coins raise your multiplier. A hit resets it. A fall ends the run."),
            ],
            goals_head: format!("MISSIONS  (set {})", self.book.level + 1),
            goals: self.mission_goals(),
            note: best,
            buttons: vec![CardButton::new("RUN!", KeyCode::Space, ButtonKind::Gold), CardButton::new(if self.mode == Mode::Daily { "RANDOM TRACK" } else { "DAILY TRACK" }, KeyCode::KeyM, ButtonKind::Blue)],
        }
    }

    /// Fill the arcade HUD for this frame.
    fn publish(&mut self, host: &mut Host) {
        let speed = speed_at(self.distance);
        let intro = if self.intro { Some(self.intro_card(host)) } else { None };
        // Coach the first three moves in the existing top panel, clear of the road.
        let x = host.sim.mario.pos[0];
        let cue = self.built.values().filter(|b| b.segment.index <= 3 && self.runs == 1)
            .flat_map(|b| &b.segment.blocks)
            .find(|b| b.x0 >= x && b.x0 - x < 1150. * speed && match b.kind {
                BlockKind::Pillar => self.swipe.lane == 1,
                BlockKind::Hurdle => host.sim.mario.action & ACT_FLAG_AIR == 0,
                BlockKind::Gate => true,
                _ => false,
            })
            .map(|b| match b.kind {
                BlockKind::Pillar => host.prompt("A / D", "SWIPE LEFT / RIGHT", "STICK LEFT / RIGHT"),
                BlockKind::Gate => host.prompt("S TO SLIDE", "SWIPE DOWN", "Z TO SLIDE"),
                _ => host.prompt("SPACE TO JUMP", "TAP TO JUMP", "A TO JUMP"),
            });
        let hud: &mut ArcadeHud = host.hud;
        hud.active = true;
        let mult = self.chain.mult();
        let mult_color = [CREAM, GOLD_HI, GOLD, hex(0xff9a3c), RED_HI][(mult as usize).clamp(1, 5) - 1];
        hud.corner = Some(Stat::new("METRES", format!("{}", self.distance.floor()), Color::WHITE));
        hud.meter = Some(Meter { label: format!("x{mult} COINS"), frac: self.chain.frac(), color: mult_color });
        let lane = format!("LANE {}", self.swipe.lane + 1);
        let sliding = host.sim.mario.action == ACT_CROUCH_SLIDE;
        let label = if sliding {
            "SLIDING".into()
        } else if let Some(cue) = cue {
            cue.to_string()
        } else if self.t < self.banner.1 {
            self.banner.0.clone()
        } else {
            format!("{}   {:.0}%", THEMES[self.theme.max(0) as usize].0, speed * 100.)
        };
        let color = if sliding { hex(0x79eeff) } else if cue.is_some() || speed > 1.3 { GOLD_HI } else { Color::WHITE };
        hud.center = Some(Stat::new(&label.to_uppercase(), lane, color));
        hud.right = vec![Stat::new("COINS", self.coins.to_string(), GOLD_HI).icon(Icon::Coin), Stat::new("SCORE", run_score(self.distance, &self.chain).to_string(), Color::WHITE).icon(Icon::Star)];
        let target = if self.best > self.distance { self.best } else { ((self.distance / 500.0).floor() + 1.0) * 500.0 };
        let mut marks = vec![];
        if !self.ghost_frames.is_empty() && self.state == RunState::Running {
            let g = self.ghost_frames.get(self.run_ticks as usize).or(self.ghost_frames.last()).map_or(0.0, |f| (f[0] - ORIGIN_X) / 100.0);
            marks.push(((g / target) as f32, hex(0x4f9bff)));
        }
        hud.track = Some(Track {
            frac: (self.distance / target) as f32,
            marks,
            left: "0".into(),
            right: if self.best > self.distance { format!("BEST {}", self.best) } else if self.best > 0.0 { "NEW BEST!".into() } else { format!("{}", target) },
        });
        // Only the countdown can cover the road. During play announcements stay in the lane panel.
        let (banner, color) = if self.state == RunState::Ready && !self.intro {
            let left = countdown_for(self.runs).saturating_sub(self.ticks);
            if self.runs <= 1 { ((left / 15 + 1).min(3).to_string(), Some(Color::WHITE)) } else { ("GO!".to_string(), Some(GOLD)) }
        } else if self.state == RunState::Running && self.run_ticks < 20 {
            ("GO!".to_string(), Some(GOLD))
        } else {
            (String::new(), None)
        };
        hud.banner = banner;
        hud.banner_color = color;
        hud.sub.clear();
        hud.intro = intro;
        hud.results = if self.state == RunState::Over && self.over_ticks > RETRY_LOCK / 2 { self.results.clone() } else { None };
    }

    /// The autopilot uses the same moves and timing as the player.
    fn autopilot<'a>(swipe: &mut SwipeDriver, m: &jumpman_sim::mario_runtime::MarioRuntime, blocks: impl Iterator<Item = &'a Block> + Clone) {
        let x = m.pos[0];
        let speed = speed_at((x - ORIGIN_X) / 100.);
        let next = blocks.clone().filter(|b| b.x1 >= x && b.kind != BlockKind::Floor)
            .min_by(|a,b| a.x0.total_cmp(&b.x0).then_with(|| a.z.total_cmp(&b.z)));
        if let Some(b) = next {
            let dx = b.x0 - x;
            match b.kind {
                BlockKind::Bridge if dx < 850. * speed => swipe.lane = runner_touch::nearest_lane(b.z),
                BlockKind::Pillar if dx < 750. * speed => {
                    swipe.lane = (0..3).find(|&lane| !blocks.clone().any(|p| p.kind == BlockKind::Pillar &&
                        p.x0 == b.x0 && p.z == LANES[lane])).unwrap_or(1);
                }
                BlockKind::Hurdle if dx > 0. && dx < 350. * speed && m.action & ACT_FLAG_AIR == 0 =>
                    swipe.gesture(runner_touch::Gesture::Tap),
                BlockKind::Gate if dx > 0. && dx < 330. * speed && m.action != ACT_CROUCH_SLIDE =>
                    swipe.gesture(runner_touch::Gesture::Down),
                _ => {}
            }
        }
        if m.action & ACT_FLAG_AIR == 0 && m.forward_vel > 1. {
            let probe = m.world.find_floor(x + 160. * speed, m.pos[1] + 700., m.pos[2]);
            if probe.surface.is_none() || probe.height < m.pos[1] - 300. || probe.height > m.pos[1] + 60. {
                swipe.gesture(runner_touch::Gesture::Tap);
            }
        }
    }

    /// The run is carried `speed - 1` times further than Mario's own step, along his heading; walls still stop him.
    fn carry(&mut self, host: &mut Host) {
        if let Some(d) = carry_offset(&host.sim.mario, speed_at(self.distance)) {
            host.shift_mario(d);
        }
    }

    /// Breakable obstacles use the runner's actual stance and position. The floor remains
    /// solid, but a missed move breaks the chain once instead of pinning the runner to a wall.
    fn step_obstacles(&mut self, host: &mut Host) {
        let m = &host.sim.mario;
        let mut hit = false;
        for built in self.built.values_mut() {
            built.obstacles.retain(|&(i, entity)| {
                let block = &built.segment.blocks[i];
                let collided = hits_obstacle(block, m.pos, m.action == ACT_CROUCH_SLIDE);
                if collided || m.pos[0] > block.x1 + MARIO_R {
                    hit |= collided;
                    host.commands.entity(entity).despawn();
                    false
                } else { true }
            });
        }
        if hit {
            self.hits += 1;
            self.knocked(host);
            let m = &mut host.sim.mario;
            m.forward_vel = m.forward_vel.min(16.);
            let pos = m.pos;
            host.particles.sparks([pos[0], pos[1]+100., pos[2]], 16);
            host.fx("break_box", pos);
        }
    }

    /// Boulders sweep across the track; touching one knocks Mario back.
    fn step_hazards(&mut self, host: &mut Host) {
        let ticks = self.ticks as f64;
        let mut hit = false;
        for built in self.built.values_mut() {
            for (hazard, entity, z_last) in &mut built.hazards {
                let angle = (ticks / hazard.period + hazard.phase) * std::f64::consts::TAU;
                let z = angle.sin() * hazard.sweep;
                let y = hazard.top + hazard.radius;
                *z_last = z;
                let tf = Transform::from_translation(to_bevy([hazard.x, y, z])).with_rotation(Quat::from_rotation_x((z / hazard.radius) as f32));
                host.commands.entity(*entity).insert(tf);
                let m = &mut host.sim.mario;
                let (dx, dy, dz) = (m.pos[0] - hazard.x, m.pos[1] + 80.0 - y, m.pos[2] - z);
                if (dx * dx + dy * dy + dz * dz).sqrt() < hazard.radius + 60.0 && m.take_damage(1.0, Some([hazard.x - 200.0, y, z])) {
                    m.hurt_counter = 0.0;
                    hit = true;
                }
                // The boulder is solid: hurt or not (the invincibility after a hit used to let Mario run through it), he
                // ends up outside it.
                if let Some(d) = boulder_push(host.sim.mario.pos, [hazard.x, y, z], hazard.radius) {
                    host.shift_mario([d[0], 0.0, d[1]]);
                }
            }
        }
        if hit {
            self.hits += 1;
            self.knocked(host);
        }
    }

    /// Feedback while running: every 100 m, and the moment the run passes the best one (the ghost's distance).
    fn announce_progress(&mut self, host: &mut Host) {
        let pos = host.sim.mario.pos;
        let hundreds = (self.distance / 100.0).floor() as u32;
        let passing = self.best > 0.0 && !self.passed_best && self.distance > self.best;
        if hundreds > self.milestone {
            self.milestone = hundreds;
            if !passing && hundreds % 5 == 0 {
                self.show_banner(&format!("{} M!", hundreds * 100), 1.2);
            }
            host.fx("coin", [pos[0], pos[1] + 160.0, pos[2]]);
        }
        if passing {
            self.passed_best = true;
            self.show_banner(if self.ghost_frames.is_empty() { "PAST YOUR BEST!" } else { "GHOST BEATEN!" }, 2.0);
            host.fx("star_sound", pos);
        }
    }

    fn game_over(&mut self, host: &mut Host) {
        self.state = RunState::Over;
        let (metres, record) = score_run(self.distance, self.best);
        self.over_ticks = 0;
        let previous_best = self.best;
        if record {
            self.best = metres;
            // The best daily run becomes the ghost for today's track (the autopilot's runs are never saved).
            if !self.auto {
                store::set(&self.best_key(), serde_json::json!(metres));
            }
            if self.mode == Mode::Daily && !self.auto {
                store::set(&format!("{GHOST_KEY}.{}", self.seed), serde_json::json!(self.recording));
            }
        }
        let progress = self.progress();
        let score = progress.score;
        let score_record = score > self.best_score;
        if score_record {
            self.best_score = score;
            if !self.auto {
                store::set(&self.score_key(), serde_json::json!(score));
            }
        }
        let goals = self.mission_goals();
        let mut unlocks = vec![];
        if self.book.advance() {
            if !self.auto {
                store::set(MISSION_KEY, self.book.to_json());
            }
            unlocks.push(format!("MISSION SET {} - NEW GOALS NEXT RUN", self.book.level + 1));
        }
        let theme = THEMES[self.theme.max(0) as usize].0;
        self.results = Some(Results {
            kicker: "ENDLESS RUN".into(),
            title: if record { "WHAT A RUN!".into() } else { "YOU FELL!".into() },
            title_color: Some(if record { GOLD } else { RED_HI }),
            big: format!("{metres} m"),
            big_label: format!("REACHED {}", theme.to_uppercase()),
            record: record || score_record,
            medal: None,
            rows: vec![
                ResultRow::new("Score", score.to_string(), if score_record { GOLD } else { Color::WHITE }),
                ResultRow::new("Coins", format!("{}  (best chain x{})", self.coins, self.chain.best_mult.max(1)), GOLD_HI),
                ResultRow::new("Longest clean run", format!("{} m", progress.clean_metres.floor()), Color::WHITE),
                ResultRow::new(if record { "Best distance (new!)" } else { "Best distance" }, if record && previous_best > 0.0 { format!("{} m  (was {})", self.best, previous_best) } else { format!("{} m", self.best) }, if record { GOLD } else { GOLD_HI }),
            ],
            goals_head: "MISSIONS".into(),
            goals,
            unlocks,
            buttons: vec![CardButton::new("RUN AGAIN", KeyCode::Space, ButtonKind::Gold), CardButton::new(if self.mode == Mode::Daily { "RANDOM TRACK" } else { "DAILY TRACK" }, KeyCode::KeyM, ButtonKind::Blue)],
        });
        host.fx(if record { "star_sound" } else { "bonk" }, host.sim.mario.pos);
    }
}

impl EndlessRunnerExperiment {
    fn close_intro(&mut self) {
        self.intro = false;
        self.ticks = 0;
    }
}

impl Experiment for EndlessRunnerExperiment {
    fn id(&self) -> ExperimentId {
        ExperimentId::Runner
    }
    fn replaces_course(&self) -> bool {
        true
    }

    fn enter(&mut self, host: &mut Host) {
        host.hud.clear();
        self.intro = true;
        host.set_clear(Color::srgb(SKY[0][0], SKY[0][1], SKY[0][2]));
        let (c, start, end) = THEME_FOG[0];
        host.cam.fog = Some((Color::srgb(c[0], c[1], c[2]), start, end));
        self.world = Some(RunWorld::spawn(host));
        self.fx = Some(RunFx::spawn(host));
        host.commands.queue(runner_touch::install);
        if let Some(meta) = init_clips(host) {
            let spawn = host.sim.course.spawn.clone();
            let mut ghost = CrowdMario::new(host.course_world(), spawn, Some(meta.as_slice()));
            ghost.entity = Some(spawn_body(host.commands, host.assets, CrowdLook { cap: 0x4f9bff, overalls: Some(0xe6f1ff) }));
            host.commands.entity(ghost.entity.unwrap()).insert(Visibility::Hidden);
            self.ghost = Some(ghost);
        }
        self.start_run(host);
    }

    fn exit(&mut self, host: &mut Host) {
        for index in self.built.keys().copied().collect::<Vec<_>>() {
            self.retire(host, index);
        }
        host.restore_mario_world();
        host.sim.mario.reset_to_spawn();
        host.cam.pose = None;
        host.cam.fog = None;
        self.ghost = None;
        self.world = None;
        self.fx = None;
        host.hud.clear();
        host.commands.queue(runner_touch::uninstall);
    }

    fn keydown(&mut self, host: &mut Host, key: KeyCode) -> bool {
        if self.state == RunState::Running && !self.auto {
            use runner_touch::Gesture;
            let gesture = match key {
                KeyCode::ArrowLeft => Some(Gesture::Left),
                KeyCode::ArrowRight => Some(Gesture::Right),
                KeyCode::ArrowDown => Some(Gesture::Down),
                KeyCode::ArrowUp => Some(Gesture::Up),
                _ => None,
            };
            if let Some(g) = gesture {
                self.swipe.gesture(g);
                return true;
            }
        }
        if key == KeyCode::KeyM {
            self.mode = if self.mode == Mode::Daily { Mode::Random } else { Mode::Daily };
            self.seed = if self.mode == Mode::Daily { daily_seed() } else { 1.0 + (jumpman_sim::math::random() * 99999.0).floor() };
            self.start_run(host);
            return true;
        }
        if self.intro && matches!(key, KeyCode::Space | KeyCode::Enter) {
            self.close_intro();
            return true;
        }
        if self.state == RunState::Over && matches!(key, KeyCode::Space | KeyCode::Enter | KeyCode::KeyR) {
            if self.mode == Mode::Random {
                self.seed = 1.0 + (jumpman_sim::math::random() * 99999.0).floor();
            }
            self.start_run(host);
            return true;
        }
        false
    }

    fn before_step(&mut self, host: &mut Host, controller: &ControllerSnapshot) -> StepOverride {
        // Swipes since the last step: only a run in progress uses them (the cards have their own buttons).
        let gestures = runner_touch::drain();
        // Intro card: A (touch / gamepad) starts; the autopilot starts after a beat.
        if self.intro {
            self.intro_t += 1.0 / 30.0;
            if controller.button_pressed & A_BUTTON != 0 || (self.auto && self.intro_t > 2.0) {
                self.close_intro();
            }
            return StepOverride { controller: Some(ControllerSnapshot::default()), camera_yaw: Some(0xc000) };
        }
        // Result screen: the A button (touch / gamepad have no Space key) starts the next run.
        if self.state == RunState::Over {
            self.over_ticks += 1;
            if self.over_ticks > RETRY_LOCK && controller.button_pressed & A_BUTTON != 0 {
                if self.mode == Mode::Random {
                    self.seed = 1.0 + (jumpman_sim::math::random() * 99999.0).floor();
                }
                self.start_run(host);
            }
        }
        if self.track.is_none() || self.state != RunState::Running {
            self.swipe = SwipeDriver::default();
            return StepOverride { controller: Some(ControllerSnapshot::default()), camera_yaw: Some(0xc000) };
        }
        if self.auto && self.auto_die.is_some_and(|d| self.run_ticks as f64 / 30. > d) {
            let c = ControllerSnapshot { stick_x: 64., ..default() };
            return StepOverride { controller: Some(run_ahead(&c)), camera_yaw: Some(0xc000) };
        }
        if self.auto {
            Self::autopilot(&mut self.swipe, &host.sim.mario, self.built.values().flat_map(|b| &b.segment.blocks));
        } else if runner_touch::swipes_on() {
            for g in gestures { self.swipe.gesture(g); }
        } else {
            self.swipe.controller(controller);
        }
        let c = self.swipe.apply(&mut host.sim.mario);
        StepOverride { controller: Some(run_ahead(&c)), camera_yaw: Some(0xc000) }
    }

    fn after_step(&mut self, host: &mut Host) {
        if self.track.is_none() {
            return;
        }
        if self.intro {
            self.ticks = 0;
            return;
        }
        self.ticks += 1;
        if self.state == RunState::Ready && self.ticks >= countdown_for(self.runs) {
            self.state = RunState::Running;
            host.fx("star_sound", host.sim.mario.pos);
        } else if self.state == RunState::Ready && self.runs <= 1 && self.ticks % 15 == 0 {
            host.fx("bonk", host.sim.mario.pos);
        }
        if self.state == RunState::Over {
            return;
        }
        if self.state == RunState::Running {
            self.run_ticks += 1;
            self.carry(host);
            self.step_obstacles(host);
            self.step_hazards(host);
            self.recording.push(record_frame(&host.sim.mario));
        }
        // Dust: a puff on every landing, a little kicked up by the running feet.
        let (air, feet, fv) = (host.sim.mario.action & ACT_FLAG_AIR != 0, host.sim.mario.pos, host.sim.mario.forward_vel);
        if self.state == RunState::Running && !air {
            if self.was_air {
                host.particles.dust(feet, 10);
            }
            self.stride += 1;
            if host.sim.mario.action == ACT_CROUCH_SLIDE && self.stride >= 2 {
                self.stride = 0;
                host.particles.dust([feet[0] - 35., feet[1] + 4., feet[2]], 3);
            } else if self.stride >= 9 && fv > 20.0 {
                self.stride = 0;
                host.particles.dust([feet[0] - 40.0, feet[1] + 4.0, feet[2]], 1);
            }
        }
        self.was_air = air;
        let m = &host.sim.mario;
        if m.action & ACT_FLAG_AIR == 0 && m.floor.is_some() && m.floor_height >= self.last_top - 2500.0 {
            self.last_top = m.floor_height;
        }
        if m.pos[1] < self.last_top - FALL_OUT {
            if self.god {
                // Test hook: back onto the next floor ahead instead of ending the run (screenshots of every section).
                let x = m.pos[0];
                let next = self.built.values().flat_map(|b| b.segment.blocks.iter()).filter(|b| matches!(b.kind, BlockKind::Floor | BlockKind::Bridge) && b.x1 > x + 300.0).min_by(|a, b| a.x0.total_cmp(&b.x0)).cloned();
                if let Some(b) = next {
                    let at = [b.x0.max(x) + 100.0, b.top, b.z];
                    self.last_top = b.top;
                    host.place_mario(at, Some(0x4000 as f64));
                    return;
                }
            }
            self.game_over(host);
            return;
        }
        let pos = host.sim.mario.pos;
        self.distance = self.distance.max((pos[0] - ORIGIN_X) / 100.0);
        self.announce_progress(host);
        self.stream(host, pos[0]);
        let mut taken = 0;
        for built in self.built.values_mut() {
            for coin in &mut built.coins {
                if coin.taken || (coin.pos[0] - pos[0]).abs() > 200.0 {
                    continue;
                }
                let d = ((coin.pos[0] - pos[0]).powi(2) + (coin.pos[1] - (pos[1] + 70.0)).powi(2) + (coin.pos[2] - pos[2]).powi(2)).sqrt();
                if d < 130.0 {
                    coin.taken = true;
                    host.commands.entity(coin.entity).despawn();
                    host.fx("coin", coin.pos);
                    host.particles.sparks(coin.pos, 9);
                    taken += 1;
                }
            }
        }
        if taken > 0 {
            self.coins += taken;
            host.add_coins(taken);
            for _ in 0..taken {
                if self.chain.collect() {
                    let m = self.chain.mult();
                    self.show_banner(&format!("x{m}!"), 0.9);
                    host.fx(if m >= 4 { "star_sound" } else { "coin_bounce" }, pos);
                }
            }
        }
        self.check_missions(host);
        let theme = self.built.values().find(|b| pos[0] >= b.segment.start && pos[0] < b.segment.end).map_or(0, |b| b.segment.theme) as i32;
        if theme != self.theme {
            if self.theme >= 0 {
                self.show_banner(&THEMES[theme as usize].0.to_uppercase(), 2.0);
            }
            self.theme = theme;
        }
    }

    fn frame(&mut self, host: &mut Host, dt: f64) {
        if self.track.is_none() {
            return;
        }
        self.t += dt;
        let render = DVec3::from(host.render_pos());
        // A low chase camera, a little behind, that leans into the run and lags a little on height.
        let base = if self.state == RunState::Running {
            self.last_top + (render.y - self.last_top).clamp(-200., 360.) * 0.24
        } else { render.y };
        let desired = DVec3::new(render.x - 910.0, base + 490.0, render.z * 0.35);
        if self.cam_pos == DVec3::ZERO || (self.state != RunState::Over && self.cam_pos.distance(desired) > 3000.0) {
            self.cam_pos = desired;
            self.cam_look = DVec3::new(render.x + 760.0, base + 90.0, render.z * 0.32);
        }
        let k = 1.0 - (-dt * 6.0).exp();
        if self.state == RunState::Over {
            // The run is over: stop chasing the falling Mario and drift back up over the track he fell from
            // (following him down ended with the camera under the platforms, staring at their undersides).
            let rise = 1.0 - (-dt * 2.5).exp();
            self.cam_pos.y += (self.last_top + 520.0 - self.cam_pos.y) * rise;
            let look = DVec3::new(self.cam_pos.x + 1680.0, self.last_top + 80.0, self.cam_look.z);
            self.cam_look = self.cam_look.lerp(look, rise);
        } else {
            self.cam_pos.x = desired.x;
            self.cam_pos.y += (desired.y - self.cam_pos.y) * k * 0.6;
            self.cam_pos.z += (desired.z - self.cam_pos.z) * k;
            self.cam_look = self.cam_look.lerp(DVec3::new(render.x + 760.0, base + 90.0, render.z * 0.32), k);
        }
        // The view widens as the run speeds up, banks a touch into a sidestep, and sways with the stride.
        let running = self.state == RunState::Running && !self.intro;
        let speed = if running { speed_at(self.distance) } else { 1.0 };
        self.fov += (speed_fov(speed) - self.fov) * (1.0 - (-dt * 2.0).exp());
        let lateral = if dt > 0.0 { (render.z - self.last_z) / dt } else { 0.0 };
        self.last_z = render.z;
        let bank = if running { (lateral / 1200.0).clamp(-1.0, 1.0) * 0.045 } else { 0.0 };
        self.roll += (bank - self.roll) * (1.0 - (-dt * 4.0).exp());
        let on_ground = host.sim.mario.action & ACT_FLAG_AIR == 0;
        let sway = if running && on_ground { DVec3::new(0.0, (self.t * 9.0).sin().abs() * 7.0, (self.t * 2.3).sin() * 10.0) } else { DVec3::ZERO };
        let up = DVec3::new(0.0, 1.0, self.roll).normalize();
        host.cam.pose = Some(CamPose { eye: self.cam_pos + sway, look: self.cam_look, up, fov: self.fov, near: 5.0, far: 80000.0 });
        let t = self.theme.max(0) as usize;
        let target = SKY[t];
        let f = (dt * 0.8).min(1.0) as f32;
        for i in 0..3 {
            self.sky[i] += (target[i] - self.sky[i]) * f;
        }
        host.set_clear(Color::srgb(self.sky[0], self.sky[1], self.sky[2]));
        let (a, b, c) = SKY_STOPS[t];
        let mut palette = *host.palette;
        palette.lerp_to(&crate::fx::sky::SkyPalette::from_hex(a, b, c).with_clouds(0.6), f);
        host.set_sky(palette);
        let eye = self.cam_pos;
        if let Some(world) = self.world.as_mut() {
            world.update(host, eye, t, dt);
        }
        if let Some(fx) = self.fx.as_mut() {
            let near = render.x - 200.0..render.x + 3200.0;
            let coins: Vec<[f64; 3]> = self.built.values().flat_map(|b| b.coins.iter()).filter(|c| !c.taken && near.contains(&c.pos[0])).map(|c| c.pos).collect();
            fx.update(host, eye, t, self.last_top, speed, running, dt, &coins);
        }
        // The coins pulse.
        if let Some(h) = self.coin_mat.clone() {
            if let Some(mut m) = host.materials.get_mut(&h) {
                let k = 1.0 + 0.7 * (self.t as f32 * 5.0).sin();
                m.emissive = LinearRgba::rgb(0.5 * k, 0.33 * k, 0.02 * k);
            }
        }
        if let Some((c, _, _)) = host.cam.fog.as_mut() {
            let target = THEME_FOG[t].0;
            let cur = c.to_srgba();
            *c = Color::srgb(cur.red + (target[0] - cur.red) * f, cur.green + (target[1] - cur.green) * f, cur.blue + (target[2] - cur.blue) * f);
        }
        for (e, pos, rot, rate) in &self.spinners {
            if (pos[0] - render.x).abs() < AHEAD + 2000.0 {
                let q = Quat::from_euler(EulerRot::XYZ, rot.x, rot.y + self.t as f32 * rate, 0.0);
                host.commands.entity(*e).insert(Transform::from_translation(to_bevy(*pos)).with_rotation(q));
            }
        }
        self.show_ghost(host, dt);
        let spin = Quat::from_rotation_y(self.t as f32 * 4.0) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let ahead = render.x - 1500.0..render.x + AHEAD;
        for built in self.built.values() {
            for coin in built.coins.iter().filter(|c| !c.taken && ahead.contains(&c.pos[0])) {
                // A coin Mario has passed is gone for good: hidden, so the chase camera never flies through it.
                let missed = coin.pos[0] < render.x - 150.0;
                host.commands.entity(coin.entity).insert((Transform::from_translation(to_bevy(coin.pos)).with_rotation(spin), if missed { Visibility::Hidden } else { Visibility::Inherited }));
            }
        }
        self.publish(host);
    }

    fn debug(&self) -> String {
        let mut kinds: Vec<_> = self.built.iter().map(|(i, b)| (*i, b.segment.kind)).collect();
        kinds.sort();
        format!("seed={} state={:?} distance={:.0} coins={} runs={} hits={} lane={} built={:?} theme={}", self.seed, self.state, self.distance, self.coins, self.runs, self.hits, self.swipe.lane + 1, kinds, self.theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_intro_names_the_chosen_hero() {
        use crate::characters::{smash::Fighter, Character};
        assert!(intro_goal(Character::Smash(Fighter::Luigi).hero_name(), false).starts_with("Luigi runs automatically"));
        assert!(intro_goal("Mario", true).contains("tap to jump, swipe down to slide"));
        assert!(!intro_goal("Mario", false).contains("swipe"), "keyboard and pad players read no swipe help");
        assert_eq!(Character::Mario.hero_name(), "Mario");
        assert_eq!(Character::Smash(Fighter::Mario).hero_name(), "Mario");
        assert_eq!(Character::YoungLink.hero_name(), "Link");
        assert_eq!(Character::Smash(Fighter::Purin).hero_name(), "Jigglypuff");
    }

    #[test]
    fn daily_seed_is_the_calendar_date() {
        assert_eq!(daily_seed_from_days(0), 19700101.0);
        assert_eq!(daily_seed_from_days(19723), 20240101.0);
        assert_eq!(daily_seed_from_days(20058), 20241201.0);
        // Leap day.
        assert_eq!(daily_seed_from_days(19782), 20240229.0);
    }
}

/// The runner's controller: always full speed ahead (stick up), `c.stick_x` steering at most 0.55 of the way to the side,
/// the buttons as they are. Camera yaw 0xC000: stick-up runs toward +X, stick-right toward +Z.
pub fn run_ahead(c: &ControllerSnapshot) -> ControllerSnapshot {
    let limit = 0.55;
    let steer = (c.stick_x / 64.0).clamp(-1.0, 1.0) * limit;
    let x = steer * 64.0;
    let y = (64.0f64 * 64.0 - x * x).max(0.0).sqrt();
    let mut out = c.clone();
    out.stick_x = x;
    out.stick_y = y;
    out.stick_mag = 64.0;
    out
}

/// The track's speed-up: this tick's extra step along Mario's facing (his ground or air speed times `speed - 1`), kept
/// out of walls. Mario's own physics stays SM64's; the world just slides by faster.
pub fn carry_offset(m: &jumpman_sim::mario_runtime::MarioRuntime, speed: f64) -> Option<[f64; 3]> {
    if m.forward_vel <= 0.0 || speed <= 1.0 || m.action & ACT_FLAG_INTANGIBLE != 0 {
        return None;
    }
    let extra = m.forward_vel * (speed - 1.0);
    let yaw = m.face_angle[1];
    let (dx, dz) = (jumpman_sim::math::sins(yaw) * extra, jumpman_sim::math::coss(yaw) * extra);
    let mut q = [m.pos[0] + dx, m.pos[1], m.pos[2] + dz];
    for off in [30.0, 60.0, 150.0] {
        m.world.f32_find_wall_collision(&mut q, off, 50.0);
    }
    Some([q[0] - m.pos[0], 0.0, q[2] - m.pos[2]])
}

#[cfg(test)]
mod run_tests {
    use super::*;
    use crate::experiments::god::test_bot::Bot;
    use jumpman_sim::collision::CollisionWorld;
    use jumpman_sim::mario_runtime::{MarioRuntime, SpawnPoint};

    #[test]
    fn scoring_counts_whole_metres_and_records() {
        assert_eq!(score_run(412.9, 400.0), (412.0, true));
        assert_eq!(score_run(412.9, 412.0), (412.0, false));
        assert_eq!(score_run(0.0, 0.0), (0.0, false));
    }

    /// Death to running again in under 2 s (`MINIGAMES_RESEARCH.md` section 7, checklist 1): the fall is called 800 units
    /// under the track (about 0.55 s of SM64 free fall from a running jump's top), A works after 8 ticks and a retry's
    /// countdown is 12 ticks, so fall + lock + countdown stays under 1.4 s; and the first obstacle comes within 3 s of GO.
    #[test]
    fn a_retry_is_quick_and_the_first_obstacle_comes_soon() {
        // Free fall at SM64's gravity (4 units/tick², capped at 75 units/tick) from a jump's top down FALL_OUT units.
        let (mut y, mut v, mut ticks) = (0.0f64, 0.0f64, 0u32);
        while y > -FALL_OUT {
            v = (v - 4.0).max(-75.0);
            y += v;
            ticks += 1;
        }
        let total = ticks + RETRY_LOCK + countdown_for(2);
        assert!(total < 2 * 30, "death to running again takes {total} ticks");
        assert_eq!(countdown_for(1), COUNTDOWN, "the first run of a visit keeps its READY beat");
        // Measure the first actual obstacle, including the run-up inside its segment.
        let mut firsts = vec![];
        for seed in 1..=60 {
            let mut track = RunnerTrack::new(seed as f64, ORIGIN_X, ORIGIN_TOP);
            let first = track.segment(1).blocks.iter().find(|b| b.kind == BlockKind::Pillar).unwrap().x0 - ORIGIN_X;
            firsts.push(first);
        }
        firsts.sort_by(f64::total_cmp);
        // Mario's running speed on the track is about 32 units a tick (960 a second).
        let median_secs = firsts[firsts.len() / 2] / 960.0;
        eprintln!("first obstacle after GO: median {median_secs:.1}s, worst {:.1}s", firsts[firsts.len() - 1] / 960.0);
        assert!(median_secs <= 3.0, "the first obstacle comes {median_secs:.1}s after GO");
    }

    /// Exercise the same fixed-step driver as play through all themes, including the speed cap.
    /// Static obstacles must clear without a hit. Moving boulders are tested separately.
    #[test]
    fn a_scripted_player_runs_generated_tracks() {
        for seed in (1..=24).map(f64::from).chain([20240101.0]) {
            let mut track = RunnerTrack::new(seed, ORIGIN_X, ORIGIN_TOP);
            let segments: Vec<Segment> = (0..46).map(|i| track.segment(i).clone()).collect();
            let mut world = CollisionWorld::new(1024.0, 1e9);
            let mut faces = vec![];
            for seg in &segments {
                for b in seg.blocks.iter().filter(|b| matches!(b.kind, BlockKind::Floor | BlockKind::Bridge)) {
                    let center = [(b.x0 + b.x1) / 2.0, b.top - b.height / 2.0, b.z];
                    add_box_collision(&mut world, center, [b.x1 - b.x0, b.height, b.width], 0.0, &mut faces, &SurfaceOptions::default());
                }
                // The catch floor `build` lays far below each segment, so a fall is a fall and not "out of bounds".
                let y = seg.blocks.iter().map(|b| b.top).fold(f64::INFINITY, f64::min) - 3500.0;
                add_face(&mut world, &[[seg.start - 3000.0, y, -6000.0], [seg.end + 3000.0, y, -6000.0], [seg.end + 3000.0, y, 6000.0], [seg.start - 3000.0, y, 6000.0]], [0.0, 1.0, 0.0], &mut faces, &SurfaceOptions::default());
            }
            world.finalize();
            let world = Arc::new(world);
            let mut m = MarioRuntime::new(world.clone(), jumpman_sim::mario_runtime::SpawnPoint { action: None, pos: [ORIGIN_X, ORIGIN_TOP, 0.0], face_yaw: 0x4000 as f64 }, -1e9);
            let mut driver = SwipeDriver::default();
            let end = segments.last().unwrap().start;
            let mut last_top = ORIGIN_TOP;
            let mut result = Err("ran out of time");
            for tick in 0..30 * 400 {
                let [x, y, _] = m.pos;
                if m.action & ACT_FLAG_AIR == 0 && m.floor.is_some() {
                    last_top = m.floor_height;
                }
                if y < last_top - FALL_OUT {
                    result = Err("fell");
                    break;
                }
                if x > end {
                    result = Ok(tick);
                    break;
                }
                EndlessRunnerExperiment::autopilot(&mut driver, &m, segments.iter().flat_map(|s| &s.blocks));
                let c = driver.apply(&mut m);
                m.step(&run_ahead(&c), 0xc000 as f64, false, false);
                // The game's speed-up, as `carry` applies it.
                if let Some(d) = carry_offset(&m, speed_at((m.pos[0] - ORIGIN_X) / 100.0)) {
                    m.pos[0] += d[0];
                    m.pos[2] += d[2];
                }
                for b in segments.iter().flat_map(|s| &s.blocks).filter(|b| matches!(b.kind, BlockKind::Gate | BlockKind::Hurdle | BlockKind::Pillar)) {
                    assert!(!hits_obstacle(b, m.pos, m.action == ACT_CROUCH_SLIDE), "seed {seed} at {:?}, hit {b:?}", m.pos);
                }
            }
            let near: Vec<String> = segments.iter().flat_map(|s| s.blocks.iter()).filter(|b| (b.x0 - m.pos[0]).abs() < 1500.0 || (b.x1 - m.pos[0]).abs() < 1500.0).map(|b| format!("{:?} x {:.0}..{:.0} z {:.0}±{:.0} top {:.0}", b.kind, b.x0, b.x1, b.z, b.width / 2.0, b.top)).collect();
            let tick = result.unwrap_or_else(|e| panic!("seed {seed}: {e}; at {:?} act {:x} v {}\n{}", m.pos, m.action, m.forward_vel, near.join("\n")));
            eprintln!("seed {seed}: {:.0} m in {:.1}s", (end - ORIGIN_X) / 100.0, tick as f64 / 30.0);
        }
    }

    /// The boulders are solid (`boulder_push`): Mario running at a boulder on real SM64 physics, and a boulder sweeping
    /// across the track into a Mario standing on it, never overlap him (also while the hit's invincibility runs, which is
    /// when he used to pass through), and the touch still knocks him back.
    #[test]
    fn boulders_are_solid_both_ways() {
        let mut world = CollisionWorld::new(1024.0, 1e9);
        let mut faces = vec![];
        add_box_collision(&mut world, [ORIGIN_X + 2000.0, ORIGIN_TOP - 130.0, 0.0], [8000.0, 260.0, 3000.0], 0.0, &mut faces, &SurfaceOptions::default());
        world.finalize();
        let world = Arc::new(world);
        let (r, top) = (150.0, ORIGIN_TOP);
        let overlap = |m: &MarioRuntime, c: [f64; 3]| boulder_push(m.pos, c, r).map_or(0.0, |d| d[0].hypot(d[1]));
        // Mario runs into a boulder parked on the track.
        let mut m = MarioRuntime::new(world.clone(), SpawnPoint { action: None, pos: [ORIGIN_X, top, 0.0], face_yaw: 0x4000 as f64 }, -1e9);
        let mut bot = Bot::default();
        let c = [ORIGIN_X + 900.0, top + r, 0.0];
        let mut hits = 0;
        for t in 0..240 {
            let heading = Bot::heading_to(&m, c);
            bot.step(&mut m, heading, false);
            let (dx, dy, dz) = (m.pos[0] - c[0], m.pos[1] + 80.0 - c[1], m.pos[2] - c[2]);
            if (dx * dx + dy * dy + dz * dz).sqrt() < r + 60.0 && m.take_damage(1.0, Some([c[0] - 200.0, c[1], c[2]])) {
                m.hurt_counter = 0.0;
                hits += 1;
            }
            if let Some(d) = boulder_push(m.pos, c, r) {
                m.pos[0] += d[0];
                m.pos[2] += d[1];
            }
            assert!(overlap(&m, c) < 0.5, "tick {t}: Mario inside the parked boulder");
        }
        assert!(hits >= 1, "the touch still knocks Mario back");
        assert!(m.pos[0] < c[0], "Mario never got past the boulder by running through it");
        // A boulder sweeps across the track through Mario standing still.
        let mut m = MarioRuntime::new(world.clone(), SpawnPoint { action: None, pos: [ORIGIN_X + 300.0, top, 0.0], face_yaw: 0x4000 as f64 }, -1e9);
        let (sweep, period) = (390.0, 90.0);
        for t in 0..360 {
            m.step(&ControllerSnapshot::default(), 0.0, false, false);
            let z = (t as f64 / period * std::f64::consts::TAU).sin() * sweep;
            let c = [ORIGIN_X + 300.0, top + r, z];
            if let Some(d) = boulder_push(m.pos, c, r) {
                m.pos[0] += d[0];
                m.pos[2] += d[1];
            }
            assert!(overlap(&m, c) < 0.5, "tick {t}: the sweeping boulder overlaps Mario");
        }
    }

    /// A real Mario on a long, wide floor driven the way `before_step` drives him on a touch screen: the swipe driver's
    /// controller through `run_ahead`, plus the track's speed-up.
    fn swipe_run(ticks: u32, d: &mut SwipeDriver, m: &mut MarioRuntime, mut each: impl FnMut(u32, &MarioRuntime, &mut SwipeDriver)) {
        for t in 0..ticks {
            each(t, m, d);
            let c = d.apply(m);
            m.step(&run_ahead(&c), 0xc000 as f64, false, false);
            if let Some(off) = carry_offset(m, speed_at((m.pos[0] - ORIGIN_X) / 100.0)) {
                m.pos[0] += off[0];
                m.pos[2] += off[2];
            }
        }
    }

    fn swipe_floor() -> MarioRuntime {
        let mut world = CollisionWorld::new(1024.0, 1e9);
        let mut faces = vec![];
        add_box_collision(&mut world, [ORIGIN_X + 30000.0, ORIGIN_TOP - 130.0, 0.0], [62000.0, 260.0, 3000.0], 0.0, &mut faces, &SurfaceOptions::default());
        world.finalize();
        MarioRuntime::new(Arc::new(world), SpawnPoint { action: None, pos: [ORIGIN_X, ORIGIN_TOP, 0.0], face_yaw: 0x4000 as f64 }, -1e9)
    }

    /// Swipe right / left: Mario moves one lane over quickly and then holds it without weaving.
    #[test]
    fn a_lane_swipe_moves_mario_one_lane_over_and_he_stays_there() {
        use runner_touch::Gesture;
        let mut m = swipe_floor();
        let mut d = SwipeDriver::default();
        swipe_run(40, &mut d, &mut m, |_, _, _| {});
        assert!(m.pos[2].abs() < 20.0, "runs straight down the middle lane, z {}", m.pos[2]);
        for (g, lane) in [(Gesture::Right, 2), (Gesture::Left, 1), (Gesture::Left, 0)] {
            d.gesture(g);
            let target = LANES[lane];
            let mut reached = None;
            let mut worst: f64 = 0.0;
            swipe_run(75, &mut d, &mut m, |t, m, _| {
                if reached.is_none() && (m.pos[2] - target).abs() < 40.0 {
                    reached = Some(t);
                }
                if reached.is_some() {
                    worst = worst.max((m.pos[2] - target).abs());
                }
            });
            let reached = reached.unwrap_or_else(|| panic!("{g:?}: never reached lane z {target}, at {}", m.pos[2]));
            eprintln!("{g:?}: lane {target} in {reached} ticks, then within {worst:.0}");
            assert!(reached <= 6, "{g:?}: {reached} ticks to change lane (under half a second)");
            assert!(worst < 1.0, "{g:?}: weaves {worst:.0} units off the lane");
        }
    }

    #[test]
    fn edge_grace_expires_and_a_jump_cannot_arm_a_second_one() {
        use runner_touch::Gesture;
        for delay in [0, 2, 3] {
            let mut m = swipe_floor();
            let mut d = SwipeDriver::default();
            swipe_run(45, &mut d, &mut m, |_, _, _| {});
            m.set_action(ACT_FREEFALL, 0.);
            for _ in 0..delay { d.apply(&mut m); }
            d.gesture(Gesture::Tap);
            d.apply(&mut m);
            assert_eq!(m.action == ACT_JUMP, delay < 3);
            m.set_action(ACT_FREEFALL, 0.);
            d.gesture(Gesture::Tap);
            d.apply(&mut m);
            assert_eq!(m.action, ACT_FREEFALL);
        }
    }

    #[test]
    fn a_tap_just_before_landing_jumps_once_on_touchdown() {
        use runner_touch::Gesture;
        let mut m = swipe_floor();
        let mut d = SwipeDriver::default();
        swipe_run(45, &mut d, &mut m, |_, _, _| {});
        d.gesture(Gesture::Tap);
        let mut buffered = false;
        let mut takeoffs = 0;
        swipe_run(70, &mut d, &mut m, |_, m, d| {
            if !buffered && m.vel[1] < -20. && m.pos[1] < ORIGIN_TOP + 80. {
                d.gesture(Gesture::Tap);
                buffered = true;
            }
            if m.action == ACT_JUMP && m.pos[1] < ORIGIN_TOP + 70. && m.vel[1] > 0. { takeoffs += 1; }
        });
        assert!(buffered);
        assert_eq!(takeoffs, 2);
    }

    #[test]
    fn a_gate_distinguishes_a_slide_from_a_jump_and_a_miss() {
        let mut track = RunnerTrack::new(3., ORIGIN_X, ORIGIN_TOP);
        let gate = track.segment(3).blocks.iter().find(|b| b.kind == BlockKind::Gate).unwrap();
        for z in LANES {
            let feet = [gate.x0, ORIGIN_TOP, z];
            assert!(hits_obstacle(gate, feet, false));
            assert!(!hits_obstacle(gate, feet, true));
            assert!(hits_obstacle(gate, [gate.x0, ORIGIN_TOP + 325., z], false));
        }
    }

    #[test]
    fn midair_lane_change_then_fast_drop_and_slide() {
        use runner_touch::Gesture;
        let mut m = swipe_floor();
        let mut d = SwipeDriver::default();
        swipe_run(45, &mut d, &mut m, |_, _, _| {});
        d.gesture(Gesture::Tap);
        swipe_run(4, &mut d, &mut m, |_, _, _| {});
        d.gesture(Gesture::Right);
        swipe_run(6, &mut d, &mut m, |_, _, _| {});
        assert!((m.pos[2] - 300.).abs() < 1.);
        assert!(m.pos[1] > ORIGIN_TOP + 200.);
        d.gesture(Gesture::Down);
        swipe_run(9, &mut d, &mut m, |_, _, _| {});
        assert_eq!(m.action, ACT_CROUCH_SLIDE);
        d.gesture(Gesture::Left);
        swipe_run(6, &mut d, &mut m, |_, _, _| {});
        assert!(m.pos[2].abs() < 1.);
        assert_eq!(m.action, ACT_CROUCH_SLIDE);
    }

    #[test]
    fn a_tap_is_a_full_jump_and_down_is_a_grounded_slide() {
        use runner_touch::Gesture;
        let jump = |gestures: &[(u32, Gesture)]| {
            let mut m = swipe_floor();
            let mut d = SwipeDriver::default();
            swipe_run(30, &mut d, &mut m, |_, _, _| {});
            let (y0, mut top, mut actions) = (m.pos[1], m.pos[1], vec![]);
            swipe_run(40, &mut d, &mut m, |t, m, d| {
                for (at, g) in gestures {
                    if *at == t {
                        d.gesture(*g);
                    }
                }
                top = top.max(m.pos[1]);
                if actions.last() != Some(&m.action) {
                    actions.push(m.action);
                }
            });
            (top - y0, actions)
        };
        let (tap, acts) = jump(&[(0, Gesture::Tap)]);
        assert!(acts.contains(&ACT_JUMP), "a tap jumps: {acts:x?}");
        let (up, _) = jump(&[(0, Gesture::Up)]);
        assert!(tap > 300. && (tap - up).abs() < 1.);
        let (height, acts) = jump(&[(0, Gesture::Down)]);
        assert_eq!(height, 0.);
        assert!(acts.contains(&ACT_CROUCH_SLIDE));
        assert_eq!(acts.last(), Some(&ACT_WALKING));
        let (_, acts) = jump(&[(0, Gesture::Down), (6, Gesture::Tap)]);
        assert!(acts.contains(&ACT_JUMP));
        assert!(!acts.contains(&ACT_LONG_JUMP));
    }
}
