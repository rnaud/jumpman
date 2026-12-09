//! Mario Across Dimensions (`dimensions.ts`): the same course and physics, seen and played as
//! 3D, a side-scrolling cross-section, a top-down map or a 2.5D path that follows the
//! mountain route.
//!
//! The renderer clipping plane slices away geometry between the camera and the lane (side and
//! path views) or above Mario's head (top-down) via `CameraOverride::clip`; the side view also
//! draws the earth-coloured cut profile along the lane. Camera math, lane locking, rail
//! projection and dolly-zoom transitions are all here.
use super::crowd_route::mario_route;
use super::rail_path::{RailHit, RailPath};
use super::clip::NoClip;
use super::dock::DockItem;
use super::race::{at_finish, format_time};
use super::{CamPose, Experiment, ExperimentId, Host, StepOverride};
use crate::render::SCALE;
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;
use jumpman_sim::behaviors::koopa_the_quick::KOOPA_RACE_ROUTE;
use jumpman_sim::mario_runtime::MovementMode;
use jumpman_sim::math::{angle_to_radians, atan2s, coss, sins, to_s16};
use jumpman_sim::state::ControllerSnapshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DimensionMode {
    ThreeD,
    Side,
    Top,
    Path,
}

impl DimensionMode {
    fn label(self) -> &'static str {
        match self {
            Self::ThreeD => "3D",
            Self::Side => "2D side",
            Self::Top => "Top-down",
            Self::Path => "2.5D path",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::ThreeD => "3d",
            Self::Side => "side",
            Self::Top => "top",
            Self::Path => "path",
        }
    }
}

/// 2.5D: a side-on perspective camera that swings with the path (Klonoa, Pandemonium).
const PATH_FOV: f64 = 40.0;
const PATH_DISTANCE: f64 = 1250.0;
const PATH_HEIGHT: f64 = 260.0;
/// Near-orthographic lenses: a narrow FOV from far away flattens perspective.
const FLAT_FOV: f64 = 7.0;
const SIDE_VIEW_HEIGHT: f64 = 1500.0;
const TOP_VIEW_HEIGHT: f64 = 2600.0;
/// Seconds of camera blend on a dimension switch (the checklist asks for under half a second; the physics never pauses).
const TRANSITION: f64 = 0.45;
const BASE_FOV: f64 = 50.0;
const LANE_MARGIN: f64 = 70.0;
const PROFILE_COLUMNS: usize = 160;

fn smooth_step(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// Visible height of a camera at `distance` with vertical FOV in degrees.
pub fn view_height(distance: f64, fov: f64) -> f64 {
    2.0 * distance * (fov.to_radians() / 2.0).tan()
}
pub fn distance_for_height(height: f64, fov: f64) -> f64 {
    height / (2.0 * (fov.to_radians() / 2.0).tan())
}

/// Lane direction for a side view: the camera's screen-right, snapped to 45 degrees.
pub fn lane_yaw_from_camera(camera_forward_yaw: f64) -> f64 {
    to_s16(jumpman_sim::math::js_round(to_s16(camera_forward_yaw - 0x4000 as f64) as f64 / 0x2000 as f64) * 0x2000 as f64) as f64
}

/// Keep a Mario on a side-on lane through `origin` running along `yaw`: any drift across it (wall pushes, knockbacks)
/// is removed, from his position and his speed. (Sunstone Shindig's Flat Out holds its four Marios the same way.)
pub fn hold_on_lane(m: &mut jumpman_sim::mario_runtime::MarioRuntime, origin: [f64; 3], yaw: f64) {
    let (lx, lz) = (sins(yaw), coss(yaw));
    let (ox, oz) = (m.pos[0] - origin[0], m.pos[2] - origin[2]);
    let along = ox * lx + oz * lz;
    m.pos[0] = origin[0] + lx * along;
    m.pos[2] = origin[2] + lz * along;
    let velocity_along = m.vel[0] * lx + m.vel[2] * lz;
    m.vel[0] = lx * velocity_along;
    m.vel[2] = lz * velocity_along;
}

/// The cut face of the level for a side view: a ribbon of columns (grass edge, earth, deep earth), its positions set by
/// [`profile_positions`].
pub fn profile_mesh() -> Mesh {
    let columns = PROFILE_COLUMNS;
    let (grass, earth, deep) = ([0.25f32, 0.6, 0.2, 1.0], [0.48f32, 0.29, 0.15, 1.0], [0.18f32, 0.1, 0.055, 1.0]);
    let mut colors = Vec::with_capacity(columns * 3);
    for _ in 0..columns {
        colors.extend([grass, earth, deep].map(|c| [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2), 1.0]));
    }
    let mut index = Vec::new();
    for i in 0..columns as u32 - 1 {
        let (a, b) = (i * 3, (i + 1) * 3);
        index.extend([a, a + 1, b, b, a + 1, b + 1, a + 1, a + 2, b + 1, b + 1, a + 2, b + 2]);
    }
    let mut mesh = Mesh::new(bevy::render::mesh::PrimitiveTopology::TriangleList, Default::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; columns * 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(bevy::render::mesh::Indices::U32(index));
    mesh
}

/// Positions (Bevy units) of [`profile_mesh`]'s columns: the ground along the lane through `lane_point` (running along
/// `lane_yaw`), `half` each way, drawn just inside the clip plane of `normal`; heights are found near `mario_y`.
pub fn profile_positions(world: &jumpman_sim::collision::CollisionWorld, lane_point: DVec3, normal: DVec3, lane_yaw: f64, mario_y: f64, half: f64) -> Vec<[f32; 3]> {
    let along = DVec3::new(sins(lane_yaw), 0.0, coss(lane_yaw));
    // Sit just inside the kept half-space so the clip plane does not eat it.
    let cut = lane_point - normal * (LANE_MARGIN - 2.0);
    let mut last = mario_y - 400.0;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(PROFILE_COLUMNS * 3);
    for i in 0..PROFILE_COLUMNS {
        let s = -half + (i as f64 / (PROFILE_COLUMNS - 1) as f64) * half * 2.0;
        let (x, z) = (cut.x + along.x * s, cut.z + along.z * s);
        // Heights come from Mario's own lane, so the slice's top edge is the ground he runs on.
        let (lx, lz) = (lane_point.x + along.x * s, lane_point.z + along.z * s);
        let floor = world.find_floor(lx, mario_y.max(last) + 700.0, lz);
        let top = if floor.surface.is_some() { floor.height } else { last - 2000.0 };
        if floor.surface.is_some() {
            last = top;
        }
        for y in [top, top - 40.0, top.min(mario_y) - 6000.0] {
            positions.push([x as f32 * SCALE, y as f32 * SCALE, z as f32 * SCALE]);
        }
    }
    positions
}

/// The clip plane margin of a side view: the plane sits this far in front of the lane.
pub const SIDE_CLIP_MARGIN: f64 = LANE_MARGIN;

pub struct DimensionsOptions {
    pub course: Option<&'static str>,
    pub initial: DimensionMode,
    /// Force the side-scrolling axis (authored 2D levels).
    pub lane_yaw: Option<f64>,
}

impl Default for DimensionsOptions {
    fn default() -> Self {
        Self { course: Some("bob"), initial: DimensionMode::ThreeD, lane_yaw: None }
    }
}

pub struct DimensionsExperiment {
    course: Option<&'static str>,
    initial: DimensionMode,
    forced_lane: Option<f64>,
    pub mode: DimensionMode,
    lane_yaw: f64,
    lane_origin: DVec3,
    top_yaw: f64,
    from: Option<CamPose>,
    elapsed: f64,
    focus_y: f64,
    switches: u32,
    modes: Vec<DimensionMode>,
    rail: Option<RailPath>,
    rail_hit: Option<RailHit>,
    /// +1: camera on the rail's right so progress runs screen-right; -1: the other side.
    rail_side: f64,
    rail_yaw: f64,
    guide: Vec<Entity>,
    summit_announced: bool,
    /// Goal (Bob-omb Battlefield only): reach the end of the mountain route in any dimension.
    ticks: u32,
    summit_ticks: Option<u32>,
    last_pose: CamPose,
    profile: Option<(Handle<Mesh>, Entity)>,
    clip_y: f64,
    /// Best summit time (seconds) and what the last climb was worth.
    best: Option<f64>,
    verdict: String,
}

/// Summit pars (seconds) for gold / silver / bronze, measured (`hundred::bob_audit`): a scripted climb of the route from
/// the foot takes 130 s, of which about 30 s are its five warps past spots it could not jump; a clean run is about
/// 100 s (gold), the scripted bot itself makes silver.
pub const SUMMIT_PARS: [f64; 3] = [100.0, 135.0, 190.0];
const BEST_KEY: &str = "dimensions.summit.time";

impl DimensionsExperiment {
    pub fn new(options: DimensionsOptions) -> Self {
        Self {
            course: options.course,
            initial: options.initial,
            forced_lane: options.lane_yaw,
            mode: DimensionMode::ThreeD,
            lane_yaw: 0x4000 as f64,
            lane_origin: DVec3::ZERO,
            top_yaw: 0.0,
            from: None,
            elapsed: TRANSITION,
            focus_y: 0.0,
            switches: 0,
            modes: vec![DimensionMode::ThreeD, DimensionMode::Side, DimensionMode::Top],
            rail: None,
            rail_hit: None,
            rail_side: 1.0,
            rail_yaw: 0.0,
            guide: vec![],
            summit_announced: false,
            ticks: 0,
            summit_ticks: None,
            profile: None,
            clip_y: 0.0,
            best: None,
            verdict: String::new(),
            last_pose: CamPose { eye: DVec3::ZERO, look: DVec3::ZERO, up: DVec3::Y, fov: BASE_FOV, near: 5.0, far: 40000.0 },
        }
    }

    pub fn set_mode(&mut self, host: &mut Host, mode: DimensionMode) {
        if mode == self.mode {
            return;
        }
        // Transitions start from wherever the camera is right now, so a switch mid-transition stays smooth.
        self.from = Some(self.last_pose);
        self.elapsed = 0.0;
        let forward_yaw = to_s16(host.rig.yaw_s16() as f64 + 0x8000 as f64) as f64;
        match mode {
            DimensionMode::Side => {
                self.lane_yaw = self.forced_lane.unwrap_or(if self.mode == DimensionMode::Top { lane_yaw_from_camera(self.top_yaw) } else { lane_yaw_from_camera(forward_yaw) });
                self.lane_origin = DVec3::from(host.sim.mario.pos);
                host.sim.mario.side_yaw = self.lane_yaw;
                host.sim.mario.movement_mode = MovementMode::Side;
            }
            DimensionMode::Path if self.rail.is_some() => {
                self.join_rail(host);
                host.sim.mario.movement_mode = MovementMode::Side;
            }
            _ => host.sim.mario.movement_mode = MovementMode::Default,
        }
        if mode == DimensionMode::Top {
            self.top_yaw = if self.mode == DimensionMode::Side { to_s16(self.lane_yaw + 0x4000 as f64) as f64 } else { forward_yaw };
        }
        self.focus_y = host.sim.mario.pos[1] + 120.0;
        self.mode = mode;
        self.dock(host);
        self.switches += 1;
        let text = match mode {
            DimensionMode::ThreeD => "BACK TO 3D",
            DimensionMode::Side => "2D - SIDE-SCROLLING",
            DimensionMode::Path => "2.5D - FOLLOW THE PATH TO THE SUMMIT",
            DimensionMode::Top => "TOP-DOWN",
        };
        host.toast(text, 1.6);
        self.update_status(host);
    }

    /// Goal: the end of the mountain route, whichever dimension Mario is in.
    fn track_summit(&mut self, host: &mut Host) {
        let Some(rail) = self.rail.as_ref() else { return };
        if self.summit_ticks.is_some() {
            return;
        }
        self.ticks += 1;
        let pos = host.sim.mario.pos;
        let hit = rail.nearest(&pos, None, 40);
        if self.mode != DimensionMode::Path {
            self.rail_hit = Some(hit);
        }
        if at_finish(rail.total, &hit, &pos) {
            self.summit_ticks = Some(self.ticks);
            let secs = self.ticks as f64 / 30.0;
            let (before, new) = super::records::submit(BEST_KEY, secs, true);
            self.best = super::records::best(BEST_KEY);
            let medal = super::records::medal_for_time(secs, SUMMIT_PARS);
            self.verdict = format!("{}{}", medal.map_or(String::new(), |m| format!("{} - ", m.label())), super::records::verdict(before, new, format_time));
            host.toast(&format!("SUMMIT IN {}{}", format_time(secs), medal.map_or(String::new(), |m| format!(" - {}", m.label()))), 2.8);
            host.fx("star_sound", pos);
            self.update_status(host);
        } else if self.ticks % 15 == 0 {
            self.update_status(host);
        }
    }

    fn update_status(&self, host: &mut Host) {
        let list: Vec<String> = self.modes.iter().enumerate().map(|(i, m)| if *m == self.mode { format!("[{}:{}]", i + 1, m.label()) } else { format!("{}:{}", i + 1, m.label()) }).collect();
        let mut line = list.join("   ");
        match (self.rail.as_ref(), self.summit_ticks) {
            (Some(_), Some(t)) => line.push_str(&format!("\nSUMMIT in {} with {} dimension switches - {} - {} to climb again", format_time(t as f64 / 30.0), self.switches, self.verdict, host.prompt("R", "tap CLIMB AGAIN", "RB"))),
            (Some(rail), None) => {
                let left = self.rail_hit.map_or(rail.total, |h| rail.total - h.s);
                let best = self.best.map_or(String::new(), |b| format!(" - best {}", format_time(b)));
                line.push_str(&format!("\nGOAL: summit against the clock, any dimension - {} m to go - {} (gold {}){best}", (left / 100.0).max(0.0).round(), format_time(self.ticks as f64 / 30.0), format_time(SUMMIT_PARS[0])));
            }
            _ => {}
        }
        host.status(line);
    }

    /// Step onto the rail where it is closest (or at its start when Mario is far away).
    fn join_rail(&mut self, host: &mut Host) {
        let rail = self.rail.as_ref().unwrap();
        let pos = host.sim.mario.pos;
        let mut hit = rail.nearest(&pos, None, 40);
        let away = (hit.point[0] - pos[0]).hypot(hit.point[2] - pos[2]);
        if away > 500.0 {
            hit = rail.at(0.0);
            let yaw = atan2s(hit.tangent[1], hit.tangent[0]) as f64;
            host.place_mario([hit.point[0], hit.point[1] + 200.0, hit.point[2]], Some(yaw));
        }
        self.rail_yaw = atan2s(hit.tangent[1], hit.tangent[0]) as f64;
        self.rail_hit = Some(hit);
        self.summit_announced = false;
    }

    /// Put the camera on whichever side of the route has lower ground more often, so it looks
    /// across the mountain path instead of into the hillside.
    fn choose_rail_side(&self, host: &Host) -> f64 {
        let rail = self.rail.as_ref().unwrap();
        let world = &host.sim.course.world;
        let mut vote = 0.0;
        let mut s = 0.0;
        while s < rail.total {
            let hit = rail.at(s);
            let [tx, tz] = hit.tangent;
            let left = world.find_floor(hit.point[0] - tz * 700.0, hit.point[1] + 3000.0, hit.point[2] + tx * 700.0).height;
            let right = world.find_floor(hit.point[0] + tz * 700.0, hit.point[1] + 3000.0, hit.point[2] - tx * 700.0).height;
            let d: f64 = right - left;
            vote += if d == 0.0 { 0.0 } else { d.signum() };
            s += 300.0;
        }
        if vote >= 0.0 {
            1.0
        } else {
            -1.0
        }
    }

    /// Project Mario onto the rail and aim his side-scrolling stick along it.
    fn follow_rail(&mut self, host: &mut Host) {
        let Some(rail) = self.rail.as_ref() else { return };
        let m = &mut host.sim.mario;
        let hit = rail.nearest(&m.pos, self.rail_hit.map(|h| h.index), 40);
        self.rail_hit = Some(hit);
        let [tx, tz] = hit.tangent;
        m.pos[0] = hit.point[0];
        m.pos[2] = hit.point[2];
        let along = m.vel[0] * tx + m.vel[2] * tz;
        m.vel[0] = tx * along;
        m.vel[2] = tz * along;
        let tangent_yaw = atan2s(tz, tx) as f64;
        // Stick right always moves screen-right.
        m.side_yaw = if self.rail_side > 0.0 { tangent_yaw } else { to_s16(tangent_yaw + 0x8000 as f64) as f64 };
    }

    fn guide_update(&mut self, host: &mut Host) {
        let (Some(rail), Some(hit)) = (self.rail.as_ref(), self.rail_hit) else { return };
        let world = host.sim.course.world.clone();
        let start = (hit.s / 140.0).floor() * 140.0;
        let render_y = host.render_pos()[1];
        let t = host.time();
        let mut n = 0;
        for i in -3i32..(self.guide.len() as i32 - 3) {
            let s = start + i as f64 * 140.0 * self.rail_side;
            if s < 0.0 || s > rail.total {
                continue;
            }
            let p = rail.at(s).point;
            let floor = world.find_floor(p[0], p[1].max(render_y) + 600.0, p[2]);
            if floor.surface.is_none() {
                continue;
            }
            let pulse = 1.0 + 0.25 * (t * 5.0 - i as f64 * 0.6).sin();
            let tf = Transform::from_xyz(p[0] as f32 * SCALE, (floor.height as f32 + 14.0) * SCALE, p[2] as f32 * SCALE).with_scale(Vec3::splat(pulse as f32));
            host.commands.entity(self.guide[n]).insert((tf, Visibility::Inherited));
            n += 1;
        }
        for e in &self.guide[n..] {
            host.commands.entity(*e).insert(Visibility::Hidden);
        }
    }

    /// Dolly-zoom between poses: the visible height around Mario is preserved while the lens narrows.
    /// A ribbon of columns (grass edge, earth, deep earth) for the side-view cross-section.
    fn build_profile(&mut self, host: &mut Host) {
        let handle = host.meshes.add(profile_mesh());
        let mat = host.materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, cull_mode: None, ..default() });
        let e = host.spawn((Mesh3d(handle.clone()), MeshMaterial3d(mat), Transform::default(), Visibility::Hidden, NoClip, bevy::camera::visibility::NoFrustumCulling));
        self.profile = Some((handle, e));
    }

    /// The cut face of the level along the clip plane, rebuilt every frame from collision floors.
    fn update_profile(&self, host: &mut Host, lane_point: DVec3, normal: DVec3, mario_y: f64, visible: bool) {
        let Some((handle, entity)) = &self.profile else { return };
        host.commands.entity(*entity).insert(if visible { Visibility::Inherited } else { Visibility::Hidden });
        if !visible {
            return;
        }
        let world = host.course_world();
        let positions = profile_positions(&world, lane_point, normal, self.lane_yaw, mario_y, 3200.0);
        if let Some(mut mesh) = host.meshes.get_mut(handle) {
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        }
    }

    fn dock(&self, host: &mut Host) {
        let keys = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];
        let items = self
            .modes
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let mut it = DockItem::new(&format!("{} {}", i + 1, m.label()), keys[i], 0).essential();
                it.selected = *m == self.mode;
                it
            })
            .collect();
        let mut items: Vec<DockItem> = items;
        if self.rail.is_some() {
            items.push(DockItem::new("Climb again", KeyCode::KeyR, 1).primary());
        }
        host.set_dock(items);
    }

    /// Put Mario back at the foot of the mountain for another attempt.
    fn climb_again(&mut self, host: &mut Host) {
        let spawn = host.sim.course.spawn.clone();
        host.place_mario(spawn.pos, Some(spawn.face_yaw));
        self.summit_ticks = None;
        self.ticks = 0;
        self.rail_hit = None;
        self.verdict.clear();
        if self.mode == DimensionMode::Path {
            self.join_rail(host);
        }
        self.focus_y = host.sim.mario.pos[1] + 120.0;
        host.toast("BACK TO THE FOOT OF THE MOUNTAIN", 1.6);
        self.update_status(host);
    }

    fn blend(from: &CamPose, to: &CamPose, focus: DVec3, t: f64) -> CamPose {
        let from_offset = from.eye - focus;
        let to_offset = to.eye - focus;
        let from_height = view_height(from_offset.length(), from.fov);
        let to_height = view_height(to_offset.length(), to.fov);
        let fov = (from.fov.ln() + (to.fov.ln() - from.fov.ln()) * t).exp();
        let height = from_height + (to_height - from_height) * t;
        let a = from_offset.normalize();
        let b = to_offset.normalize();
        let rotation = DQuat::from_rotation_arc(a, b);
        let partial = DQuat::IDENTITY.slerp(rotation, t);
        let direction = (partial * a).normalize();
        let mut up = from.up.lerp(to.up, t);
        if up.length_squared() < 1e-4 {
            up = to.up;
        }
        CamPose { eye: focus + direction * distance_for_height(height, fov), look: focus, up: up.normalize(), fov, near: to.near, far: to.far }
    }
}

impl Experiment for DimensionsExperiment {
    fn id(&self) -> ExperimentId {
        ExperimentId::Dimensions
    }
    fn course(&self) -> Option<&'static str> {
        self.course
    }

    fn enter(&mut self, host: &mut Host) {
        if host.world_name() == "bob" {
            let world = host.course_world();
            let rail = RailPath::new(&mario_route(&world, &KOOPA_RACE_ROUTE));
            self.rail = Some(rail);
            self.best = super::records::best(BEST_KEY);
            self.rail_side = self.choose_rail_side(host);
            self.modes.push(DimensionMode::Path);
            let mesh = host.meshes.add(Sphere::new(13.0 * SCALE));
            let mat = host.unlit(Color::srgb(1.0, 0.82, 0.29));
            for _ in 0..28 {
                let e = host.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::Hidden));
                self.guide.push(e);
            }
        }
        host.card(
            "01",
            "Across Dimensions",
            "One level, one Mario, many ways to play it. Switch any time - even mid-jump.",
            &[("Tab", "next dimension"), ("1-4", "3D / 2D / top-down / 2.5D path"), ("A D", "run (2D, path)"), ("WASD", "run (3D, top-down)"), ("X", "leave")],
        );
        self.focus_y = host.sim.mario.pos[1] + 120.0;
        self.clip_y = host.sim.mario.pos[1] + 420.0;
        self.build_profile(host);
        self.dock(host);
        if self.initial != DimensionMode::ThreeD {
            self.set_mode(host, self.initial);
            // Start already flat: no transition from the 3D camera.
            self.from = None;
        } else {
            host.toast("PRESS TAB TO FLATTEN THE WORLD", 3.2);
            self.update_status(host);
        }
    }

    fn exit(&mut self, host: &mut Host) {
        host.sim.mario.movement_mode = MovementMode::Default;
        host.cam.pose = None;
        host.cam.clip = None;
    }

    fn keydown(&mut self, host: &mut Host, key: KeyCode) -> bool {
        if key == KeyCode::KeyR && self.rail.is_some() {
            self.climb_again(host);
            return true;
        }
        if matches!(key, KeyCode::Tab | KeyCode::KeyM) {
            let i = self.modes.iter().position(|m| *m == self.mode).unwrap();
            let next = self.modes[(i + 1) % self.modes.len()];
            self.set_mode(host, next);
            return true;
        }
        let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];
        if let Some(i) = digits.iter().position(|k| *k == key) {
            if i < self.modes.len() {
                let mode = self.modes[i];
                self.set_mode(host, mode);
                return true;
            }
        }
        false
    }

    fn before_step(&mut self, _host: &mut Host, _controller: &ControllerSnapshot) -> StepOverride {
        // Top-down: the stick is screen-relative to the fixed map orientation.
        if self.mode == DimensionMode::Top {
            return StepOverride { controller: None, camera_yaw: Some(to_s16(self.top_yaw + 0x8000 as f64)) };
        }
        StepOverride::default()
    }

    fn after_step(&mut self, host: &mut Host) {
        self.track_summit(host);
        match self.mode {
            DimensionMode::Path => self.follow_rail(host),
            DimensionMode::Side => {
                // Keep Mario on the lane: remove any drift across it (wall pushes, knockbacks).
                hold_on_lane(&mut host.sim.mario, self.lane_origin.into(), self.lane_yaw);
            }
            _ => {}
        }
    }

    fn frame(&mut self, host: &mut Host, dt: f64) {
        let render = DVec3::from(host.render_pos());
        let mut focus = render + DVec3::new(0.0, 110.0, 0.0);
        let t = if self.from.is_some() {
            self.elapsed += dt;
            smooth_step((self.elapsed / TRANSITION).min(1.0))
        } else {
            1.0
        };
        let default_pose = CamPose { eye: host.rig.eye, look: host.rig.look_at, up: DVec3::Y, fov: BASE_FOV, near: 5.0, far: 40000.0 };
        let mut clip: Option<(DVec3, f64)> = None;
        let mut cut: Option<(DVec3, DVec3, bool)> = None;
        let target = match self.mode {
            DimensionMode::ThreeD => {
                if t >= 1.0 {
                    self.from = None;
                    host.cam.pose = None;
                    host.cam.clip = None;
                    self.update_profile(host, DVec3::ZERO, DVec3::ZERO, 0.0, false);
                    self.last_pose = default_pose;
                    return;
                }
                default_pose
            }
            DimensionMode::Side => {
                // Platformer camera: exact along the lane, lazy vertically.
                let desired_y = render.y + 140.0;
                if (desired_y - self.focus_y).abs() > 160.0 {
                    self.focus_y += (desired_y - self.focus_y - (desired_y - self.focus_y).signum() * 160.0) * (dt * 6.0).min(1.0);
                }
                self.focus_y += (desired_y - self.focus_y) * (dt * 1.6).min(1.0);
                focus.y = self.focus_y;
                let view = angle_to_radians(self.lane_yaw + 0x4000 as f64);
                let distance = distance_for_height(SIDE_VIEW_HEIGHT, FLAT_FOV);
                // Clip everything between the camera and the lane (the cut appears once the lens is mostly flat).
                let normal = DVec3::new(view.sin(), 0.0, view.cos());
                let lane_point = DVec3::new(render.x, 0.0, render.z);
                clip = (t > 0.45).then(|| (normal, -normal.dot(lane_point) + LANE_MARGIN));
                cut = Some((lane_point, normal, t > 0.45));
                CamPose { eye: focus + DVec3::new(-view.sin() * distance, 0.0, -view.cos() * distance), look: focus, up: DVec3::Y, fov: FLAT_FOV, near: 5.0, far: 40000.0 }
            }
            DimensionMode::Path if self.rail_hit.is_some() => {
                let [tx, tz] = self.rail_hit.unwrap().tangent;
                // Swing smoothly around bends rather than snapping with every rail sample.
                let tangent_yaw = atan2s(tz, tx) as f64;
                self.rail_yaw = to_s16(self.rail_yaw + to_s16(tangent_yaw - self.rail_yaw) as f64 * (dt * 3.0).min(1.0)) as f64;
                let view = angle_to_radians(self.rail_yaw + self.rail_side * 0x4000 as f64);
                let lead = angle_to_radians(self.rail_yaw);
                let desired_y = render.y + 120.0;
                self.focus_y += (desired_y - self.focus_y) * (dt * 3.0).min(1.0);
                focus = DVec3::new(render.x + lead.sin() * 120.0 * self.rail_side, self.focus_y, render.z + lead.cos() * 120.0 * self.rail_side);
                self.guide_update(host);
                // Hillsides between the camera and the path are cut away so Mario is always in view.
                let normal = DVec3::new(view.sin(), 0.0, view.cos());
                clip = (t > 0.4).then(|| (normal, -normal.dot(DVec3::new(render.x, 0.0, render.z)) + 260.0));
                CamPose {
                    eye: focus + DVec3::new(-view.sin() * PATH_DISTANCE, PATH_HEIGHT, -view.cos() * PATH_DISTANCE),
                    look: focus,
                    up: DVec3::Y,
                    fov: PATH_FOV,
                    near: 5.0,
                    far: 40000.0,
                }
            }
            _ => {
                focus.y = render.y;
                let up = angle_to_radians(self.top_yaw);
                let distance = distance_for_height(TOP_VIEW_HEIGHT, FLAT_FOV);
                // Slice off ceilings, treetops and overhangs above Mario's head.
                let ceiling = render.y + 420.0;
                self.clip_y += (ceiling - self.clip_y) * (dt * 4.0).min(1.0);
                clip = Some((DVec3::NEG_Y, self.clip_y));
                CamPose { eye: focus + DVec3::new(0.0, distance, 0.0), look: focus, up: DVec3::new(up.sin(), 0.0, up.cos()), fov: FLAT_FOV, near: 5.0, far: 40000.0 }
            }
        };
        host.cam.clip = clip;
        match cut {
            Some((lane_point, normal, visible)) => self.update_profile(host, lane_point, normal, render.y, visible),
            None => self.update_profile(host, DVec3::ZERO, DVec3::ZERO, 0.0, false),
        }
        if self.mode != DimensionMode::Path {
            for e in &self.guide {
                host.commands.entity(*e).insert(Visibility::Hidden);
            }
        }
        let mut pose = match &self.from {
            Some(from) if t < 1.0 => Self::blend(from, &target, focus, t),
            _ => target,
        };
        if t >= 1.0 {
            self.from = None;
        }
        // A far-away narrow lens needs its depth range pulled in to avoid z-fighting.
        let distance = pose.eye.distance(focus);
        pose.near = (distance - 3000.0).max(5.0);
        pose.far = (distance + 26000.0).max(40000.0);
        self.last_pose = pose;
        host.cam.pose = Some(pose);
    }

    fn debug(&self) -> String {
        format!(
            "mode={} lane_yaw={} switches={} transitioning={} rail={:?}",
            self.mode.name(),
            self.lane_yaw,
            self.switches,
            self.from.is_some(),
            self.rail.as_ref().map(|r| (r.total.round(), self.rail_hit.map_or(-1.0, |h| h.s.round()), self.rail_side))
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jumpman_sim::collision::{CollisionWorld, SurfaceOptions};
    use jumpman_sim::mario_runtime::{MarioRuntime, SpawnPoint};
    use std::sync::Arc;

    fn mario() -> MarioRuntime {
        let mut world = CollisionWorld::default();
        world.add_quad([-2000., 0., -2000.], [-2000., 0., 2000.], [2000., 0., 2000.], [2000., 0., -2000.], &SurfaceOptions::default());
        world.finalize();
        MarioRuntime::new(Arc::new(world), SpawnPoint { action: None, pos: [0., 0., 0.], face_yaw: 0.0 }, -1600.0)
    }

    fn stick(x: f64, y: f64) -> ControllerSnapshot {
        ControllerSnapshot { stick_x: x, stick_y: y, stick_mag: x.abs().max(y.abs()), ..Default::default() }
    }

    /// Checklist 2: a switch is quick (the camera blend under half a second) and Mario keeps his run: the physics
    /// carries on through the switch, and the side view's lane takes his speed along it.
    #[test]
    fn a_switch_is_quick_and_keeps_marios_momentum() {
        assert!(TRANSITION <= 0.5);
        let mut m = mario();
        for _ in 0..30 {
            m.step(&stick(0., 64.), 0xc000 as f64, false, false);
        }
        let before = m.forward_vel;
        assert!(before > 25.0, "running {before}");
        m.movement_mode = MovementMode::Side;
        m.side_yaw = m.face_angle[1];
        m.step(&stick(64., 0.), 0.0, false, false);
        assert!(m.forward_vel >= before * 0.9, "speed {before} -> {}", m.forward_vel);
    }

    #[test]
    fn maps_horizontal_stick_input_to_world_x_in_side_view() {
        let mut m = mario();
        m.movement_mode = MovementMode::Side;
        m.step(&stick(64., 0.), 0.0, false, false);
        assert_eq!(m.intended_yaw, 0x4000 as f64);
        m.step(&stick(-64., 0.), 0.0, false, false);
        assert_eq!(to_s16(m.intended_yaw), to_s16(0xc000 as f64));
    }

    #[test]
    fn runs_along_any_lane_direction_in_side_view() {
        let mut m = mario();
        m.movement_mode = MovementMode::Side;
        m.side_yaw = 0x2000 as f64;
        m.step(&stick(64., 0.), 0.0, false, false);
        assert_eq!(m.intended_yaw, 0x2000 as f64);
        m.step(&stick(-64., 0.), 0.0, false, false);
        assert_eq!(m.intended_yaw, to_s16(0xa000 as f64) as f64);
    }

    #[test]
    fn snaps_the_side_lane_to_the_cameras_screen_right_in_45_degree_steps() {
        // Camera looking toward -Z (yaw 0x8000): screen-right is +X (yaw 0x4000).
        assert_eq!(lane_yaw_from_camera(0x8000 as f64 - 0x10000 as f64), 0x4000 as f64);
        assert_eq!(lane_yaw_from_camera(0.0), to_s16(0xc000 as f64) as f64);
        assert_eq!(lane_yaw_from_camera(0x8000 as f64 + 0x0900 as f64 - 0x10000 as f64), 0x4000 as f64);
        assert_eq!(lane_yaw_from_camera(0x8000 as f64 + 0x1900 as f64 - 0x10000 as f64), 0x6000 as f64);
    }

    #[test]
    fn keeps_the_visible_height_constant_through_the_flattening_dolly_zoom() {
        let distance = distance_for_height(1500.0, 7.0);
        assert!((view_height(distance, 7.0) - 1500.0).abs() < 1e-6);
        assert!(distance > 10000.0);
    }

    #[test]
    fn maps_screen_up_to_negative_z_in_top_down_view() {
        let mut m = mario();
        m.movement_mode = MovementMode::Topdown;
        m.step(&stick(0., 64.), 0.0, false, false);
        assert_eq!(m.intended_yaw, -0x8000 as f64);
        m.step(&stick(64., 0.), 0.0, false, false);
        assert_eq!(m.intended_yaw, 0x4000 as f64);
    }

    #[test]
    fn dolly_blend_keeps_visible_height_between_poses() {
        let focus = DVec3::new(0.0, 100.0, 0.0);
        let from = CamPose { eye: focus + DVec3::new(0.0, 300.0, 700.0), look: focus, up: DVec3::Y, fov: 50.0, near: 1.0, far: 1e5 };
        let to = CamPose { eye: focus + DVec3::new(0.0, 0.0, 12000.0), look: focus, up: DVec3::Y, fov: 7.0, near: 1.0, far: 1e5 };
        let end = DimensionsExperiment::blend(&from, &to, focus, 1.0);
        assert!((end.fov - 7.0).abs() < 1e-9);
        assert!((end.eye.distance(focus) - to.eye.distance(focus)).abs() < 1.0);
        let mid = DimensionsExperiment::blend(&from, &to, focus, 0.5);
        assert!(mid.fov < 50.0 && mid.fov > 7.0);
    }
}
