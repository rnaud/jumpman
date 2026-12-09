//! Gem Clash: a small tag over each fighter's head (its health bar in the slot colour, cyan for the player, a pip per
//! gem carried, and the aerial momentum stack), so who is who and how hurt they are reads in the arena itself and not
//! only on the cards at the top. The tags are UI nodes under one overlay root, moved each frame onto the fighters'
//! projected heads.
use super::brawl_core::{GEMS, MAXF, MOMENTUM_MAX};
use super::brawl_view::{slot_color, BrawlBridge, Screen};
use super::XpEntity;
use crate::button_marker::BorderRadius;
use crate::shell::theme::*;
use crate::shell::AppState;
use bevy::prelude::*;

/// The player's colour on the tag and the outline.
pub const PLAYER_CYAN: Color = Color::srgb(0.35, 0.95, 1.0);
const BAR_W: f32 = 54.0;
const BAR_H: f32 = 7.0;

#[derive(Component)]
pub(super) struct TagLayer;
#[derive(Component)]
pub(super) struct Tag(u8);
#[derive(Component)]
pub(super) struct TagFill(u8);
#[derive(Component)]
pub(super) struct TagPip(u8, u8);
#[derive(Component)]
pub(super) struct TagMomentum(u8);
/// "YOU" over the player's own bar (a human seat), so you find yourself in a pile-up.
#[derive(Component)]
pub(super) struct TagYou(u8);

/// Height a tag takes on screen (bar, pips and the gap to the next one), in pixels.
const TAG_STEP: f32 = 17.0;

/// Tags that would overlap on screen in a pile-up are stacked instead: walking from the lowest on screen up, a tag that
/// overlaps one already placed moves up above it. `pos` are the tags' (x centre, top) in pixels, `None` for hidden ones.
pub fn declutter(pos: &mut [Option<[f32; 2]>], width: f32) {
    let mut order: Vec<usize> = (0..pos.len()).filter(|&i| pos[i].is_some()).collect();
    order.sort_by(|a, b| pos[*b].unwrap()[1].total_cmp(&pos[*a].unwrap()[1]));
    let mut placed: Vec<[f32; 2]> = vec![];
    for i in order {
        let mut p = pos[i].unwrap();
        // A few passes: moving up past one tag can land on another.
        for _ in 0..4 {
            let hit = placed.iter().find(|q| (q[0] - p[0]).abs() < width && (q[1] - p[1]).abs() < TAG_STEP);
            match hit {
                Some(q) => p[1] = q[1] - TAG_STEP,
                None => break,
            }
        }
        placed.push(p);
        pos[i] = Some(p);
    }
}

/// How far above a fighter's feet its tag sits (render units), from its drawn scale: `hero` is the player's own model
/// (Mario, Link...), whose marker arrow floats at 2.1 x scale (the tag clears it); the others are the SM64 enemy models.
pub fn head_lift(scale: f32, hero: bool) -> f32 {
    if hero { 2.55 * scale.max(1.0) } else { 1.5 * scale.max(0.6) + 0.35 }
}

fn spawn(commands: &mut Commands, a: &UiAssets) -> Entity {
    let a = a.hud();
    let layer = commands
        .spawn((XpEntity, TagLayer, GlobalZIndex(12), Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, bevy::ui::FocusPolicy::Pass))
        .id();
    commands.entity(layer).with_children(|l| {
        for i in 0..MAXF as u8 {
            l.spawn((Tag(i), Node { position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(2.0), width: Val::Px(BAR_W + 26.0), ..default() }, Visibility::Hidden, bevy::ui::FocusPolicy::Pass)).with_children(|t| {
                t.spawn((TagYou(i), Node { position_type: PositionType::Absolute, bottom: Val::Percent(100.0), ..default() }, Text::new("YOU"), font(&a.display, 12.0), TextColor(PLAYER_CYAN), TextShadow { offset: Vec2::new(0.0, 1.5), color: NAVY }, Visibility::Hidden));
                t.spawn(Node { column_gap: Val::Px(3.0), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                    row.spawn((Node { width: Val::Px(BAR_W), height: Val::Px(BAR_H), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.03, 0.12, 0.8)), BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.9)), BorderRadius::all(Val::Px(2.0)))).with_children(|bar| {
                        bar.spawn((TagFill(i), Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(slot_color(i as usize))));
                    });
                    row.spawn((TagMomentum(i), Text::new(""), font(&a.display, 11.0), TextColor(Color::srgb(1.0, 0.62, 0.2)), TextShadow { offset: Vec2::new(0.0, 1.0), color: NAVY }));
                });
                t.spawn(Node { column_gap: Val::Px(3.0), ..default() }).with_children(|pips| {
                    for g in 0..GEMS as u8 {
                        pips.spawn((TagPip(i, g), Node { width: Val::Px(7.0), height: Val::Px(7.0), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(Color::NONE), BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.8)), BorderRadius::all(Val::Px(4.0)), Visibility::Hidden));
                    }
                });
            });
        }
    });
    layer
}

/// The gem pip colour: gold for a gem carried.
fn pip_color(has: bool) -> Color {
    if has { Color::srgb(1.0, 0.86, 0.3) } else { Color::NONE }
}

#[allow(clippy::type_complexity)]
pub(super) fn update(
    mut commands: Commands,
    bridge: Res<BrawlBridge>,
    state: Res<AppState>,
    assets: Option<Res<UiAssets>>,
    mut layer: Local<Option<Entity>>,
    layers: Query<(), With<TagLayer>>,
    cams: Query<(&Camera, &GlobalTransform), With<crate::camera::MainCamera>>,
    mut tags: Query<(&Tag, &mut Node, &mut Visibility), (Without<TagFill>, Without<TagPip>)>,
    mut fills: Query<(&TagFill, &mut Node, &mut BackgroundColor), (Without<Tag>, Without<TagPip>)>,
    mut pips: Query<(&TagPip, &mut BackgroundColor, &mut Visibility), (Without<Tag>, Without<TagFill>)>,
    mut moms: Query<(&TagMomentum, &mut Text), Without<TagYou>>,
    mut yous: Query<(&TagYou, &mut Visibility), (Without<Tag>, Without<TagPip>)>,
) {
    if layer.is_some_and(|e| !layers.contains(e)) {
        *layer = None;
    }
    if layer.is_none() {
        let Some(a) = assets else { return };
        *layer = Some(spawn(&mut commands, &a));
        return;
    }
    let cam = cams.single().ok();
    let shown = *state == AppState::Playing && bridge.screen == Screen::None && bridge.hud.n > 0;
    let mut at: [Option<[f32; 2]>; MAXF] = [None; MAXF];
    for (i, slot) in at.iter_mut().enumerate() {
        let (f, card) = (bridge.fighters[i], &bridge.hud.cards[i]);
        *slot = cam.filter(|_| shown && f.on && card.on && !card.ko).and_then(|(c, gt)| c.world_to_viewport(gt, f.pos + Vec3::Y * head_lift(f.scale, f.kind == 0)).ok()).map(|p| [p.x, p.y - 18.0]);
    }
    declutter(&mut at, BAR_W + 8.0);
    for (you, mut vis) in &mut yous {
        let want = if bridge.hud.cards[you.0 as usize].human { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
    for (tag, mut node, mut vis) in &mut tags {
        let at = at[tag.0 as usize];
        let want = if at.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        if let Some(px) = at {
            let (l, t) = (Val::Px((px[0] - (BAR_W + 26.0) * 0.5).round()), Val::Px(px[1].round()));
            if node.left != l {
                node.left = l;
            }
            if node.top != t {
                node.top = t;
            }
        }
    }
    for (fill, mut node, mut bg) in &mut fills {
        let card = &bridge.hud.cards[fill.0 as usize];
        let w = Val::Percent((card.hp.clamp(0.0, 1.0) * 100.0).round());
        if node.width != w {
            node.width = w;
        }
        // Low health turns the bar red whoever it is; otherwise the player is cyan, a bot its slot colour.
        let c = if card.hp < 0.25 { Color::srgb(1.0, 0.2, 0.15) } else if card.human { PLAYER_CYAN } else { slot_color(fill.0 as usize) };
        if bg.0 != c {
            bg.0 = c;
        }
    }
    for (pip, mut bg, mut vis) in &mut pips {
        let card = &bridge.hud.cards[pip.0 as usize];
        let has = pip.1 < card.gems;
        let want = if has { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        let c = pip_color(has);
        if bg.0 != c {
            bg.0 = c;
        }
    }
    for (m, mut text) in &mut moms {
        let n = bridge.hud.cards[m.0 as usize].momentum.min(MOMENTUM_MAX);
        let want = if n > 0 { format!("x{n}") } else { String::new() };
        if text.0 != want {
            text.0 = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_tags_stack_and_apart_ones_stay_put() {
        let mut p = [Some([400.0, 300.0]), Some([410.0, 305.0]), Some([700.0, 300.0]), None];
        declutter(&mut p, 60.0);
        assert_eq!(p[2], Some([700.0, 300.0]), "a tag alone keeps its place");
        assert_eq!(p[3], None);
        let (a, b) = (p[0].unwrap(), p[1].unwrap());
        assert!((a[1] - b[1]).abs() >= TAG_STEP - 0.01, "pile-up tags no longer overlap: {a:?} {b:?}");
        let mut pile = [Some([500.0, 300.0]); 4];
        declutter(&mut pile, 60.0);
        let mut ys: Vec<f32> = pile.iter().map(|q| q.unwrap()[1]).collect();
        ys.sort_by(f32::total_cmp);
        assert!(ys.windows(2).all(|w| w[1] - w[0] >= TAG_STEP - 0.01), "{ys:?}");
    }

    #[test]
    fn the_players_tag_clears_its_arrow() {
        for s in [0.8f32, 1.0, 1.6] {
            assert!(head_lift(s, true) > 2.1 * s.max(1.0) + 0.3);
            assert!(head_lift(s, false) > 0.5);
        }
    }
}
