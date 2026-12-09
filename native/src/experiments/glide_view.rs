//! Wing Cap Glide's Bevy side outside the experiment: the one-finger input and the hearts.
//!
//! * While the mode runs the standard stick / A / B / Z overlay is hidden and its touches are swallowed (the pause button
//!   stays); [`read_hold`] reads the hold itself: any finger down anywhere but on the pause button, or the left mouse
//!   button. Space, the keyboard's jump key and a gamepad's A come through the player's controller as usual.
//! * [`GlideHud`]: three hearts at the top centre, drawn as small pixel hearts (no image files).
use super::{ExperimentId, ExperimentSlot, XpEntity};
use crate::safe_area::SafeArea;
use crate::shell::AppState;
use crate::touch::{pause_rect, TouchControls, MARGIN_Y};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use std::sync::atomic::{AtomicBool, Ordering};

/// A finger or the mouse button is held (written every frame while the mode runs).
static HOLD: AtomicBool = AtomicBool::new(false);

/// Whether a finger or the left mouse button holds the glider up right now.
pub fn pointer_held() -> bool {
    HOLD.load(Ordering::Relaxed)
}

/// The hearts the mode shows (the experiment writes it through a command each frame).
#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub struct GlideHud {
    pub active: bool,
    pub hearts: u32,
    pub max: u32,
}

pub struct GlideViewPlugin;

impl Plugin for GlideViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GlideHud>().add_systems(PreUpdate, read_hold.after(bevy::input::InputSystems)).add_systems(Update, hearts_ui.after(super::run_frame));
    }
}

fn running(slot: &ExperimentSlot) -> bool {
    slot.id == Some(ExperimentId::Glide)
}

/// Whether a finger at `start` (where it went down) holds the glider: anywhere but the pause button.
pub fn finger_holds(start: Vec2, pause: Rect) -> bool {
    !pause.contains(start)
}

#[allow(clippy::too_many_arguments)]
fn read_hold(
    slot: Res<ExperimentSlot>,
    touches: Res<Touches>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    area: Res<SafeArea>,
    state: Option<Res<AppState>>,
    mut tc: ResMut<TouchControls>,
    mut mine: Local<bool>,
) {
    if !running(&slot) {
        if *mine {
            // Give the standard overlay back.
            tc.hide_pad = false;
            tc.suppress = false;
            *mine = false;
        }
        HOLD.store(false, Ordering::Relaxed);
        return;
    }
    *mine = true;
    if !tc.hide_pad {
        tc.hide_pad = true;
    }
    if !tc.suppress {
        tc.suppress = true;
    }
    let playing = state.is_none_or(|s| *s == AppState::Playing);
    let pause = windows.single().map_or(Rect::default(), |w| pause_rect(w.size(), area.right, area.top));
    let finger = touches.iter().any(|t| finger_holds(t.start_position(), pause));
    let held = playing && (finger || mouse.pressed(MouseButton::Left) || keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::ArrowUp));
    HOLD.store(held, Ordering::Relaxed);
}

const HEART: [&str; 8] = [".rr...rr.", "rwrr.rrrr", "rwrrrrrrr", "rrrrrrrrr", ".rrrrrrr.", "..rrrrr..", "...rrr...", "....r...."];

/// A heart as RGBA pixels (11 x 10 with its dark outline); `full` red, else an empty grey one.
pub fn heart_pixels(full: bool) -> (u32, u32, Vec<u8>) {
    let (w, h) = (11usize, 10usize);
    let mut px = vec![[0u8; 4]; w * h];
    let cell = |x: i32, y: i32| -> bool { (0..9).contains(&x) && (0..8).contains(&y) && HEART[y as usize].as_bytes()[x as usize] != b'.' };
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let (gx, gy) = (x - 1, y - 1);
            if cell(gx, gy) {
                let c = HEART[gy as usize].as_bytes()[gx as usize];
                px[y as usize * w + x as usize] = match (full, c) {
                    (true, b'w') => [255, 236, 236, 255],
                    (true, _) => [226, 34, 48, 255],
                    (false, b'w') => [120, 120, 136, 255],
                    (false, _) => [64, 64, 82, 230],
                };
            } else if [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| cell(gx + dx, gy + dy)) {
                px[y as usize * w + x as usize] = [16, 14, 30, 255];
            }
        }
    }
    (w as u32, h as u32, px.into_iter().flatten().collect())
}

fn heart_image(full: bool) -> Image {
    let (w, h, data) = heart_pixels(full);
    let mut img = Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
    img.sampler = ImageSampler::nearest();
    img
}

#[derive(Component)]
struct HeartSlot(u32);

#[derive(Default)]
struct HeartUi {
    root: Option<Entity>,
    images: Option<(Handle<Image>, Handle<Image>)>,
    shown: Option<GlideHud>,
    top: f32,
}

fn hearts_ui(mut commands: Commands, hud: Res<GlideHud>, slot: Res<ExperimentSlot>, area: Res<SafeArea>, mut images: ResMut<Assets<Image>>, mut ui: Local<HeartUi>, mut slots: Query<(&HeartSlot, &mut ImageNode)>, state: Option<Res<AppState>>) {
    let want = hud.active && running(&slot) && state.as_deref().is_none_or(|s| *s == AppState::Playing);
    let top = MARGIN_Y.max(area.top);
    if !want || ui.top != top {
        if let Some(e) = ui.root.take() {
            commands.entity(e).try_despawn();
        }
        ui.shown = None;
        ui.top = top;
        if !want {
            return;
        }
    }
    let (full, empty) = ui.images.get_or_insert_with(|| (images.add(heart_image(true)), images.add(heart_image(false)))).clone();
    if ui.root.is_none() {
        let root = commands
            .spawn((
                XpEntity,
                GlobalZIndex(12),
                Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(top), justify_content: JustifyContent::Center, ..default() },
            ))
            .with_children(|p| {
                p.spawn((Node { column_gap: Val::Px(4.0), padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.04, 0.16, 0.55)), crate::button_marker::BorderRadius::all(Val::Px(12.0)))).with_children(|row| {
                    for i in 0..hud.max.max(1) {
                        row.spawn((HeartSlot(i), ImageNode::new(full.clone()), Node { width: Val::Px(31.0), height: Val::Px(28.0), ..default() }));
                    }
                });
            })
            .id();
        ui.root = Some(root);
    }
    if ui.shown != Some(*hud) {
        ui.shown = Some(*hud);
        for (s, mut img) in &mut slots {
            img.image = if s.0 < hud.hearts { full.clone() } else { empty.clone() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pause_button_is_the_only_spot_that_does_not_hold() {
        let size = Vec2::new(844.0, 390.0);
        let pause = pause_rect(size, 0.0, 0.0);
        assert!(!finger_holds(pause.center(), pause));
        for p in [Vec2::new(10.0, 380.0), Vec2::new(422.0, 195.0), Vec2::new(830.0, 380.0), Vec2::new(60.0, 20.0)] {
            assert!(finger_holds(p, pause), "{p}");
        }
    }

    #[test]
    fn hearts_are_drawn_full_and_empty() {
        let (w, h, full) = heart_pixels(true);
        let (_, _, empty) = heart_pixels(false);
        assert_eq!(full.len(), (w * h * 4) as usize);
        assert_ne!(full, empty);
        // Red in the middle of a full heart, transparent in the corners.
        let at = |px: &[u8], x: u32, y: u32| px[((y * w + x) * 4) as usize..((y * w + x) * 4 + 4) as usize].to_vec();
        assert_eq!(at(&full, 5, 4), vec![226, 34, 48, 255]);
        assert_eq!(at(&full, 0, 9)[3], 0);
    }
}
