//! Cannon Shot: a one-finger physics launcher on one fixed side-on screen in Bob-omb Battlefield's south field. Drag back
//! anywhere to aim the cannon (the drag's length is the power, its direction the angle, a dotted arc shows the start of the
//! flight), let go and the hero flies. Knock the little forts down and defeat every Goomba and Bob-omb within the level's
//! shots; foes plus blocks knocked down plus unused shots give one to three stars. Twelve handmade forts unlock in order.
//!
//! The rules and the 2D physics live in the engine-free [`super::cannon_core`]. This module is the Bevy side: the
//! [`CannonGame`] resource (inserted on entry, removed on exit), the 60 Hz physics steps inside the 30 Hz fixed tick, the
//! hero posed from the core each tick (`ACT_SHOT_FROM_CANNON` in flight, so every character flies its own way), the
//! textured blocks and the real Goomba / Bob-omb / cannon models, the camera, the arcade HUD cards and the level select.
//!
//! Input is one finger (or the mouse): the standard stick and buttons are hidden (`TouchControls::hide_pad`, `suppress`)
//! and the touches are read directly; the pause button stays. A gamepad aims with the left stick and fires with A; the
//! keyboard aims with the arrows / WASD and fires with Space.
//!
//! Test hooks: `JUMPMAN_CANNON_LEVEL=<n>` starts fort n (1-based) at once, `JUMPMAN_CANNON_AUTO=1` lets a bot aim and fire,
//! `JUMPMAN_CANNON_SCREEN=select` opens the level select, `JUMPMAN_CANNON_AIM=<angle>,<power>` holds an aim (and
//! `JUMPMAN_CANNON_FIRE_AT=<secs>` fires it), `JUMPMAN_CANNON_STARS=3,2,1` fakes earned stars for the select screen.
use super::arcade_hud::{ArcadeHud, CardButton, Goal, HelpRow, Intro, Meter, ResultRow, Results, Stat};
use super::cannon_core::{self as core, v2, Cause, Event, FoeKind, Game, Kind, Material, Phase, Shape, V2, LEVELS};
use super::{CamPose, CameraOverride, Experiment, ExperimentId, Host, StepOverride, XpEntity};
use crate::button_marker::{BorderRadius, Button};
use crate::render::{to_bevy, AssetRoot, SCALE};
use crate::safe_area::SafeArea;
use crate::shell::theme::{hex, ButtonKind, UiAssets, CREAM, GOLD, GOLD_HI, NAVY, RED_HI};
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use jumpman_sim::state::*;
use std::collections::HashMap;

pub const STAGE_COURSE: &str = "bob";
/// The stage's origin (2D x = 0 at the cannon, y = 0 on the lawn) in SM64 units: Bob-omb Battlefield's flat south field,
/// facing north so the hills and the mountain stand behind the forts.
pub const ORIGIN: [f64; 3] = [-6200.0, 780.0, 1700.0];
/// SM64 units per metre of the 2D sim.
pub const UNIT: f64 = 100.0;
/// Camera distance from the stage plane (SM64 units); the field of view widens on narrow screens instead.
const CAM_DIST: f64 = 2800.0;
/// The part of the stage every screen shape shows (metres).
const FRAME_X: [f64; 2] = [-3.2, 31.0];
const FRAME_BOTTOM: f64 = -0.7;
const FRAME_MIN_H: f64 = 9.0;
const FRAME_MIN_W: f64 = 21.0;
/// Where the hero waits beside the cannon.
const HERO_WAIT: V2 = v2(-1.9, 0.0);
const SAVE_STARS: &str = "jumpman.cannon.stars";
const SAVE_BEST: &str = "jumpman.cannon.best";

static DEBUG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// [`ORIGIN`], or `JUMPMAN_CANNON_ORIGIN=x,y,z` (a look-around hook for placing the stage).
pub fn origin() -> [f64; 3] {
    static O: std::sync::OnceLock<[f64; 3]> = std::sync::OnceLock::new();
    *O.get_or_init(|| {
        let v = env_f64s("JUMPMAN_CANNON_ORIGIN");
        if v.len() == 3 {
            [v[0], v[1], v[2]]
        } else {
            ORIGIN
        }
    })
}

pub fn world(p: V2, z: f64) -> [f64; 3] {
    let o = origin();
    [o[0] + p.x * UNIT, o[1] + p.y * UNIT, o[2] + z * UNIT]
}

fn at(p: V2, z: f64) -> Vec3 {
    to_bevy(world(p, z))
}

fn env_f64s(name: &str) -> Vec<f64> {
    std::env::var(name).ok().map(|s| s.split(',').filter_map(|v| v.trim().parse().ok()).collect()).unwrap_or_default()
}

// -------------------------------------------------------------------------------------------------
// State
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Intro,
    Select,
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Key(KeyCode),
    Play(usize),
}

/// A finger or the mouse pulling the cannon back (logical px).
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub start: Vec2,
    pub cur: Vec2,
    pub touch: Option<u64>,
    pub t: f64,
}

#[derive(Resource)]
pub struct CannonGame {
    pub screen: Screen,
    pub game: Game,
    pub stars: Vec<u8>,
    pub best: Vec<u32>,
    pub cmds: Vec<Cmd>,
    pub angle: f64,
    pub power: f64,
    pub drag: Option<Drag>,
    /// Fast-forward the shot (a tap while waiting).
    pub fast: bool,
    pub t: f64,
    /// Seconds since the level (re)started, and since it ended.
    pub level_t: f64,
    pub done_t: f64,
    pub auto: bool,
    auto_aim: Option<(f64, f64)>,
    auto_t: f64,
    pub banner: (String, f64, Color),
    pub shake: f32,
    pub results: Option<Results>,
    pub select: usize,
    /// Body poses at the last two physics ticks (render interpolation).
    prev: Vec<(V2, f64)>,
    curr: Vec<(V2, f64)>,
    /// The view must rebuild the level's entities.
    pub rebuild: bool,
    pub events: Vec<Event>,
    pub save: bool,
    hold_aim: Option<(f64, f64)>,
    fire_at: Option<f64>,
    /// The course's walking Goombas' visibility, hidden while the stage is up and restored on exit.
    pub goomba_vis: Option<Vec<bool>>,
}

impl CannonGame {
    pub fn new() -> Self {
        let stars = load_list(SAVE_STARS).into_iter().map(|v| v as u8).collect::<Vec<_>>();
        let best = load_list(SAVE_BEST);
        let mut stars: Vec<u8> = (0..LEVELS.len()).map(|i| stars.get(i).copied().unwrap_or(0).min(3)).collect();
        let fake = env_f64s("JUMPMAN_CANNON_STARS");
        for (i, s) in fake.iter().enumerate().take(LEVELS.len()) {
            stars[i] = *s as u8;
        }
        let best: Vec<u32> = (0..LEVELS.len()).map(|i| best.get(i).copied().unwrap_or(0)).collect();
        let auto = std::env::var_os("JUMPMAN_CANNON_AUTO").is_some();
        let level = std::env::var("JUMPMAN_CANNON_LEVEL").ok().and_then(|v| v.parse::<usize>().ok()).map(|n| n.clamp(1, LEVELS.len()) - 1);
        let first = first_open(&stars);
        let screen = if std::env::var("JUMPMAN_CANNON_SCREEN").ok().as_deref() == Some("select") {
            Screen::Select
        } else if level.is_some() || auto {
            Screen::Play
        } else {
            Screen::Intro
        };
        let start = level.unwrap_or(first);
        let game = Game::new(start);
        let hold = env_f64s("JUMPMAN_CANNON_AIM");
        let hold_aim = (hold.len() == 2).then(|| (hold[0], hold[1]));
        let fire_at = std::env::var("JUMPMAN_CANNON_FIRE_AT").ok().and_then(|v| v.parse().ok());
        let (angle, power) = hold_aim.unwrap_or(game.aim);
        let mut g = CannonGame {
            screen,
            game,
            stars,
            best,
            cmds: vec![],
            angle,
            power,
            drag: None,
            fast: false,
            t: 0.0,
            level_t: 0.0,
            done_t: 0.0,
            auto,
            auto_aim: None,
            auto_t: 0.0,
            banner: (String::new(), 0.0, GOLD),
            shake: 0.0,
            results: None,
            select: start,
            prev: vec![],
            curr: vec![],
            rebuild: true,
            events: vec![],
            save: !auto && fake.is_empty(),
            hold_aim,
            fire_at,
            goomba_vis: None,
        };
        g.snap();
        g.prev = g.curr.clone();
        if g.screen == Screen::Play {
            g.announce_level();
        }
        g
    }

    fn snap(&mut self) {
        self.curr = self.game.world.bodies.iter().map(|b| (b.pos, b.angle)).collect();
        while self.prev.len() < self.curr.len() {
            let k = self.prev.len();
            self.prev.push(self.curr[k]);
        }
        self.prev.truncate(self.curr.len());
    }

    /// Interpolated pose of body `i`.
    fn pose(&self, i: usize, alpha: f32) -> (V2, f64) {
        let (Some(a), Some(b)) = (self.prev.get(i), self.curr.get(i)) else {
            let body = &self.game.world.bodies[i];
            return (body.pos, body.angle);
        };
        let k = alpha as f64;
        (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
    }

    pub fn unlocked(&self, level: usize) -> bool {
        level == 0 || self.stars.get(level - 1).is_some_and(|s| *s > 0)
    }

    pub fn total_stars(&self) -> u32 {
        self.stars.iter().map(|s| *s as u32).sum()
    }

    fn start_level(&mut self, level: usize) {
        let level = level.min(LEVELS.len() - 1);
        self.game = Game::new(level);
        self.screen = Screen::Play;
        self.select = level;
        self.fast = false;
        self.level_t = 0.0;
        self.done_t = 0.0;
        self.results = None;
        self.drag = None;
        self.auto_aim = None;
        self.auto_t = 0.0;
        if let Some(h) = self.hold_aim {
            self.angle = h.0;
            self.power = h.1;
        } else {
            self.angle = self.game.aim.0;
            self.power = self.game.aim.1;
        }
        self.prev.clear();
        self.snap();
        self.prev = self.curr.clone();
        self.rebuild = true;
        self.announce_level();
    }

    fn announce_level(&mut self) {
        let info = self.game.info();
        self.banner = (format!("FORT {}: {}", self.game.level + 1, info.name.to_uppercase()), self.t + 2.2, GOLD_HI);
    }

    fn fire(&mut self) {
        if self.screen == Screen::Play && self.game.fire(self.angle, self.power) {
            self.drag = None;
            self.fast = false;
        }
    }

    /// The level just ended: stars, best score and unlocks are saved, and the results card is built.
    fn finish(&mut self) {
        let n = self.game.level;
        let cleared = matches!(self.game.phase, Phase::Done { cleared: true });
        let stars = self.game.stars();
        let score = self.game.score();
        let prev_stars = self.stars[n];
        let prev_best = self.best[n];
        let record = cleared && score > prev_best;
        if cleared {
            self.stars[n] = self.stars[n].max(stars as u8);
            self.best[n] = self.best[n].max(score);
            if self.save {
                super::store::set(SAVE_STARS, serde_json::json!(self.stars));
                super::store::set(SAVE_BEST, serde_json::json!(self.best));
            }
        }
        let g = &self.game;
        let spare = if cleared { g.shots_left } else { 0 };
        let bars = g.star_bars();
        let mut unlocks = vec![];
        if cleared && prev_stars == 0 && n + 1 < LEVELS.len() {
            unlocks.push(format!("FORT {}: {}", n + 2, LEVELS[n + 1].name.to_uppercase()));
        }
        let mut buttons = vec![];
        if cleared && n + 1 < LEVELS.len() {
            buttons.push(CardButton::new("NEXT FORT", KeyCode::Enter, ButtonKind::Gold));
            buttons.push(CardButton::new("RETRY", KeyCode::KeyR, ButtonKind::Blue));
        } else {
            buttons.push(CardButton::new(if cleared { "PLAY AGAIN" } else { "TRY AGAIN" }, KeyCode::Enter, ButtonKind::Gold));
        }
        buttons.push(CardButton::new("FORTS", KeyCode::KeyL, ButtonKind::Blue));
        self.results = Some(Results {
            kicker: format!("FORT {} - {}", n + 1, g.info().name.to_uppercase()),
            title: if cleared { "FORT CLEARED!".into() } else { "OUT OF SHOTS".into() },
            title_color: Some(if cleared { GOLD } else { RED_HI }),
            big: score.to_string(),
            big_label: "SCORE".into(),
            record,
            medal: if cleared { Some((star_text(stars), GOLD)) } else { None },
            rows: vec![
                ResultRow::new("Foes defeated", format!("{} / {}  (+{})", g.foes_down, g.foes_total, g.foes_down * core::FOE_POINTS), Color::WHITE),
                ResultRow::new("Blocks knocked down", format!("{} / {}  (+{})", g.knocked_count(), g.blocks_total, g.knocked_count() * core::BLOCK_POINTS), CREAM),
                ResultRow::new("Shots to spare", format!("{}  (+{})", spare, spare * core::SHOT_POINTS), GOLD_HI),
                ResultRow::new("Best", if self.best[n] > 0 { self.best[n].to_string() } else { "-".into() }, if record { GOLD } else { GOLD_HI }),
            ],
            goals_head: "STARS".into(),
            goals: vec![
                Goal { text: "Defeat every foe".into(), done: cleared },
                Goal { text: format!("Score {}", bars[0]), done: cleared && score >= bars[0] },
                Goal { text: format!("Score {}", bars[1]), done: cleared && score >= bars[1] },
            ],
            unlocks,
            buttons,
        });
        *DEBUG.lock().unwrap_or_else(|e| e.into_inner()) = format!("level {} done cleared={cleared} stars={stars} score={score}", n + 1);
    }

    fn key(&mut self, key: KeyCode) {
        let fire = matches!(key, KeyCode::Space | KeyCode::Enter);
        match self.screen {
            Screen::Intro => {
                if fire {
                    let n = first_open(&self.stars);
                    self.start_level(n);
                } else if key == KeyCode::KeyL {
                    self.screen = Screen::Select;
                }
            }
            Screen::Select => match key {
                KeyCode::ArrowLeft | KeyCode::KeyA => self.select = self.select.saturating_sub(1),
                KeyCode::ArrowRight | KeyCode::KeyD => self.select = (self.select + 1).min(LEVELS.len() - 1),
                KeyCode::ArrowUp | KeyCode::KeyW => self.select = self.select.saturating_sub(select_cols(1.6)),
                KeyCode::ArrowDown | KeyCode::KeyS => self.select = (self.select + select_cols(1.6)).min(LEVELS.len() - 1),
                KeyCode::Backspace => self.screen = Screen::Intro,
                _ if fire && self.unlocked(self.select) => self.start_level(self.select),
                _ => {}
            },
            Screen::Play => match self.game.phase {
                Phase::Aiming if fire => self.fire(),
                Phase::Flying if fire => self.fast = true,
                Phase::Done { cleared } if self.results.is_some() => {
                    let n = self.game.level;
                    if key == KeyCode::Enter || key == KeyCode::Space {
                        self.start_level(if cleared && n + 1 < LEVELS.len() { n + 1 } else { n });
                    } else if key == KeyCode::KeyR {
                        self.start_level(n);
                    } else if key == KeyCode::KeyL {
                        self.screen = Screen::Select;
                    }
                }
                _ if key == KeyCode::KeyR => self.start_level(self.game.level),
                _ if key == KeyCode::KeyL => self.screen = Screen::Select,
                _ => {}
            },
        }
    }

    /// One 30 Hz fixed tick: two physics steps (more while fast-forwarding), events, the bot.
    fn tick(&mut self) {
        let dt = 1.0 / 30.0;
        self.t += dt;
        self.prev = std::mem::take(&mut self.curr);
        if self.screen != Screen::Play {
            self.snap();
            return;
        }
        self.level_t += dt;
        let was_done = matches!(self.game.phase, Phase::Done { .. });
        let steps = if self.fast && self.game.phase == Phase::Flying { 16 } else { 2 };
        for _ in 0..steps {
            self.game.step();
            if self.game.phase != Phase::Flying {
                self.fast = false;
            }
        }
        let evs = std::mem::take(&mut self.game.events);
        for e in &evs {
            match e {
                Event::ShotOver if self.game.phase == Phase::Aiming => {
                    let left = self.game.shots_left;
                    let text = if left == 1 { "LAST SHOT!".to_string() } else { format!("{left} SHOTS LEFT") };
                    self.banner = (text, self.t + 1.3, if left == 1 { RED_HI } else { GOLD_HI });
                    self.angle = self.game.aim.0;
                    self.power = self.game.aim.1;
                }
                Event::Cleared => self.banner = ("FORT CLEARED!".into(), self.t + 2.0, GOLD),
                Event::Failed => self.banner = ("OUT OF SHOTS".into(), self.t + 2.0, RED_HI),
                Event::Boom { .. } => self.shake = self.shake.max(1.0),
                Event::Fire { .. } => self.shake = self.shake.max(0.35),
                Event::FoeDown { .. } if self.game.foes_left() > 0 => {
                    let left = self.game.foes_left();
                    self.banner = (format!("{left} FOE{} LEFT", if left == 1 { "" } else { "S" }), self.t + 1.0, CREAM);
                }
                _ => {}
            }
        }
        self.events.extend(evs);
        let done = matches!(self.game.phase, Phase::Done { .. });
        if done && !was_done {
            self.done_t = 0.0;
        }
        if done {
            self.done_t += dt;
            if self.results.is_none() && self.done_t > 1.1 {
                self.finish();
            }
        }
        self.auto_tick(dt);
        if let (Some(at), Phase::Aiming) = (self.fire_at, self.game.phase) {
            if self.level_t >= at && self.game.shots_left == self.game.shots_total {
                self.fire();
            }
        }
        self.snap();
        *DEBUG.lock().unwrap_or_else(|e| e.into_inner()) = format!(
            "level {} {:?} foes {}/{} knocked {}/{} shots {} awake {} score {}",
            self.game.level + 1,
            self.game.phase,
            self.game.foes_down,
            self.game.foes_total,
            self.game.knocked_count(),
            self.game.blocks_total,
            self.game.shots_left,
            self.game.world.awake_count(),
            self.game.score()
        );
    }

    /// The bot: thinks once per shot (a brute-force search on a copy), swings the barrel over, fires; moves on after a level.
    fn auto_tick(&mut self, dt: f64) {
        if !self.auto {
            return;
        }
        match self.game.phase {
            Phase::Aiming => {
                self.auto_t += dt;
                if self.auto_aim.is_none() && self.auto_t > 0.4 {
                    self.auto_aim = Some(core::bot_shot(&self.game, 10, 6));
                }
                if let Some((a, p)) = self.auto_aim {
                    let k = (dt * 3.0).min(1.0);
                    self.angle += (a - self.angle) * k;
                    self.power += (p - self.power) * k;
                    if self.auto_t > 1.6 {
                        self.angle = a;
                        self.power = p;
                        self.fire();
                        self.auto_aim = None;
                        self.auto_t = 0.0;
                    }
                }
            }
            Phase::Done { cleared } if self.done_t > 4.0 => {
                let n = self.game.level;
                self.start_level(if cleared { (n + 1) % LEVELS.len() } else { n });
            }
            _ => {}
        }
    }
}

impl Default for CannonGame {
    fn default() -> Self {
        Self::new()
    }
}

fn load_list(key: &str) -> Vec<u32> {
    match super::store::get(key) {
        Some(serde_json::Value::Array(a)) => a.iter().map(|v| v.as_u64().unwrap_or(0) as u32).collect(),
        _ => vec![],
    }
}

/// The first fort without stars (the last one once all are done).
pub fn first_open(stars: &[u8]) -> usize {
    stars.iter().position(|s| *s == 0).unwrap_or(LEVELS.len() - 1).min(LEVELS.len() - 1)
}

pub fn star_text(n: u32) -> String {
    match n {
        3 => "3 STARS".into(),
        1 => "1 STAR".into(),
        n => format!("{n} STARS"),
    }
}

fn select_cols(aspect: f32) -> usize {
    if aspect > 1.85 {
        6
    } else {
        4
    }
}

/// Drag (logical px, y down) to aim: pulling back and down aims up and forward; the length up to `full` px is the power.
pub fn aim_from_drag(start: Vec2, cur: Vec2, full: f32) -> Option<(f64, f64)> {
    let d = start - cur;
    let len = d.length();
    if len < 8.0 {
        return None;
    }
    let angle = ((-d.y) as f64).atan2(d.x as f64).clamp(core::ANGLE_MIN, core::ANGLE_MAX);
    let angle = if d.x < 0.0 && -d.y < 0.0 { core::ANGLE_MIN } else { angle };
    Some((angle, (len / full).clamp(0.0, 1.0) as f64))
}

// -------------------------------------------------------------------------------------------------
// The experiment shell
// -------------------------------------------------------------------------------------------------

pub struct CannonShotExperiment;

impl CannonShotExperiment {
    pub fn new() -> Self {
        CannonShotExperiment
    }
}

impl Default for CannonShotExperiment {
    fn default() -> Self {
        Self::new()
    }
}

impl Experiment for CannonShotExperiment {
    fn id(&self) -> ExperimentId {
        ExperimentId::Cannon
    }
    fn course(&self) -> Option<&'static str> {
        Some(STAGE_COURSE)
    }
    fn freezes_player(&self) -> bool {
        true
    }
    fn enter(&mut self, host: &mut Host) {
        host.hud.clear();
        host.shell.plain_camera = true;
        // The course's own objects (its Bob-ombs, trees, the cannon and Chain Chomp) would wander through the stage: hide
        // them and keep the terrain as the backdrop.
        host.shell.course_xform = Some((1.0, Vec3::ZERO));
        host.set_player_visible(true);
        let face = 0x4000 as f64;
        host.place_mario(world(HERO_WAIT, 0.0), Some(face));
        host.shell.goombas_driven = true;
        host.commands.queue(|world: &mut World| {
            world.insert_resource(CannonGame::new());
            let mut t = world.resource_mut::<crate::touch::TouchControls>();
            t.hide_pad = true;
            t.suppress = true;
        });
    }
    fn exit(&mut self, host: &mut Host) {
        host.shell.goombas_driven = false;
        host.commands.queue(|world: &mut World| {
            let vis = world.get_resource_mut::<CannonGame>().and_then(|mut g| g.goomba_vis.take());
            if let (Some(vis), Some(mut gs)) = (vis, world.get_resource_mut::<crate::objects::goombas::Goombas>()) {
                for (w, v) in gs.0.iter_mut().zip(vis) {
                    w.visible = v;
                }
            }
            world.remove_resource::<CannonGame>();
            world.remove_resource::<CannonLook>();
            world.remove_resource::<ViewState>();
            let mut t = world.resource_mut::<crate::touch::TouchControls>();
            t.hide_pad = false;
            t.suppress = false;
        });
        host.shell.course_xform = None;
        host.restore_mario_world();
        host.sim.mario.reset_to_spawn();
        host.set_player_visible(true);
        host.cam.pose = None;
        host.cam.shake = [0.0; 2];
        host.hud.clear();
    }
    fn keydown(&mut self, host: &mut Host, key: KeyCode) -> bool {
        host.commands.queue(move |world: &mut World| {
            if let Some(mut g) = world.get_resource_mut::<CannonGame>() {
                g.cmds.push(Cmd::Key(key));
            }
        });
        matches!(key, KeyCode::Space | KeyCode::Enter | KeyCode::KeyR | KeyCode::KeyL)
    }
    fn before_step(&mut self, _host: &mut Host, _controller: &ControllerSnapshot) -> StepOverride {
        StepOverride::default()
    }
    fn debug(&self) -> String {
        DEBUG.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

// -------------------------------------------------------------------------------------------------
// Plugin
// -------------------------------------------------------------------------------------------------

pub struct CannonPlugin;

impl Plugin for CannonPlugin {
    fn build(&self, app: &mut App) {
        let active = resource_exists::<CannonGame>;
        app.add_systems(FixedUpdate, fixed_tick.after(crate::SimSet).run_if(active).run_if(crate::shell::is_playing)).add_systems(
            Update,
            (process_cmds, pointer_input, sync_view, effects, camera, publish_hud, level_select).chain().run_if(active).after(crate::CameraSet).before(super::apply_camera),
        );
    }
}

fn fixed_tick(mut g: ResMut<CannonGame>, mut sim: ResMut<crate::game::runner::GameSim>, goombas: Option<ResMut<crate::objects::goombas::Goombas>>) {
    // The course's own Goombas would walk through the stage: they stand still and hidden while it is up.
    if let Some(mut gs) = goombas {
        if g.goomba_vis.is_none() {
            g.goomba_vis = Some(gs.0.iter().map(|w| w.visible).collect());
        }
        for w in &mut gs.0 {
            w.visible = false;
        }
    }
    g.tick();
    pose_hero(&g, &mut sim);
}

/// The hero follows the core: shot from the cannon (pitched along the flight) while Mario's body flies, else waiting by
/// the cannon. The sim is frozen, so this only moves and animates the player for the renderer.
fn pose_hero(g: &CannonGame, sim: &mut crate::game::runner::GameSim) {
    let m = &mut sim.mario;
    let flying = g.game.mario.map(|i| &g.game.world.bodies[i]).filter(|b| b.alive);
    match flying {
        Some(b) => {
            // The shot pose lies along the flight: its body centre sits about 40 units above the model origin.
            m.pos = world(b.pos - v2(0.0, 0.4), 0.0);
            m.vel = [b.vel.x * UNIT / 30.0, b.vel.y * UNIT / 30.0, 0.0];
            m.forward_vel = b.vel.x * UNIT / 30.0;
            let pitch = b.vel.y.atan2(b.vel.x.abs().max(0.01)) * 32768.0 / std::f64::consts::PI;
            m.face_angle = [pitch, 0x4000 as f64, 0.0];
            if m.action != ACT_SHOT_FROM_CANNON {
                m.action = ACT_SHOT_FROM_CANNON;
                m.action_timer = 0.0;
            }
        }
        None => {
            m.pos = world(HERO_WAIT, 0.0);
            m.vel = [0.0; 3];
            m.forward_vel = 0.0;
            m.face_angle = [0.0, 0x4000 as f64, 0.0];
            if m.action != ACT_IDLE {
                m.action = ACT_IDLE;
                m.action_timer = 0.0;
            }
        }
    }
    m.intended_yaw = m.face_angle[1];
    m.floor_height = origin()[1];
    m.peak_height = m.pos[1];
    m.events.clear();
    sim.refresh_view();
    sim.prev_visual = sim.visual;
    sim.visual = crate::game::sm64_animation::visual_rotation(&crate::game::sm64_animation::AnimInput::from_mario(&sim.mario));
}

#[allow(clippy::too_many_arguments)]
fn process_cmds(mut g: ResMut<CannonGame>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, time: Res<Time>, state: Res<crate::shell::AppState>) {
    let cmds = std::mem::take(&mut g.cmds);
    for c in cmds {
        match c {
            Cmd::Key(k) => g.key(k),
            Cmd::Play(n) => {
                if g.unlocked(n) {
                    g.start_level(n);
                }
            }
        }
    }
    if *state != crate::shell::AppState::Playing {
        return;
    }
    // Held keys / the left stick swing the barrel (angle) and set the power.
    let dt = time.delta_secs_f64().min(0.1);
    let mut da = 0.0;
    let mut dp = 0.0;
    if keys.pressed(KeyCode::ArrowUp) || keys.pressed(KeyCode::KeyW) {
        da += 1.0;
    }
    if keys.pressed(KeyCode::ArrowDown) || keys.pressed(KeyCode::KeyS) {
        da -= 1.0;
    }
    if keys.pressed(KeyCode::ArrowRight) || keys.pressed(KeyCode::KeyD) {
        dp += 1.0;
    }
    if keys.pressed(KeyCode::ArrowLeft) || keys.pressed(KeyCode::KeyA) {
        dp -= 1.0;
    }
    let mut pad_keys = vec![];
    for pad in &pads {
        let s = pad.left_stick();
        if s.length() > 0.2 {
            da += s.y as f64;
            dp += s.x as f64;
        }
        if pad.just_pressed(GamepadButton::DPadUp) {
            pad_keys.push(KeyCode::ArrowUp);
        }
        if pad.just_pressed(GamepadButton::DPadDown) {
            pad_keys.push(KeyCode::ArrowDown);
        }
        if pad.just_pressed(GamepadButton::DPadLeft) {
            pad_keys.push(KeyCode::ArrowLeft);
        }
        if pad.just_pressed(GamepadButton::DPadRight) {
            pad_keys.push(KeyCode::ArrowRight);
        }
        if pad.just_pressed(GamepadButton::South) {
            pad_keys.push(KeyCode::Enter);
        }
        if pad.just_pressed(GamepadButton::North) {
            pad_keys.push(KeyCode::KeyR);
        }
        if pad.just_pressed(GamepadButton::West) {
            pad_keys.push(KeyCode::KeyL);
        }
        if pad.just_pressed(GamepadButton::East) && g.screen == Screen::Select {
            pad_keys.push(KeyCode::Backspace);
        }
    }
    for k in pad_keys {
        // The select grid moves with the d-pad; in play the d-pad nudges the aim instead.
        if g.screen == Screen::Play && matches!(k, KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight) {
            continue;
        }
        g.key(k);
    }
    if g.screen == Screen::Select {
        // Keyboard arrows on the select grid arrive through `keydown` (just pressed); nothing held.
        return;
    }
    if g.screen == Screen::Play && g.game.phase == Phase::Aiming && g.drag.is_none() && (da != 0.0 || dp != 0.0) {
        g.angle = (g.angle + da * dt * 0.9).clamp(core::ANGLE_MIN, core::ANGLE_MAX);
        g.power = (g.power + dp * dt * 0.6).clamp(0.0, 1.0);
    }
}

/// One finger (or the mouse): press anywhere and pull back to aim, let go to fire; a tap while a shot plays skips ahead.
#[allow(clippy::too_many_arguments)]
fn pointer_input(
    mut g: ResMut<CannonGame>,
    touches: Res<Touches>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    area: Res<SafeArea>,
    state: Res<crate::shell::AppState>,
    hud: Res<ArcadeHud>,
    time: Res<Time>,
) {
    let Ok(window) = windows.single() else { return };
    let size = window.size();
    if *state != crate::shell::AppState::Playing || g.screen != Screen::Play || hud.results.is_some() {
        g.drag = None;
        return;
    }
    let pause = crate::touch::pause_rect(size, area.right, area.top).inflate(8.0);
    let full = (size.x.min(size.y) * 0.36).max(110.0);
    let now = g.t;
    let aiming = g.game.phase == Phase::Aiming;
    // Presses.
    let mut pressed: Option<(Vec2, Option<u64>)> = None;
    for t in touches.iter_just_pressed() {
        if !pause.contains(t.position()) {
            pressed = Some((t.position(), Some(t.id())));
        }
    }
    if pressed.is_none() && mouse.just_pressed(MouseButton::Left) {
        if let Some(p) = window.cursor_position() {
            if !pause.contains(p) {
                pressed = Some((p, None));
            }
        }
    }
    if let Some((p, id)) = pressed {
        if aiming {
            if g.drag.is_none() {
                g.drag = Some(Drag { start: p, cur: p, touch: id, t: now });
            }
        } else if g.game.phase == Phase::Flying && g.game.shot_t > 0.4 {
            g.fast = true;
        }
    }
    let Some(mut d) = g.drag else {
        let _ = time;
        return;
    };
    // Moves and release.
    let (cur, released) = match d.touch {
        Some(id) => match touches.get_pressed(id) {
            Some(t) => (t.position(), false),
            None => (touches.iter_just_released().chain(touches.iter_just_canceled()).find(|t| t.id() == id).map_or(d.cur, |t| t.position()), true),
        },
        None => (window.cursor_position().unwrap_or(d.cur), !mouse.pressed(MouseButton::Left)),
    };
    d.cur = cur;
    g.drag = Some(d);
    if let Some((a, p)) = aim_from_drag(d.start, d.cur, full) {
        g.angle = a;
        g.power = p;
    }
    if released {
        let pulled = (d.start - d.cur).length();
        g.drag = None;
        if aiming && pulled >= 24.0 {
            g.fire();
        }
    }
}

// -------------------------------------------------------------------------------------------------
// The view
// -------------------------------------------------------------------------------------------------

#[derive(Component)]
struct Piece;
#[derive(Component)]
struct AimDot(usize);
#[derive(Component)]
struct Barrel;
#[derive(Component)]
struct Fading {
    t: f32,
    life: f32,
    grow: f32,
    base: f32,
}

/// Materials and meshes, made once per visit.
#[derive(Resource)]
struct CannonLook {
    mats: HashMap<&'static str, Handle<StandardMaterial>>,
    meshes: HashMap<(i32, i32, i32), Handle<Mesh>>,
    dot: Handle<Mesh>,
    dot_mat: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
struct ViewState {
    bodies: HashMap<usize, Entity>,
    tilt: HashMap<usize, f32>,
    scenery: bool,
    level: Option<usize>,
}

const GOOMBA_MODEL: &str = "actors/goomba/goomba_geo.glb";
const BOMB_MODEL: &str = "actors/bobomb/black_bobomb_geo.glb";
const BARREL_MODEL: &str = "actors/cannon_barrel/cannon_barrel_geo.glb";
const BASE_MODEL: &str = "actors/cannon_base/cannon_base_geo.glb";
const BOOM_MODEL: &str = "actors/explosion/explosion_geo.glb";

fn mat_key(m: Material) -> &'static str {
    match m {
        Material::Wood => "wood",
        Material::Stone => "stone",
        Material::Ice => "ice",
    }
}

fn look_mats(assets: &AssetServer, root: &AssetRoot, materials: &mut Assets<StandardMaterial>) -> HashMap<&'static str, Handle<StandardMaterial>> {
    let mut out = HashMap::new();
    let mut add = |key: &'static str, tex: &str, tint: Color, emissive: LinearRgba| {
        let map = super::textures::load_texture(assets, root, tex);
        let base = if map.is_some() { tint } else { super::textures::fallback(tex, tint) };
        out.insert(key, materials.add(StandardMaterial { base_color: base, base_color_texture: map, perceptual_roughness: 0.85, emissive, ..default() }));
    };
    add("wood", "planks", Color::srgb(1.05, 0.95, 0.85), LinearRgba::BLACK);
    add("stone", "stone", Color::srgb(0.92, 0.92, 0.98), LinearRgba::BLACK);
    add("ice", "whiteBrick", Color::srgb(0.62, 0.86, 1.0), LinearRgba::rgb(0.05, 0.12, 0.2));
    add("lawn", "grassTop", Color::WHITE, LinearRgba::BLACK);
    add("dirt", "grassEdge", Color::WHITE, LinearRgba::BLACK);
    add("ledge", "dirt", Color::srgb(1.0, 0.95, 0.9), LinearRgba::BLACK);
    add("lift", "metalPlate", Color::srgb(1.0, 0.9, 0.55), LinearRgba::rgb(0.08, 0.06, 0.0));
    out
}

#[allow(clippy::too_many_arguments)]
fn sync_view(
    mut commands: Commands,
    mut g: ResMut<CannonGame>,
    look: Option<ResMut<CannonLook>>,
    view: Option<ResMut<ViewState>>,
    assets: Res<AssetServer>,
    root: Res<AssetRoot>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut parts: ParamSet<(Query<&mut Transform, With<Piece>>, Query<(&AimDot, &mut Transform, &mut Visibility)>, Query<&mut Transform, With<Barrel>>)>,
) {
    let (Some(mut look), Some(mut view)) = (look, view) else {
        let mats = look_mats(&assets, &root, &mut materials);
        let dot = meshes.add(Sphere::new(0.09).mesh().ico(2).unwrap());
        let dot_mat = materials.add(StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.92), unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
        commands.insert_resource(CannonLook { mats, meshes: HashMap::new(), dot, dot_mat });
        commands.insert_resource(ViewState::default());
        return;
    };
    let alpha = fixed.overstep_fraction();
    if !view.scenery {
        view.scenery = true;
        spawn_scenery(&mut commands, &mut look, &mut meshes, &assets, &root);
    }
    if g.rebuild || view.level != Some(g.game.level) || g.game.world.bodies.len() < view.bodies.keys().copied().max().map_or(0, |k| k + 1) {
        for (_, e) in view.bodies.drain() {
            if let Ok(mut ec) = commands.get_entity(e) {
                ec.despawn();
            }
        }
        view.tilt.clear();
        view.level = Some(g.game.level);
        g.rebuild = false;
    }
    let g = &*g;
    // Spawn what is new, drop what is gone.
    let bodies = &g.game.world.bodies;
    for (i, b) in bodies.iter().enumerate() {
        let have = view.bodies.get(&i).copied();
        if !b.alive {
            if let Some(e) = have {
                if let Ok(mut ec) = commands.get_entity(e) {
                    ec.despawn();
                }
                view.bodies.remove(&i);
            }
            continue;
        }
        if have.is_some() || b.kind == Kind::Mario {
            continue;
        }
        let e = spawn_body(&mut commands, &mut look, &mut meshes, &assets, &root, b);
        view.bodies.insert(i, e);
    }
    // Poses.
    let dt = time.delta_secs().min(0.1);
    let mut placed: Vec<(Entity, Transform)> = vec![];
    let ViewState { bodies: live, tilt: tilts, .. } = &mut *view;
    for (&i, &e) in live.iter() {
        let b = &bodies[i];
        let (pos, angle) = g.pose(i, alpha);
        let tf = match (b.kind, b.shape) {
            (Kind::Foe(kind), Shape::Circle { r }) => {
                // A foe shows its tumble while it rolls and stands back up when it settles.
                let fast = b.vel.len() > 0.6 || b.w.abs() > 1.5;
                let tilt = tilts.entry(i).or_insert(0.0);
                let target = if fast { angle as f32 } else { 0.0 };
                *tilt += (target - *tilt) * (dt * if fast { 30.0 } else { 5.0 }).min(1.0);
                let s = foe_scale(kind, r);
                let base = at(pos, 0.0) - Vec3::Y * (r * UNIT) as f32 * SCALE;
                let yaw = if kind == FoeKind::Goomba { -0.55 } else { -0.8 };
                Transform::from_translation(base).with_rotation(Quat::from_rotation_z(*tilt) * Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(s))
            }
            _ => Transform::from_translation(at(pos, 0.0)).with_rotation(Quat::from_rotation_z(angle as f32)),
        };
        placed.push((e, tf));
    }
    let mut q = parts.p0();
    for (e, tf) in placed {
        if let Ok(mut t) = q.get_mut(e) {
            *t = tf;
        }
    }
    // The barrel follows the aim (or the shot's angle).
    for mut t in parts.p2().iter_mut() {
        *t = barrel_transform(g.angle);
    }
    // The dotted aim preview.
    let show = g.screen == Screen::Play && g.game.phase == Phase::Aiming && g.results.is_none();
    let dots = core::preview(g.angle, g.power, 0.42 + 0.18 * g.power, 14);
    let pulse = (time.elapsed_secs() * 4.0).sin() * 0.12;
    for (d, mut t, mut v) in parts.p1().iter_mut() {
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
        if let Some(p) = dots.get(d.0) {
            let k = 1.0 - d.0 as f32 / 16.0;
            t.translation = at(*p, 0.55);
            t.scale = Vec3::splat((k + pulse) * (0.8 + 0.6 * g.power as f32));
        }
    }
}

fn foe_scale(kind: FoeKind, r: f64) -> f32 {
    // Native model heights: a Goomba is about 80 units tall at scale 1, a Bob-omb about 105.
    let native = if kind == FoeKind::Goomba { 72.0 } else { 98.0 };
    (2.0 * r * UNIT) as f32 / native * 1.05
}

/// The cannon models' scale: the barrel reaches [`core::BARREL`] past the pivot, the base stands on the lawn.
const CANNON_SCALE: f32 = 0.62;

fn barrel_transform(angle: f64) -> Transform {
    // The barrel model points its mouth up +Y (2.36 m long at scale 1): tip it forward to the aim.
    let pivot = at(core::CANNON_PIVOT, 0.0);
    Transform::from_translation(pivot).with_rotation(Quat::from_rotation_z(angle as f32 - std::f32::consts::FRAC_PI_2)).with_scale(Vec3::splat(CANNON_SCALE))
}

fn box_mesh(look: &mut CannonLook, meshes: &mut Assets<Mesh>, w: f64, h: f64, depth: f64) -> Handle<Mesh> {
    let key = ((w * 100.0).round() as i32, (h * 100.0).round() as i32, (depth * 100.0).round() as i32);
    look.meshes.entry(key).or_insert_with(|| meshes.add(super::textures::tiled_box([w * UNIT, h * UNIT, depth * UNIT], 100.0))).clone()
}

fn spawn_body(commands: &mut Commands, look: &mut CannonLook, meshes: &mut Assets<Mesh>, assets: &AssetServer, root: &AssetRoot, b: &core::Body) -> Entity {
    match (b.kind, b.shape) {
        (Kind::Foe(kind), _) => {
            let model = if kind == FoeKind::Goomba { GOOMBA_MODEL } else { BOMB_MODEL };
            let mut ec = crate::render::object_view::spawn_model(commands, assets, root, model, true);
            ec.insert((XpEntity, Piece));
            ec.id()
        }
        (Kind::Block(m), Shape::Box { hw, hh }) => {
            let mesh = box_mesh(look, meshes, hw * 2.0, hh * 2.0, 1.0);
            commands.spawn((XpEntity, Piece, Mesh3d(mesh), MeshMaterial3d(look.mats[mat_key(m)].clone()), Transform::default())).id()
        }
        (Kind::Static, Shape::Box { hw, hh }) => {
            // A grassy ledge: earth with a lawn on top.
            let mesh = box_mesh(look, meshes, hw * 2.0, hh * 2.0, 3.0);
            let lawn = box_mesh(look, meshes, hw * 2.0 + 0.1, 0.12, 3.1);
            let e = commands.spawn((XpEntity, Piece, Mesh3d(mesh), MeshMaterial3d(look.mats["ledge"].clone()), Transform::default())).id();
            let top = commands.spawn((Mesh3d(lawn), MeshMaterial3d(look.mats["lawn"].clone()), Transform::from_xyz(0.0, (hh * UNIT) as f32 * SCALE, 0.0))).id();
            commands.entity(e).add_child(top);
            e
        }
        (Kind::Platform, Shape::Box { hw, hh }) => {
            let mesh = box_mesh(look, meshes, hw * 2.0, hh * 2.0, 1.4);
            commands.spawn((XpEntity, Piece, Mesh3d(mesh), MeshMaterial3d(look.mats["lift"].clone()), Transform::default())).id()
        }
        _ => commands.spawn((XpEntity, Piece, Transform::default(), Visibility::Hidden)).id(),
    }
}

fn spawn_scenery(commands: &mut Commands, look: &mut CannonLook, meshes: &mut Assets<Mesh>, assets: &AssetServer, root: &AssetRoot) {
    // The lawn the forts stand on: a long grassy slab in the field, deep enough to read as ground.
    let (x0, x1) = (-16.0, 48.0);
    let slab = box_mesh(look, meshes, x1 - x0, 3.0, 5.0);
    commands.spawn((XpEntity, Mesh3d(slab), MeshMaterial3d(look.mats["dirt"].clone()), Transform::from_translation(at(v2((x0 + x1) / 2.0, -1.62), 0.0))));
    let top = box_mesh(look, meshes, x1 - x0, 0.24, 5.1);
    commands.spawn((XpEntity, Mesh3d(top), MeshMaterial3d(look.mats["lawn"].clone()), Transform::from_translation(at(v2((x0 + x1) / 2.0, -0.12), 0.0))));
    // The cannon.
    if root.exists(BASE_MODEL) {
        commands.spawn((XpEntity, crate::render::scene(assets, BASE_MODEL), Transform::from_translation(at(v2(0.0, 1.01 * CANNON_SCALE as f64), 0.0)).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::splat(CANNON_SCALE)), Visibility::Inherited));
    }
    if root.exists(BARREL_MODEL) {
        commands.spawn((XpEntity, Barrel, crate::render::scene(assets, BARREL_MODEL), barrel_transform(0.6), Visibility::Inherited));
    }
    for i in 0..14 {
        commands.spawn((XpEntity, AimDot(i), Mesh3d(look.dot.clone()), MeshMaterial3d(look.dot_mat.clone()), Transform::default(), Visibility::Hidden));
    }
}

/// Sounds, particles, blasts and the camera kick for the core's events.
#[allow(clippy::too_many_arguments)]
fn effects(mut commands: Commands, mut g: ResMut<CannonGame>, mut particles: ResMut<crate::fx::particles::Particles>, mut cues: MessageWriter<crate::audio::SfxCue>, assets: Res<AssetServer>, root: Res<AssetRoot>, time: Res<Time>, mut fading: Query<(Entity, &mut Fading, &mut Transform)>) {
    use crate::audio::SfxCue;
    use crate::fx::particles::BurstOptions;
    let dt = time.delta_secs().min(0.1);
    for (e, mut f, mut t) in &mut fading {
        f.t += dt;
        let k = (f.t / f.life).min(1.0);
        t.scale = Vec3::splat(f.base * (1.0 + f.grow * k) * (1.0 - k * k * 0.9));
        if f.t >= f.life {
            commands.entity(e).despawn();
        }
    }
    let events = std::mem::take(&mut g.events);
    let mut impacts = 0;
    for e in events {
        match e {
            Event::Fire { pos, .. } => {
                cues.write(SfxCue::Effect { kind: "cannon_fire", pos: Some(world(pos, 0.0)) });
                particles.burst(world(pos, 0.0), BurstOptions { color: 0xf0f0f0, count: 18, speed: 140.0, life: 0.6, gravity: -40.0, size: 28.0, upward: 40.0, spread: 1.0 });
            }
            Event::Impact { pos, speed, mat } => {
                impacts += 1;
                if impacts <= 2 {
                    let p = world(pos, 0.0);
                    if speed > 6.0 {
                        cues.write(SfxCue::Effect { kind: "bonk", pos: Some(p) });
                    } else if mat.is_some() {
                        cues.write(SfxCue::Effect { kind: "land", pos: Some(p) });
                    }
                    particles.burst(p, BurstOptions { color: 0xd8c8a0, count: 5, speed: 90.0, life: 0.35, gravity: 300.0, size: 12.0, upward: 60.0, spread: 1.0 });
                }
            }
            Event::Break { pos, mat, .. } => {
                let color = match mat {
                    Material::Wood => 0xb07a40,
                    Material::Stone => 0xa8a8b0,
                    Material::Ice => 0xb8e8ff,
                };
                let p = world(pos, 0.0);
                particles.burst(p, BurstOptions { color, count: 22, speed: 260.0, life: 0.8, gravity: 900.0, size: 22.0, upward: 200.0, spread: 1.0 });
                cues.write(SfxCue::Effect { kind: "break_box", pos: Some(p) });
            }
            Event::FoeDown { pos, kind, cause, .. } => {
                let p = world(pos, 0.0);
                particles.sparks(p, 14);
                particles.burst(p, BurstOptions { color: 0xfff0c0, count: 12, speed: 160.0, life: 0.5, gravity: -60.0, size: 30.0, upward: 80.0, spread: 1.0 });
                if kind == FoeKind::Goomba {
                    cues.write(SfxCue::Effect { kind: if cause == Cause::Mario { "stomp" } else { "kick" }, pos: Some(p) });
                }
                cues.write(SfxCue::Effect { kind: "coin", pos: Some(p) });
            }
            Event::Boom { pos } => {
                let p = world(pos, 0.0);
                cues.write(SfxCue::Effect { kind: "explosion", pos: Some(p) });
                particles.burst(p, BurstOptions { color: 0xff9a30, count: 30, speed: 420.0, life: 0.7, gravity: 200.0, size: 40.0, upward: 160.0, spread: 1.0 });
                particles.burst(p, BurstOptions { color: 0x505050, count: 16, speed: 160.0, life: 1.1, gravity: -80.0, size: 50.0, upward: 60.0, spread: 1.0 });
                if root.exists(BOOM_MODEL) {
                    commands.spawn((XpEntity, crate::render::scene(&assets, BOOM_MODEL), Transform::from_translation(to_bevy(p)).with_scale(Vec3::splat(1.6)), Visibility::Inherited, Fading { t: 0.0, life: 0.45, grow: 1.4, base: 1.6 }));
                }
            }
            Event::MarioOut { pos } => {
                particles.burst(world(pos, 0.0), BurstOptions { color: 0xffffff, count: 14, speed: 120.0, life: 0.5, gravity: -40.0, size: 26.0, upward: 60.0, spread: 1.0 });
            }
            Event::Cleared => {
                cues.write(SfxCue::Effect { kind: "star", pos: None });
            }
            Event::Failed => {
                cues.write(SfxCue::Effect { kind: "hurt", pos: None });
            }
            _ => {}
        }
    }
    g.shake = (g.shake - dt * 2.5).max(0.0);
}

/// Frame the stage for the window's shape (and the flying hero when he goes high), seen side-on from the south.
/// How far right and how high a fort reaches as built (metres), so the camera can come in close on the small ones.
pub fn fort_extent(game: &Game) -> (f64, f64) {
    let (mut right, mut top) = (0.0f64, 0.0f64);
    for b in &game.world.bodies {
        let big = matches!(b.shape, Shape::Box { hw, .. } if hw > 20.0);
        if b.kind == Kind::Mario || big {
            continue;
        }
        let reach = match (b.kind, b.path) {
            (Kind::Platform, Some(p)) => p.amp.len(),
            _ => 0.0,
        };
        for c in b.corners() {
            let c = c - b.pos + b.home;
            right = right.max(c.x + reach);
            top = top.max(c.y + reach);
        }
    }
    (right, top)
}

fn camera(g: Res<CannonGame>, mut cam: ResMut<CameraOverride>, windows: Query<&Window, With<PrimaryWindow>>, fixed: Res<Time<Fixed>>, time: Res<Time>, mut smooth: Local<Option<[f64; 3]>>, mut extent: Local<Option<(usize, (f64, f64))>>) {
    let aspect = windows.single().map_or(1.6, |w| (w.width() / w.height().max(1.0)) as f64).max(0.5);
    let level = g.game.level;
    if extent.is_none_or(|(n, _)| n != level) {
        *extent = Some((level, fort_extent(&g.game)));
    }
    let (right, fort_top) = extent.map_or((FRAME_X[1], 8.0), |e| e.1);
    let (mut x0, mut x1) = (FRAME_X[0], (right + 2.5).clamp(FRAME_MIN_W, FRAME_X[1]));
    let mut top = FRAME_BOTTOM + ((x1 - x0) / aspect).max(fort_top + 3.5 - FRAME_BOTTOM).max(FRAME_MIN_H);
    if let Some(i) = g.game.mario {
        let (p, _) = g.pose(i, fixed.overstep_fraction());
        top = top.max(p.y + 2.5);
        x0 = x0.min(p.x - 2.5);
        x1 = x1.max(p.x + 2.5);
    }
    let h = top - FRAME_BOTTOM;
    let w = (x1 - x0).max(h * aspect);
    let h = w / aspect;
    let target = [(x0 + x1) / 2.0, FRAME_BOTTOM + h / 2.0, h / 2.0];
    let k = (time.delta_secs_f64() * 3.0).min(1.0);
    let s = smooth.get_or_insert(target);
    for a in 0..3 {
        s[a] += (target[a] - s[a]) * k;
    }
    let [cx, cy, half] = *s;
    let fov = 2.0 * (half * UNIT / CAM_DIST).atan().to_degrees();
    let shake = g.shake as f64 * 12.0;
    let t = g.t * 40.0;
    let jitter = DVec3::new(t.sin() * shake, (t * 1.3).cos() * shake, 0.0);
    let look = DVec3::from(world(v2(cx, cy), 0.0)) + jitter;
    let eye = look + DVec3::new(0.0, 0.0, CAM_DIST);
    cam.pose = Some(CamPose { eye, look, up: DVec3::Y, fov, near: 50.0, far: 40000.0 });
}

fn publish_hud(g: Res<CannonGame>, mut hud: ResMut<ArcadeHud>, touch: Res<crate::touch::TouchControls>, pads: Query<&Gamepad>) {
    hud.active = true;
    let game = &g.game;
    let touchy = touch.visible;
    let pad = pads.iter().next().is_some() && !touchy;
    if g.screen != Screen::Play {
        hud.corner = None;
        hud.right.clear();
        hud.center = None;
        hud.meter = None;
        hud.banner.clear();
        hud.sub.clear();
        hud.results = None;
        hud.intro = if g.screen == Screen::Intro { Some(intro_card(&g, touchy, pad)) } else { None };
        return;
    }
    hud.intro = None;
    hud.corner = Some(Stat::new(&format!("FORT {}", game.level + 1), game.info().name.to_uppercase(), Color::WHITE));
    hud.center = Some(Stat::new("SCORE", game.score().to_string(), GOLD_HI));
    hud.right = vec![Stat::new("SHOTS", game.shots_left.to_string(), if game.shots_left <= 1 { RED_HI } else { Color::WHITE }), Stat::new("FOES LEFT", game.foes_left().to_string(), CREAM)];
    hud.meter = (game.phase == Phase::Aiming).then(|| Meter { label: format!("POWER {}%", (g.power * 100.0).round()), frac: g.power as f32, color: if g.power > 0.8 { RED_HI } else { GOLD } });
    hud.left.clear();
    let (text, until, color) = &g.banner;
    if g.t < *until {
        hud.banner = text.clone();
        hud.banner_color = Some(*color);
    } else {
        hud.banner.clear();
    }
    hud.sub = if game.phase == Phase::Aiming && game.shots_left == game.shots_total && g.level_t < 6.0 && g.drag.is_none() {
        if touchy {
            "Drag back anywhere to aim, let go to fire".into()
        } else if pad {
            "Left stick: aim and power   A: fire".into()
        } else {
            "Drag back with the mouse, or arrows + SPACE".into()
        }
    } else if game.phase == Phase::Flying && game.shot_t > 1.0 && !g.fast {
        if touchy { "Tap to skip ahead".into() } else { "Click or SPACE to skip ahead".into() }
    } else {
        String::new()
    };
    hud.results = g.results.clone();
}

fn intro_card(g: &CannonGame, touch: bool, pad: bool) -> Intro {
    let k = |keys: &str, finger: &str, gamepad: &str| (if pad { gamepad } else if touch { finger } else { keys }).to_string();
    let next = first_open(&g.stars);
    Intro {
        kicker: "BOB-OMB BATTLEFIELD".into(),
        title: "CANNON SHOT".into(),
        goal: "Fire yourself at the forts and knock out every Goomba and Bob-omb.".into(),
        rows: vec![
            HelpRow::new(&k("DRAG", "DRAG", "STICK"), 0x3a4a8a, "AIM", "Pull back from the cannon: the angle aims, the length is the power."),
            HelpRow::new(&k("RELEASE", "LET GO", "A"), 0xd23a2a, "FIRE", "The dotted arc shows how the shot starts. Smash wood, chip stone, shatter ice."),
            HelpRow::new("BOOM", 0xb8860b, "BOB-OMBS", "Hit a Bob-omb and it blows up, throwing everything near it."),
            HelpRow::new("STARS", 0x2f8a4a, "SCORE", "Foes, fallen blocks and spare shots earn up to three stars."),
        ],
        goals_head: format!("FORTS  ({} of {} stars)", g.total_stars(), LEVELS.len() * 3),
        goals: LEVELS.iter().enumerate().take(3).map(|(i, l)| Goal { text: format!("{}  {}", l.name, star_marks(g.stars[i])), done: g.stars[i] > 0 }).collect(),
        note: format!("NEXT: FORT {} - {}", next + 1, LEVELS[next].name.to_uppercase()),
        buttons: vec![CardButton::new("PLAY", KeyCode::Space, ButtonKind::Gold), CardButton::new("FORTS", KeyCode::KeyL, ButtonKind::Blue)],
    }
}

fn star_marks(n: u8) -> String {
    match n {
        0 => "- - -".into(),
        n => format!("{} STAR{}", n, if n == 1 { "" } else { "S" }),
    }
}

// -------------------------------------------------------------------------------------------------
// Level select
// -------------------------------------------------------------------------------------------------

#[derive(Component)]
struct SelectRoot;
#[derive(Component)]
struct LevelTile(usize);
#[derive(Component)]
struct BackButton;

#[allow(clippy::too_many_arguments)]
fn level_select(
    mut commands: Commands,
    mut g: ResMut<CannonGame>,
    ui: Option<Res<UiAssets>>,
    area: Res<SafeArea>,
    windows: Query<&Window, With<PrimaryWindow>>,
    roots: Query<Entity, With<SelectRoot>>,
    tiles: Query<(&Interaction, &LevelTile), Changed<Interaction>>,
    back: Query<&Interaction, (Changed<Interaction>, With<BackButton>)>,
    mut bgs: Query<(&LevelTile, &mut BorderColor)>,
    state: Res<crate::shell::AppState>,
    mut built: Local<Option<(u32, usize, bool, [i32; 4])>>,
) {
    let Some(ui) = ui else { return };
    let a = ui.hud();
    let want = g.screen == Screen::Select && *state == crate::shell::AppState::Playing;
    let (w, h) = windows.single().map_or((1280.0, 800.0), |w| (w.width(), w.height()));
    let compact = h < 500.0;
    let key = (g.total_stars(), LEVELS.len(), compact, [area.left as i32, area.right as i32, area.top as i32, (w / 10.0) as i32]);
    if !want || *built != Some(key) {
        for e in &roots {
            commands.entity(e).despawn();
        }
        *built = None;
        if !want {
            return;
        }
    }
    if built.is_none() {
        *built = Some(key);
        spawn_select(&mut commands, &g, a, &area, w, h);
    }
    for (i, t) in &tiles {
        if *i == Interaction::Pressed {
            g.select = t.0;
            g.cmds.push(Cmd::Play(t.0));
        }
    }
    for i in &back {
        if *i == Interaction::Pressed {
            g.screen = Screen::Intro;
        }
    }
    for (t, mut b) in &mut bgs {
        let c = if t.0 == g.select { GOLD } else { NAVY };
        if b.top != c {
            *b = BorderColor::all(c);
        }
    }
}

fn spawn_select(commands: &mut Commands, g: &CannonGame, a: &UiAssets, area: &SafeArea, w: f32, h: f32) {
    let compact = h < 500.0;
    let cols = select_cols(w / h.max(1.0));
    let side = crate::touch::MARGIN_X.max(area.left).max(area.right);
    let avail = w - 2.0 * side - 24.0;
    let gap = if compact { 8.0 } else { 12.0 };
    let tile_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).min(200.0);
    let tile_h = if compact { 74.0 } else { 104.0 };
    let font = |f: &Handle<Font>, s: f32| crate::shell::theme::font(f, s);
    let root = commands
        .spawn((
            XpEntity,
            SelectRoot,
            GlobalZIndex(12),
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: Val::Px(if compact { 6.0 } else { 14.0 }), padding: UiRect { left: Val::Px(side), right: Val::Px(side), top: Val::Px(area.top.max(8.0)), bottom: Val::Px(area.bottom.max(8.0)) }, ..default() },
            BackgroundColor(Color::srgba(0.02, 0.05, 0.18, 0.62)),
        ))
        .id();
    commands.entity(root).with_children(|p| {
        p.spawn((Text::new("CANNON SHOT - PICK A FORT"), font(&a.display, if compact { 24.0 } else { 36.0 }), TextColor(GOLD), TextShadow { offset: Vec2::new(0.0, 3.0), color: NAVY }));
        p.spawn((Text::new(format!("{} of {} stars", g.total_stars(), LEVELS.len() * 3)), font(&a.body, if compact { 12.0 } else { 15.0 }), TextColor(CREAM)));
        p.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, column_gap: Val::Px(gap), row_gap: Val::Px(gap), width: Val::Px(tile_w * cols as f32 + gap * (cols as f32 - 1.0) + 2.0), ..default() }).with_children(|grid| {
            for (i, lv) in LEVELS.iter().enumerate() {
                let open = g.unlocked(i);
                let stars = g.stars[i];
                let bg = if !open { hex(0x2a2f48) } else if stars > 0 { hex(0x2c6a3a) } else { hex(0x2f5fc8) };
                grid.spawn((
                    Button,
                    LevelTile(i),
                    Node { width: Val::Px(tile_w), height: Val::Px(tile_h), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: Val::Px(2.0), border: UiRect::all(Val::Px(3.0)), ..default() },
                    BackgroundColor(bg),
                    BorderColor::all(NAVY),
                    BorderRadius::all(Val::Px(10.0)),
                ))
                .with_children(|t| {
                    t.spawn((Text::new(format!("{}", i + 1)), font(&a.display, if compact { 22.0 } else { 32.0 }), TextColor(if open { Color::WHITE } else { hex(0x7a80a0) }), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY }));
                    t.spawn((Text::new(if open { lv.name.to_uppercase() } else { "LOCKED".into() }), font(&a.body, if compact { 10.0 } else { 13.0 }), TextColor(if open { CREAM } else { hex(0x7a80a0) })));
                    t.spawn(Node { column_gap: Val::Px(2.0), ..default() }).with_children(|row| {
                        for s in 0..3u8 {
                            let lit = s < stars;
                            row.spawn((ImageNode { image: a.star.clone(), color: if lit { Color::WHITE } else { Color::srgba(0.1, 0.12, 0.25, 0.7) }, ..default() }, Node { width: Val::Px(if compact { 13.0 } else { 18.0 }), height: Val::Px(if compact { 13.0 } else { 18.0 }), ..default() }));
                        }
                    });
                });
            }
        });
        p.spawn((Button, BackButton, Node { padding: UiRect::axes(Val::Px(22.0), Val::Px(if compact { 4.0 } else { 8.0 })), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(hex(0x1b3a8a)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(10.0)))).with_children(|b| {
            b.spawn((Text::new("BACK"), font(&a.display, if compact { 16.0 } else { 20.0 }), TextColor(Color::WHITE)));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulling_back_aims_forward_and_up() {
        let s = Vec2::new(200.0, 200.0);
        // Pull straight left: a flat shot.
        let (a, p) = aim_from_drag(s, s + Vec2::new(-100.0, 0.0), 200.0).unwrap();
        assert!(a.abs() < 1e-6 && (p - 0.5).abs() < 1e-6);
        // Pull down and left: aims up and right.
        let (a, _) = aim_from_drag(s, s + Vec2::new(-100.0, 100.0), 200.0).unwrap();
        assert!((a - std::f64::consts::FRAC_PI_4).abs() < 1e-6);
        // Beyond the full length the power is capped; a tiny wiggle is no aim.
        assert_eq!(aim_from_drag(s, s + Vec2::new(-900.0, 0.0), 200.0).unwrap().1, 1.0);
        assert!(aim_from_drag(s, s + Vec2::new(2.0, 2.0), 200.0).is_none());
        // Pulling forward clamps to the flattest angle rather than firing backwards.
        let (a, _) = aim_from_drag(s, s + Vec2::new(100.0, -50.0), 200.0).unwrap();
        assert!(a <= core::ANGLE_MAX && a >= core::ANGLE_MIN);
    }

    #[test]
    fn levels_unlock_in_order_and_a_clear_saves_stars() {
        std::env::remove_var("JUMPMAN_CANNON_STARS");
        let mut g = CannonGame::new();
        g.save = false;
        g.stars = vec![0; LEVELS.len()];
        assert!(g.unlocked(0) && !g.unlocked(1));
        // Play level 1 with the bot's aim until it ends.
        g.start_level(0);
        while !matches!(g.game.phase, Phase::Done { .. }) {
            let (a, p) = core::bot_shot(&g.game, 10, 6);
            g.angle = a;
            g.power = p;
            g.fire();
            g.game.finish_shot();
        }
        g.finish();
        assert!(g.stars[0] >= 1, "a cleared fort earns stars");
        assert!(g.unlocked(1), "the next fort opens");
        assert!(!g.unlocked(2));
        let r = g.results.as_ref().unwrap();
        assert_eq!(r.title, "FORT CLEARED!");
        assert_eq!(first_open(&g.stars), 1);
    }

    #[test]
    fn the_stage_frames_every_level_on_a_phone() {
        // Every block and foe of every fort stands inside the part of the stage a phone in landscape shows.
        for n in 0..LEVELS.len() {
            let g = Game::new(n);
            for b in &g.game_bodies() {
                for c in b.corners() {
                    assert!(c.x > FRAME_X[0] + 0.5 && c.x < FRAME_X[1] - 0.5, "fort {}: a piece at x {:.1} is off screen", n + 1, c.x);
                    assert!(c.y < FRAME_BOTTOM + (FRAME_X[1] - FRAME_X[0]) / (844.0 / 390.0) - 1.0, "fort {}: a piece at y {:.1} is too high for a phone", n + 1, c.y);
                }
            }
        }
    }

    trait Bodies {
        fn game_bodies(&self) -> Vec<core::Body>;
    }
    impl Bodies for Game {
        fn game_bodies(&self) -> Vec<core::Body> {
            self.world.bodies.iter().filter(|b| matches!(b.kind, Kind::Block(_) | Kind::Foe(_) | Kind::Platform)).cloned().collect()
        }
    }
}
