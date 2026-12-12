//! Pocket Arcade. The board, 3D actors and touch input share a single coordinate system.
//! The experiment owns its session, including any held gesture, through pause and exit.
mod art;
mod chain;
mod dive;
mod echo;
mod hook;
mod scene;
mod snow;
mod star;
mod voyage;
mod world;
use super::{store, Experiment, ExperimentId, ExperimentSlot, Host};
use crate::{
    safe_area::SafeArea,
    shell::AppState,
    touch::{pause_rect, TouchControls},
};
use art::*;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::PrimaryWindow,
};
use scene::Scene;

fn run_seed() -> u64 {
    std::env::var("JUMPMAN_ARCADE_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64))
}

#[derive(Default, Clone, Copy)]
struct Input {
    point: Option<(f32, f32)>,
    origin: Option<(f32, f32)>,
    press: bool,
    lift: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    held: bool,
    dir: Option<(i32, i32)>,
    accept: bool,
    choice: Option<usize>,
}
impl Input {
    fn hit(self, r: R) -> bool {
        self.press && self.origin.or(self.point).is_some_and(|(x, y)| r.contains(x, y))
    }
}
#[derive(Default)]
struct Fx {
    time: f32,
    score: u32,
    summary: String,
    hero: crate::characters::Character,
    end: Option<bool>,
    cue: Option<&'static str>,
    ambience: Option<&'static str>,
    sparks: Vec<(i32, i32, Rgba, f32)>,
}
impl Fx {
    fn burst(&mut self, x: i32, y: i32, c: Rgba) {
        self.sparks.push((x, y, c, self.time));
        self.cue = Some(if c == ROSE { "bonk" } else { "coin" });
    }
    fn draw(&mut self, f: &mut Fb) {
        self.sparks.retain(|&(_, _, _, at)| self.time - at < 0.36);
        for &(x, y, c, at) in &self.sparks {
            let age = (self.time - at) / 0.36;
            for i in 0..10 {
                let a = i as f32 * 2.4;
                let d = age * (18. + (i % 3) as f32 * 11.);
                star(f, x + (d * a.sin()) as i32, y + (d * a.cos() + age * age * 13.) as i32, (3. * (1. - age)) as i32, c)
            }
        }
    }
}
trait Play: Send + Sync {
    fn tick(&mut self, dt: f32, input: Input, fx: &mut Fx);
    fn paint(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene);
    fn cancel(&mut self) {}
    fn restart(&mut self) -> bool {
        false
    }
}
#[derive(Resource)]
struct Session {
    id: ExperimentId,
    game: Box<dyn Play>,
    fx: Fx,
    best: u32,
    ended_at: f32,
    pointer: Option<u64>,
    canvas: Fb,
    scene: Scene,
}
impl Session {
    fn new(id: ExperimentId) -> Self {
        let game: Box<dyn Play> = match id {
            ExperimentId::Starbreaker => Box::new(star::Breaker::new()),
            ExperimentId::EchoHeist => Box::new(echo::Vault::new()),
            ExperimentId::DungeonChain => Box::new(chain::Dungeon::new()),
            ExperimentId::TreasureDive => Box::new(dive::Dive::new()),
            ExperimentId::Skyhook => Box::new(hook::Skyhook::new()),
            ExperimentId::Avalanche => Box::new(snow::Run::new()),
            _ => unreachable!(),
        };
        Self {
            id,
            game,
            fx: Fx::default(),
            best: store::get_f64(id.key()).unwrap_or(0.) as u32,
            ended_at: 0.,
            pointer: None,
            canvas: Fb::new(640, 320),
            scene: Scene::default(),
        }
    }
    fn advance(&mut self, dt: f32, i: Input) {
        self.fx.time += dt;
        if self.fx.end.is_some() {
            if (i.press || i.accept) && self.fx.time - self.ended_at > 0.42 {
                if self.game.restart() {
                    self.fx = Fx { hero: self.fx.hero, ..Default::default() };
                    self.pointer = None;
                    return;
                }
                let mut next = Self::new(self.id);
                next.fx.hero = self.fx.hero;
                std::mem::swap(&mut next.scene, &mut self.scene);
                *self = next;
            }
            return;
        }
        self.game.tick(dt, i, &mut self.fx);
        if let Some(won) = self.fx.end {
            self.ended_at = self.fx.time;
            self.fx.cue = Some(if won { "star_sound" } else { "bonk" });
            if self.fx.score > self.best {
                self.best = self.fx.score;
                store::set(self.id.key(), serde_json::json!(self.best));
            }
        }
    }
    fn render(&mut self) {
        let f = &mut self.canvas;
        self.scene.clear();
        self.game.paint(f, &self.fx, &mut self.scene);
        self.fx.draw(self.scene.world.hud.as_mut().unwrap_or(f));
        if let Some(won) = self.fx.end {
            self.scene.clear();
            rect(f, 0, 0, 640, 320, with_alpha(INK, 148));
            panel(f, R::new(130, 72, 380, 176), if won { GOLD } else { ROSE });
            label(f, 320, 91, &self.id.title().to_uppercase(), 2, ICE);
            label(f, 320, 121, if won { "VICTORY!" } else { "GAME OVER" }, 4, if won { GOLD } else { ROSE });
            label(f, 320, 169, &format!("SCORE {}   BEST {}", self.fx.score, self.best), 2, PAPER);
            if !self.fx.summary.is_empty() {
                label(f, 320, 191, &self.fx.summary, 1, GOLD);
            }
            label(f, 320, 210, "TAP TO PLAY AGAIN", 2, ICE);
        }
    }
}
#[derive(Component)]
struct Screen;
pub(super) struct Arcade(pub ExperimentId);
impl Experiment for Arcade {
    fn id(&self) -> ExperimentId {
        self.0
    }
    fn replaces_course(&self) -> bool {
        true
    }
    fn freezes_player(&self) -> bool {
        true
    }
    fn enter(&mut self, host: &mut Host) {
        host.set_player_visible(false);
        host.hud.clear();
        let mut session = Session::new(self.0);
        session.scene.select(host.character);
        session.fx.hero = host.character;
        host.commands.insert_resource(session);
        host.spawn((
            GlobalZIndex(34),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
            BackgroundColor(Color::srgb_u8(16, 15, 41)),
        ));
        host.spawn((Screen, GlobalZIndex(35), Node { position_type: PositionType::Absolute, ..default() }, ImageNode::default()));
    }
    fn exit(&mut self, host: &mut Host) {
        host.set_player_visible(true);
        host.commands.remove_resource::<Session>();
    }
    fn debug(&self) -> String {
        self.0.title().to_string()
    }
}
pub(super) struct ArcadePlugin;
impl Plugin for ArcadePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, overlay.after(bevy::input::InputSystems)).add_systems(
            Update,
            (play, scene::sync, world::present).chain().after(super::run_frame).before(super::foes_view::sync_foes),
        );
    }
}
fn overlay(session: Option<Res<Session>>, mut tc: ResMut<TouchControls>, mut owned: Local<bool>) {
    let on = session.is_some();
    if on || *owned {
        tc.hide_pad = on;
        tc.suppress = on;
    }
    *owned = on;
}
fn play(
    session: Option<ResMut<Session>>,
    slot: Res<ExperimentSlot>,
    mut screens: Query<(&mut ImageNode, &mut Node), With<Screen>>,
    state: Res<AppState>,
    windows: Query<&Window, With<PrimaryWindow>>,
    area: Res<SafeArea>,
    touches: Res<Touches>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
    mut cues: MessageWriter<crate::audio::SfxCue>,
    listener: Query<&GlobalTransform, With<crate::camera::MainCamera>>,
) {
    let (Some(mut s), Ok(win), Ok((mut image, mut node))) = (session, windows.single(), screens.single_mut()) else { return };
    if slot.id != Some(s.id) {
        return;
    }
    if *state != AppState::Playing {
        s.pointer = None;
        s.game.cancel();
        return;
    }
    let size = win.size();
    if size.min_element() <= 0. {
        return;
    }
    let scale = (size.x / 640.).min(size.y / 320.);
    let half = Vec2::new(320., 160.);
    let margin = (size * 0.5 - half * scale) / size * 100.;
    node.width = percent(100. - 2. * margin.x);
    node.left = percent(margin.x);
    node.height = percent(100. - 2. * margin.y);
    node.top = percent(margin.y);
    let pause = pause_rect(size, area.right, area.top);
    let mut i = Input::default();
    // A quick lift and re-press can land in the same frame. Start the
    // replacement drag at its own origin instead of dropping its press.
    if s.id == ExperimentId::TreasureDive
        && s.pointer.is_some_and(|id| touches.just_released(id))
        && touches.iter().any(|t| touches.just_pressed(t.id()) && !pause.contains(t.start_position()))
    {
        s.pointer = None;
    }
    let mut feed = |id: u64, start: Vec2, p: Vec2, down: bool, up: bool| {
        let pos = (p - size * 0.5) / scale + half;
        if down && s.pointer.is_none() {
            s.pointer = Some(id);
            i.origin = Some(((start - size * 0.5) / scale + half).into());
            i.press = true
        }
        if s.pointer == Some(id) {
            i.point = Some((pos.x, pos.y));
            if up {
                s.pointer = None;
                i.lift = true
            }
        }
        if !up && s.id != ExperimentId::TreasureDive {
            if pos.x < 320. {
                i.left = true
            } else {
                i.right = true
            }
        }
    };
    for t in touches.iter().chain(touches.iter_just_released()) {
        if !pause.contains(t.start_position()) {
            feed(t.id(), t.start_position(), t.position(), touches.just_pressed(t.id()), touches.just_released(t.id()));
        }
    }
    if let Some(p) = win.cursor_position() {
        let b = MouseButton::Left;
        if mouse.pressed(b) || mouse.just_released(b) {
            feed(u64::MAX, p, p, mouse.just_pressed(b), mouse.just_released(b))
        }
    }
    if touches.iter_just_canceled().next().is_some()
        || (!mouse.pressed(MouseButton::Left) && !i.lift && touches.iter().next().is_none() && s.pointer.is_some())
    {
        s.pointer = None;
        s.game.cancel();
        return;
    }
    if s.id == ExperimentId::Skyhook && i.lift {
        // Release the rope now and allow a buffered catch on the next frame.
        s.pointer = touches.iter().find(|t| touches.just_pressed(t.id()) && !pause.contains(t.start_position())).map(|t| t.id());
    }
    use KeyCode::*;
    i.left |= keys.pressed(ArrowLeft);
    i.right |= keys.pressed(ArrowRight);
    i.up = keys.pressed(ArrowUp);
    i.down = keys.pressed(ArrowDown);
    i.held = keys.pressed(Space);
    i.dir = [(ArrowLeft, (-1, 0)), (ArrowRight, (1, 0)), (ArrowUp, (0, -1)), (ArrowDown, (0, 1))]
        .into_iter()
        .find(|(k, _)| keys.just_pressed(*k))
        .map(|p| p.1);
    i.accept = keys.just_pressed(Space) || keys.just_pressed(Enter);
    i.choice = [Digit1, Digit2, Digit3, Digit4, Digit5].iter().position(|k| keys.just_pressed(*k));
    s.advance(time.delta_secs().min(0.075), i);
    if let Some(kind) = s.fx.cue.take() {
        cues.write(crate::audio::SfxCue::Effect { kind, pos: None });
    }
    if let (Some(name), Ok(cam)) = (s.fx.ambience.take(), listener.single()) {
        // Pocket games render offscreen. Place the loop relative to the audio listener.
        let pos = cam.transform_point(Vec3::NEG_Z * (crate::render::SCALE * 1800.)) / crate::render::SCALE;
        cues.write(crate::audio::SfxCue::SoundLoop { name, pos: pos.as_dvec3().to_array(), key: 0xA71 });
    }
    s.render();
    if images.get(&image.image).is_some_and(|img| img.width() == 640 && img.height() == 320) {
        let mut img = images.get_mut(&image.image).unwrap();
        if let Some(buf) = img.data.as_mut() {
            buf.copy_from_slice(&s.canvas.data);
        }
    } else {
        let mut img = Image::new(
            Extent3d { width: 640, height: 320, depth_or_array_layers: 1 },
            TextureDimension::D2,
            s.canvas.data.clone(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::all(),
        );
        img.sampler = ImageSampler::nearest();
        image.image = images.add(img);
    }
}

#[cfg(test)]
mod phone_tests {
    use super::*;
    use bevy::input::touch::{
        touch_screen_input_system, TouchInput,
        TouchPhase::{self, *},
    };

    // Use the real touch reader, letterboxing, game update and image upload together.
    fn phone(id: ExperimentId) -> (App, Entity) {
        let mut app = App::new();
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f32(1. / 30.));
        let node = ImageNode::default();
        let mut images = Assets::<Image>::default();
        images.insert(node.image.id(), Image::default()).unwrap();
        app.insert_resource(time)
            .insert_resource(images)
            .insert_resource(Session::new(id))
            .insert_resource(ExperimentSlot { id: Some(id), ..default() })
            .insert_resource(SafeArea { left: 59., right: 59., bottom: 21., top: 0. })
            .insert_resource(AppState::Playing)
            .init_resource::<Touches>()
            .init_resource::<TouchControls>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<TouchInput>()
            .add_message::<crate::audio::SfxCue>()
            .add_systems(Update, (touch_screen_input_system, overlay, play).chain());
        app.world_mut().resource_mut::<Session>().scene.select(crate::characters::Character::Mario);
        let win = app.world_mut().spawn((Window { resolution: (874, 402).into(), ..default() }, PrimaryWindow)).id();
        let screen = app.world_mut().spawn((Screen, node, Node::default())).id();
        app.update();
        let handle = &app.world().get::<ImageNode>(screen).unwrap().image;
        let image = app.world().resource::<Assets<Image>>().get(handle).unwrap();
        assert_eq!(image.size(), UVec2::new(640, 320));
        assert!(app.world().resource::<TouchControls>().hide_pad);
        (app, win)
    }
    fn touch(app: &mut App, window: Entity, id: u64, phase: TouchPhase, x: f32, y: f32) {
        let position = Vec2::new(35., 0.) + Vec2::new(x, y) * (402. / 320.);
        app.world_mut().write_message(TouchInput { phase, position, window, force: None, id });
        app.update();
    }
    #[test]
    fn one_finger_controls_both_voyages_in_the_phone_viewport() {
        let (mut app, w) = phone(ExperimentId::TreasureDive);
        touch(&mut app, w, 1, Started, 150., 140.);
        touch(&mut app, w, 1, Moved, 150., 208.);
        for _ in 0..10 {
            app.update();
        }
        touch(&mut app, w, 1, Ended, 150., 208.);
        assert!(app.world().resource::<Session>().fx.score >= 60);

        let (mut app, w) = phone(ExperimentId::Skyhook);
        touch(&mut app, w, 1, Started, 160., 150.);
        for _ in 0..18 {
            app.update();
        }
        assert_eq!(app.world().resource::<Session>().fx.score, 0);
        touch(&mut app, w, 1, Ended, 160., 150.);
        assert!(app.world().resource::<Session>().fx.score >= 25);
        assert_eq!(app.world().resource::<Session>().pointer, None);
    }
    #[test]
    fn a_new_drag_can_reverse_into_an_early_return_in_the_release_frame() {
        let (mut app, w) = phone(ExperimentId::TreasureDive);
        app.world_mut().resource_mut::<Session>().best = u32::MAX;
        touch(&mut app, w, 1, Started, 180., 140.);
        touch(&mut app, w, 1, Moved, 180., 208.);
        for _ in 0..12 {
            app.update();
        }
        for (id, phase, y) in [(1, Ended, 208.), (2, Started, 180.), (2, Moved, 104.)] {
            let position = Vec2::new(35., 0.) + Vec2::new(180., y) * (402. / 320.);
            app.world_mut().write_message(TouchInput { phase, position, window: w, force: None, id });
        }
        app.update();
        assert_eq!(app.world().resource::<Session>().pointer, Some(2));
        for _ in 0..40 {
            app.update();
        }
        let session = app.world().resource::<Session>();
        assert_eq!(session.fx.end, Some(true));
        assert!(session.fx.summary.contains("EARLY RETURN"));
    }
    #[test]
    fn vault_swipes_record_and_replay_without_a_control_pad() {
        let (mut app, w) = phone(ExperimentId::EchoHeist);
        for (x, y) in [(0., -48.), (0., -48.), (48., 0.)] {
            touch(&mut app, w, 1, Started, 220., 190.);
            touch(&mut app, w, 1, Moved, 220. + x, 190. + y);
            touch(&mut app, w, 1, Ended, 220. + x, 190. + y);
        }
        touch(&mut app, w, 1, Started, 580., 137.);
        touch(&mut app, w, 1, Ended, 580., 137.);
        for _ in 0..6 {
            touch(&mut app, w, 1, Started, 220., 190.);
            touch(&mut app, w, 1, Moved, 268., 190.);
            touch(&mut app, w, 1, Ended, 268., 190.);
        }
        assert!(app.world().resource::<Session>().fx.score > 0);
        app.world_mut().remove_resource::<Session>();
        app.update();
        assert!(!app.world().resource::<TouchControls>().suppress);
    }
    #[test]
    fn dungeon_traces_commit_only_on_lift() {
        let (mut app, w) = phone(ExperimentId::DungeonChain);
        touch(&mut app, w, 1, Started, 152., 159.);
        touch(&mut app, w, 1, Moved, 248., 159.);
        touch(&mut app, w, 1, Moved, 344., 63.);
        touch(&mut app, w, 1, Moved, 488., 63.);
        assert_eq!(app.world().resource::<Session>().fx.score, 0);
        touch(&mut app, w, 1, Ended, 488., 63.);
        for _ in 0..24 {
            app.update()
        }
        assert!(app.world().resource::<Session>().fx.score >= 250);
    }
    #[test]
    fn dungeon_chain_reaches_camp_then_selects_a_risk_room_by_touch() {
        let (mut app, w) = phone(ExperimentId::DungeonChain);
        for trace in [&[16, 17, 18, 11, 4, 5, 6, 7][..], &[7, 15, 23, 31, 39]] {
            let before = app.world().resource::<Session>().fx.score;
            for (i, &tile) in trace.iter().enumerate() {
                let x = (152 + 48 * (tile % 8)) as f32;
                let y = (63 + 48 * (tile / 8)) as f32;
                touch(&mut app, w, 9, if i == 0 { Started } else { Moved }, x, y);
                if i == trace.len() - 1 {
                    assert_eq!(app.world().resource::<Session>().fx.score, before);
                    touch(&mut app, w, 9, Ended, x, y);
                }
            }
            for _ in 0..24 {
                app.update();
            }
            assert!(app.world().resource::<Session>().fx.score > before);
        }
        // The camp clears the board until a card is selected.
        assert!(app.world().resource::<Session>().scene.hero.is_none());
        for (x, y) in [(324., 257.), (320., 161.)] {
            touch(&mut app, w, 10, Started, x, y);
            touch(&mut app, w, 10, Ended, x, y);
        }
        let s = app.world().resource::<Session>();
        assert!(s.scene.hero.is_some() && s.fx.end.is_none());
    }
    #[test]
    fn serve_and_pause_freeze_the_board() {
        let (mut app, w) = phone(ExperimentId::Starbreaker);
        touch(&mut app, w, 1, Started, 200., 186.);
        touch(&mut app, w, 1, Ended, 200., 186.);
        for _ in 0..25 {
            app.update()
        }
        assert!(app.world().resource::<Session>().fx.score > 0);
        let frame = app.world().resource::<Session>().canvas.data.clone();
        app.insert_resource(AppState::Paused);
        touch(&mut app, w, 2, Started, 100., 150.);
        assert_eq!(app.world().resource::<Session>().canvas.data, frame);
    }
    #[test]
    fn two_touches_then_release_lift_the_board() {
        let (mut app, w) = phone(ExperimentId::Avalanche);
        touch(&mut app, w, 1, Started, 120., 220.);
        touch(&mut app, w, 2, Started, 520., 220.);
        for _ in 0..5 {
            app.update()
        }
        touch(&mut app, w, 2, Ended, 520., 220.);
        touch(&mut app, w, 1, Ended, 120., 220.);
        for _ in 0..10 {
            app.update()
        }
        let s = app.world().resource::<Session>();
        let (_, jump) = s.scene.hero.expect("airborne player");
        assert!(jump > 0. && jump < 1.);
        assert!(s.scene.world.view.is_some());
    }
}
