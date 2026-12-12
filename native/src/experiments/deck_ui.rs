//! Star Deck screens on `bevy_ui`: the combat table (hand, momentum meter, foe plates with telegraphed
//! intents, piles, potions), the map, rewards, shop, campfire, events, treasure, the deck/pile viewers and the
//! run summary. Phone-first: logical 874x402 with safe-area insets, 100x136 hand cards that grow when selected,
//! 44px tap targets. Mouse, touch (tap or drag a card), keyboard and gamepad all drive the same [`Cmd`]s.
use crate::button_marker::{Button, BorderRadius};
use super::deck::*;
use super::deck_core::*;
use super::deck_run::{ascension_name, ascension_text, NodeKind, Screen, ARENA_BONUS, ACTS, ASCENSIONS, BOSS_ROW};
use super::XpEntity;
use crate::safe_area::SafeArea;
use crate::shell::theme::*;
use crate::shell::AppState;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::collections::HashMap;

pub const CARD_W: f32 = 100.0;
pub const CARD_H: f32 = 136.0;
const Z: i32 = 5;

// ---------------------------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------------------------

fn rarity_color(r: Rarity) -> Color {
    match r {
        Rarity::Starter | Rarity::Common => hex(0xdfe6f5),
        Rarity::Uncommon => hex(0x66b0ff),
        Rarity::Rare => hex(0xffcc33),
        Rarity::Curse => hex(0x8a6a9a),
    }
}

/// Original illustrations. Ten 176x96 panels per row, then seven map icons and four boss emblems cropped square.
#[derive(Component)]
enum Picture {
    Card(Card),
    Pin(NodeKind),
    Boss(EnemyKind),
}

fn load_art(
    mut sheet: Local<Option<Handle<Image>>>,
    mut images: ResMut<Assets<Image>>,
    mut added: Query<(&Picture, &mut ImageNode), Added<Picture>>,
) {
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
    for (picture, mut image) in &mut added {
        let handle = sheet.get_or_insert_with(|| {
            let art = Image::from_buffer(include_bytes!("deck_art.png"), ImageType::Extension("png"),
                CompressedImageFormats::NONE, true, ImageSampler::linear(), default()).expect("Card Run illustrations");
            images.add(art)
        });
        let (tile, width) = match picture {
            Picture::Card(card) => (card.id as usize, 174.0),
            Picture::Pin(kind) => (58 + *kind as usize, 94.0),
            Picture::Boss(kind) => (match kind {
                EnemyKind::FuseKing => 65,
                EnemyKind::HoneyQueen => 66,
                EnemyKind::Bulwark => 67,
                EnemyKind::StormOwl => 68,
                _ => unreachable!("only bosses have emblems"),
            }, 94.0),
        };
        let center = Vec2::new(88.0 + (tile % 10) as f32 * 176.0, 48.0 + (tile / 10) as f32 * 96.0);
        image.image = handle.clone();
        image.rect = Some(Rect::from_center_size(center, Vec2::new(width, 94.0)));
    }
}

fn move_color(m: Move) -> Color {
    match m {
        Move::Jump => hex(0x5cd36b),
        Move::Dive => hex(0x4cc3ff),
        Move::Pound => hex(0xff8f4a),
        Move::Strike => hex(0xff5a5a),
        Move::Spin => hex(0xd36cff),
        Move::Brace => hex(0x9fb4ff),
        Move::Trick => hex(0xffe27a),
    }
}

fn intent_color(i: IntentIcon) -> Color {
    match i {
        IntentIcon::Attack => hex(0xd9382c),
        IntentIcon::Guard => hex(0x3a78d8),
        IntentIcon::Buff => hex(0xd9a21b),
        IntentIcon::Debuff => hex(0x8f4bd0),
        IntentIcon::Warn => hex(0xe07a1a),
    }
}

fn panel_bg() -> Color {
    Color::srgba(0.03, 0.06, 0.2, 0.86)
}

fn body(a: &UiAssets, s: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(clean(s.to_string())), font(&a.body, size), TextColor(color), TextShadow { offset: Vec2::new(0.0, 1.5), color: NAVY })
}

fn disp_text(a: &UiAssets, s: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(clean(s.to_string())), font(&a.display, size), TextColor(color), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY })
}

fn abs(left: f32, top: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(left), top: Val::Px(top), ..default() }
}

fn full(area: &SafeArea) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        padding: UiRect { left: Val::Px(area.left), right: Val::Px(area.right), top: Val::Px(area.top), bottom: Val::Px(area.bottom) },
        flex_direction: FlexDirection::Column,
        ..default()
    }
}

// ---------------------------------------------------------------------------------------------
// Components and UI state
// ---------------------------------------------------------------------------------------------

/// A button that sends a command.
#[derive(Component, Clone, Copy)]
pub struct Act(pub Cmd);

#[derive(Component)]
struct ScreenRoot;
#[derive(Component)]
struct ScrollBox;
#[derive(Component)]
struct HpFill;
#[derive(Component)]
struct HpText;
#[derive(Component)]
struct ShellText;
#[derive(Component)]
struct CoinsText;
#[derive(Component)]
struct TurnText;
#[derive(Component)]
struct TurnPanel;
#[derive(Component)]
struct EndPrompt;
#[derive(Component)]
struct ArenaGoal;
#[derive(Component)]
struct HintText;
#[derive(Component)]
struct MomPip(usize);
#[derive(Component)]
struct MomText;
#[derive(Component)]
struct ChainText;
#[derive(Component)]
struct PileCount(Pile);
#[derive(Component)]
struct PotionSlot(usize);
#[derive(Component)]
struct PotionLabel(usize);
#[derive(Component)]
struct StatusRow;
#[derive(Component)]
struct FoePlate(usize);
#[derive(Component)]
struct FoeIntentBadge(usize);
#[derive(Component)]
struct FoeIntentText(usize);
#[derive(Component)]
struct FoeIntentName(usize);
#[derive(Component)]
struct FoeHpFill(usize);
#[derive(Component)]
struct FoeHpText(usize);
#[derive(Component)]
struct FoeShellText(usize);
#[derive(Component)]
struct FoeStatusRow(usize, u64);
#[derive(Component)]
struct FoeBorder(usize);
/// The pulsing ring drawn around the foe a keyboard / gamepad aim has picked.
#[derive(Component)]
struct AimRing;
#[derive(Component)]
struct FloaterNode(usize);
#[derive(Component)]
struct BannerText;
#[derive(Component)]
struct ToastText;
#[derive(Component)]
struct CardEnt {
    uid: u32,
    card: Card,
    pos: Vec2,
    scale: f32,
    rot: f32,
    leaving: Option<(Leave, f64)>,
    born: f64,
}
#[derive(Component)]
struct CardDim(u32);
#[derive(Component)]
struct CardLink(u32);

#[derive(Clone, Copy)]
struct DragInfo {
    uid: u32,
    idx: usize,
    start: Vec2,
    pos: Vec2,
    moved: bool,
}

#[derive(Resource, Default)]
pub struct DeckUi {
    key: (u32, u8, u8),
    root: Option<Entity>,
    hand_root: Option<Entity>,
    plates: Vec<Entity>,
    // Each play, potion and special advances the event timeline. Compute a selection once per
    // settled state instead of cloning combat for every foe on every rendered frame.
    preview_key: Option<(usize, f64)>,
    preview: Vec<Option<PlayPreview>>,
    floaters: Vec<Entity>,
    banner: Option<Entity>,
    toast: Option<Entity>,
    drag: Option<DragInfo>,
    /// Focusable buttons of the current screen, in reading order.
    focus_list: Vec<Entity>,
    focus: usize,
    scroll_drag: Option<(f32, f32)>,
    sw: Vec2,
    nav: bool,
    modal: Option<Entity>,
    modal_key: (u32, u8),
}

fn screen_id(s: Screen) -> u8 {
    s as u8
}

fn modal_id(m: Modal) -> u8 {
    match m {
        Modal::None => 0,
        Modal::Pile(Pile::Draw) => 1,
        Modal::Pile(Pile::Discard) => 2,
        Modal::Pile(Pile::Exhaust) => 3,
        Modal::Deck => 4,
        Modal::PickUpgrade => 5,
        Modal::PickRemove => 6,
        Modal::Help => 7,
    }
}

pub struct DeckUiPlugin;

impl Plugin for DeckUiPlugin {
    fn build(&self, app: &mut App) {
        let active = resource_exists::<DeckGame>;
        app.init_resource::<DeckUi>().add_systems(
            Update,
            (ui_build, foe_plates, hud_update, turn_feedback, hand_sync, load_art, hand_input, button_input, floaters_and_banner, modal_scroll).chain().run_if(active).after(super::deck::DeckSet),
        )
        .add_systems(Update, reset_ui.run_if(not(active)));
    }
}

fn reset_ui(mut ui: ResMut<DeckUi>) {
    if ui.root.is_some() || ui.key != (0, 0, 0) {
        *ui = DeckUi::default();
    }
}

// ---------------------------------------------------------------------------------------------
// Builders: shared widgets
// ---------------------------------------------------------------------------------------------

fn bar(p: &mut ChildSpawnerCommands, w: f32, h: f32, fill: Color, marker: impl Component) {
    p.spawn((Node { width: Val::Px(w), height: Val::Px(h), border: UiRect::all(Val::Px(2.0)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.02, 0.04, 0.14, 0.9)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(h / 2.0)))).with_children(|b| {
        b.spawn((marker, Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(fill)));
    });
}

fn chip(p: &mut ChildSpawnerCommands, a: &UiAssets, text: &str, color: Color, size: f32) {
    p.spawn((Node { padding: UiRect::axes(Val::Px(5.0), Val::Px(1.0)), border: UiRect::all(Val::Px(1.5)), align_items: AlignItems::Center, ..default() }, BackgroundColor(color.with_alpha(0.9)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(8.0)))).with_children(|c| {
        c.spawn(body(a, text, size, Color::WHITE));
    });
}

/// A relic badge; tapping it shows what it does.
fn relic_chip(p: &mut ChildSpawnerCommands, a: &UiAssets, idx: usize, r: Relic, size: f32) {
    p.spawn((Button, Act(Cmd::ShowRelic(idx)), Node { min_width: Val::Px(26.0), min_height: Val::Px(20.0), padding: UiRect::axes(Val::Px(5.0), Val::Px(1.0)), border: UiRect::all(Val::Px(1.5)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(hex(0x3a4aa0)), BorderColor::all(GOLD_LO), BorderRadius::all(Val::Px(8.0)))).with_children(|c| {
        c.spawn(body(a, r.tag(), size, Color::WHITE));
    });
}

fn status_chips(p: &mut ChildSpawnerCommands, a: &UiAssets, st: &Statuses, size: f32) {
    for (s, n) in st.iter() {
        let c = if s.debuff() { hex(0xa6401e) } else { hex(0x2d8a4a) };
        chip(p, a, &format!("{} {}", s.tag(), n), c, size);
    }
}

fn st_hash(st: &Statuses) -> u64 {
    st.iter().fold(1469598103934665603u64, |h, (s, n)| (h ^ (s as u64 * 131 + n as u64)).wrapping_mul(1099511628211))
}

/// A card face. `s` scales everything (hand cards are s=1).
pub fn card_face<'a>(p: &'a mut ChildSpawnerCommands, a: &UiAssets, card: Card, s: f32, uid: u32) -> EntityCommands<'a> {
    let d = card.def();
    let mut e = p.spawn((
        Node { width: Val::Px(CARD_W * s), height: Val::Px(CARD_H * s), border: UiRect::all(Val::Px(3.0 * s)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(4.0 * s), Val::Px(4.0 * s)), row_gap: Val::Px(2.0 * s), overflow: Overflow::visible(), ..default() },
        BackgroundColor(hex(0x16224f)),
        BorderColor::from(rarity_color(d.rarity)),
        BorderRadius::all(Val::Px(9.0 * s)),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.5), Val::Px(0.0), Val::Px(3.0 * s), Val::Px(0.0), Val::Px(3.0 * s)),
    ));
    e.with_children(|c| {
        // Fixed rows keep effects aligned even for two-line names.
        let title_size = if card.name().split_whitespace().any(|word| word.len() >= 9) { 10.0 } else { 11.5 };
        c.spawn(Node { width: Val::Px(74.0*s), height: Val::Px(27.0*s), margin: UiRect::left(Val::Px(12.0*s)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|title| {
            title.spawn((disp_text(a, &card.name(), title_size*s, if card.up { hex(0xb6ff9a) } else { CREAM }), TextLayout::justify(Justify::Center)));
        });
        c.spawn((Picture::Card(card), ImageNode::default(), Node { width: Val::Px(88.0*s), height: Val::Px(47.0*s), flex_shrink: 0.0, ..default() }, BorderRadius::all(Val::Px(4.0*s))));
        // Cost badge.
        let cost = match card.cost() {
            -1 => "X".to_string(),
            n => n.to_string(),
        };
        if !d.unplayable {
            c.spawn((Node { width: Val::Px(22.0 * s), height: Val::Px(22.0 * s), position_type: PositionType::Absolute, left: Val::Px(-7.0 * s), top: Val::Px(-7.0 * s), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(2.0 * s)), ..default() }, BackgroundColor(GOLD), BorderColor::all(BROWN), BorderRadius::all(Val::Px(99.0)))).with_children(|b| {
                b.spawn((Text::new(cost), font(&a.display, 14.0 * s), TextColor(BROWN)));
            });
        }
        let rules = card.text();
        let size = if rules.len() > 28 { 9.1 } else if rules.len() > 13 { 10.0 } else { 11.0 };
        c.spawn(Node { width: Val::Px(90.0*s), height: Val::Px(36.0*s), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|row| {
            row.spawn((body(a, &rules, size*s, Color::WHITE), TextLayout::justify(Justify::Center)));
        });
        let kind = match d.kind {
            Kind::Attack => "ATTACK",
            Kind::Skill => "SKILL",
            Kind::Power => "POWER",
            Kind::Curse => "CURSE",
        };
        c.spawn((Node { position_type: PositionType::Absolute, bottom: Val::Px(2.0 * s), ..default() }, Text::new(format!("{} / {kind}", d.mv.name())), font(&a.body, 8.0 * s), TextColor(move_color(d.mv))));
        if uid != 0 {
            // Dimmer for "cannot afford" and a ring for "extends the chain".
            c.spawn((CardDim(uid), Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.05, 0.0)), BorderRadius::all(Val::Px(7.0 * s))));
            c.spawn((CardLink(uid), Node { position_type: PositionType::Absolute, left: Val::Px(-3.0 * s), right: Val::Px(-3.0 * s), top: Val::Px(-3.0 * s), bottom: Val::Px(-3.0 * s), border: UiRect::all(Val::Px(3.0 * s)), ..default() }, BorderColor::from(Color::NONE), BorderRadius::all(Val::Px(11.0 * s))));
        }
    });
    e
}

fn screen_root(commands: &mut Commands, area: &SafeArea, tint: Color) -> Entity {
    commands.spawn((XpEntity, ScreenRoot, GlobalZIndex(Z), full(area), BackgroundColor(tint))).id()
}

/// The daily-seed toggle: a button before the first stop of a run (it re-rolls the map), a small chip afterwards.
fn daily_button(r: &mut ChildSpawnerCommands, a: &UiAssets, g: &DeckGame) {
    if g.fresh_start() {
        let (kind, label) = if g.daily { (ButtonKind::Green, "DAILY: ON") } else { (ButtonKind::Blue, "DAILY: OFF") };
        act_button(r, a, kind, 104.0, 28.0, 12.0, label, Cmd::ToggleDaily);
    } else if g.daily {
        chip(r, a, "DAILY", hex(0x2d8a4a), 10.0);
    }
}

fn top_bar(p: &mut ChildSpawnerCommands, a: &UiAssets, g: &DeckGame, with_deck: bool) {
    p.spawn(Node { width: Val::Percent(100.0), height: Val::Px(34.0), align_items: AlignItems::Center, column_gap: Val::Px(8.0), padding: UiRect { left: Val::Px(6.0), right: Val::Px(52.0), top: Val::Px(6.0), bottom: Val::Px(0.0) }, ..default() }).with_children(|r| {
        r.spawn((Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(panel_bg()), BorderColor::all(GOLD), BorderRadius::all(Val::Px(10.0)))).with_children(|c| {
            c.spawn(disp_text(a, g.hero_name(), 15.0, GOLD_HI));
        });
        if g.run.act >= 2 {
            chip(r, a, "ACT 2", hex(0x3a7fa0), 10.0);
        }
        if g.run.ascension > 0 {
            chip(r, a, &format!("ASC {}", g.run.ascension), hex(0xb0402a), 10.0);
        }
        r.spawn((Node { align_items: AlignItems::Center, column_gap: Val::Px(4.0), ..default() },)).with_children(|c| {
            c.spawn(body(a, &format!("HP {}/{}", g.run.hp, g.run.max_hp), 13.0, hex(0xff9a8a)));
        });
        r.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(3.0), ..default() }).with_children(|c| {
            icon(c, &a.coin, 16.0);
            c.spawn((CoinsText, body(a, &g.run.coins.to_string(), 13.0, GOLD_HI)));
        });
        for (i, r_) in g.run.relics.iter().enumerate() {
            relic_chip(r, a, i, *r_, 10.0);
        }
        for p_ in g.run.potions.iter().flatten() {
            chip(r, a, &p_.name()[..1], hex(0x2d8a4a), 11.0);
        }
        if with_deck {
            r.spawn(Node { flex_grow: 1.0, ..default() });
            if g.run.screen == Screen::Map {
                daily_button(r, a, g);
            }
            act_button(r, a, ButtonKind::Blue, 34.0, 28.0, 14.0, "?", Cmd::Open(Modal::Help));
            let mut b = button(r, a, ButtonSpec::new(ButtonKind::Blue, Val::Px(86.0), Val::Px(28.0), 13.0), &format!("DECK {}", g.run.deck.len()));
            b.insert(Act(Cmd::Open(Modal::Deck)));
        }
    });
}

fn act_button<'a>(p: &'a mut ChildSpawnerCommands, a: &UiAssets, kind: ButtonKind, w: f32, h: f32, size: f32, text: &str, cmd: Cmd) -> EntityCommands<'a> {
    let mut b = button(p, a, ButtonSpec::new(kind, Val::Px(w), Val::Px(h), size), text);
    b.insert(Act(cmd));
    b
}

// ---------------------------------------------------------------------------------------------
// ui_build: (re)create the current screen
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn ui_build(mut commands: Commands, g: Res<DeckGame>, assets: Option<Res<UiAssets>>, area: Res<SafeArea>, windows: Query<&Window, With<PrimaryWindow>>, mut ui: ResMut<DeckUi>) {
    let Some(a) = assets else { return };
    let win = windows.single().map_or(Vec2::new(874.0, 402.0), |w| w.size());
    let key = (g.rev, screen_id(g.run.screen), 0);
    let size_changed = (win - ui.sw).abs().max_element() > 1.0;
    let area = *area;
    let main_stale = !(ui.key == key && ui.root.is_some() && !size_changed);
    if main_stale {
        ui.sw = win;
        ui.key = key;
        if let Some(r) = ui.root.take() {
            commands.entity(r).despawn();
        }
        if let Some(r) = ui.hand_root.take() {
            commands.entity(r).despawn();
        }
        ui.plates.clear();
        ui.preview_key = None;
        ui.preview.clear();
        ui.focus_list.clear();
        ui.focus = 0;
        ui.drag = None;
        let root = match g.run.screen {
            Screen::Combat => {
                let r = build_combat(&mut commands, &a, &area, &g, win);
                let hand = commands.spawn((XpEntity, GlobalZIndex(Z + 1), Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() })).id();
                ui.hand_root = Some(hand);
                r
            }
            Screen::Map => build_map(&mut commands, &a, &area, &g, win),
            Screen::Reward => build_reward(&mut commands, &a, &area, &g),
            Screen::Shop => build_shop(&mut commands, &a, &area, &g),
            Screen::Rest => build_rest(&mut commands, &a, &area, &g),
            Screen::Event => build_event(&mut commands, &a, &area, &g),
            Screen::Treasure => build_treasure(&mut commands, &a, &area, &g),
            Screen::ActClear => build_act_clear(&mut commands, &a, &area, &g),
            Screen::Won | Screen::Lost => build_summary(&mut commands, &a, &area, &g),
        };
        ui.root = Some(root);
    }
    // The modal (piles, deck, pickers, help) is its own root so opening it leaves the hand alone.
    let mkey = (g.rev, modal_id(g.modal));
    if main_stale || ui.modal_key != mkey {
        ui.modal_key = mkey;
        if let Some(m) = ui.modal.take() {
            commands.entity(m).despawn();
        }
        if g.modal != Modal::None {
            ui.modal = Some(build_modal(&mut commands, &a, &area, &g, win));
            ui.focus_list.clear();
            ui.focus = 0;
        }
    }
    // Floating text pool, banner and toast live on their own root so they survive screen rebuilds cheaply.
    if ui.floaters.is_empty() {
        for i in 0..14 {
            let e = commands.spawn((XpEntity, FloaterNode(i), GlobalZIndex(Z + 3), Text::new(""), font(&a.display, 18.0), TextColor(Color::WHITE), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY }, abs(0.0, 0.0), Visibility::Hidden)).id();
            ui.floaters.push(e);
        }
        let b = commands.spawn((XpEntity, BannerText, GlobalZIndex(Z + 3), Text::new(""), font(&a.display, 40.0), TextColor(Color::WHITE), TextShadow { offset: Vec2::new(0.0, 3.0), color: NAVY }, abs(0.0, 0.0), Visibility::Hidden)).id();
        ui.banner = Some(b);
        let t = commands.spawn((XpEntity, ToastText, GlobalZIndex(Z + 3), Text::new(""), font(&a.body, 14.0), TextColor(CREAM), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY }, abs(0.0, 0.0), Visibility::Hidden)).id();
        ui.toast = Some(t);
    }
}

// ---------------------------------------------------------------------------------------------
// Combat screen
// ---------------------------------------------------------------------------------------------

fn build_combat(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame, win: Vec2) -> Entity {
    let root = commands.spawn((XpEntity, ScreenRoot, GlobalZIndex(Z), Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() })).id();
    let (l, r, t, b) = (area.left, area.right, area.top.max(0.0), area.bottom.max(6.0));
    commands.entity(root).with_children(|p| {
        // Top-left: hero plate.
        p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(l + 6.0), top: Val::Px(t + 4.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(panel_bg()), BorderColor::all(NAVY), BorderRadius::all(Val::Px(12.0)))).with_children(|c| {
            c.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }).with_children(|row| {
                row.spawn(disp_text(a, g.hero_name(), 14.0, GOLD_HI));
                row.spawn((ShellText, body(a, "", 12.0, hex(0x8fd0ff))));
            });
            c.spawn(Node { width: Val::Px(150.0), height: Val::Px(18.0), ..default() }).with_children(|h| {
                bar(h, 150.0, 18.0, hex(0x39c24a), HpFill);
                h.spawn(Node { position_type: PositionType::Absolute, width: Val::Px(150.0), height: Val::Px(18.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|tt| {
                    tt.spawn((HpText, body(a, "", 11.0, Color::WHITE)));
                });
            });
            c.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(3.0), ..default() }).with_children(|goal| {
                goal.spawn((ArenaGoal, body(a, "", 9.5, GOLD_HI)));
                icon(goal, &a.coin, 12.0);
            });
        });
        // Relics, coins and potions row under the plate.
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(l + 6.0), top: Val::Px(t + 78.0), align_items: AlignItems::Center, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
            row.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(2.0), ..default() }).with_children(|c| {
                icon(c, &a.coin, 14.0);
                c.spawn((CoinsText, body(a, &g.run.coins.to_string(), 12.0, GOLD_HI)));
            });
            row.spawn((StatusRow, Node { column_gap: Val::Px(3.0), ..default() }));
            for (i, rl) in g.run.relics.iter().enumerate() {
                relic_chip(row, a, i, *rl, 9.5);
            }
        });
        // Potions (tap to drink / throw).
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(l + 6.0), top: Val::Px(t + 96.0), column_gap: Val::Px(5.0), ..default() }).with_children(|row| {
            act_button(row, a, ButtonKind::Blue, 74.0, 34.0, 10.0, &format!("DECK {}", g.run.deck.len()), Cmd::Open(Modal::Deck));
            act_button(row, a, ButtonKind::Blue, 34.0, 34.0, 16.0, "?", Cmd::Open(Modal::Help));
            for i in 0..POTION_SLOTS {
                row.spawn((Button, Act(Cmd::Potion(i, None)), PotionSlot(i), Node { width: Val::Px(34.0), height: Val::Px(34.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(hex(0x1d3a2a)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(99.0)))).with_children(|b| {
                    b.spawn((PotionLabel(i), Text::new(""), font(&a.display, 14.0), TextColor(Color::WHITE)));
                });
            }
        });
        // Top centre: turn and incoming damage.
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(t + 4.0), justify_content: JustifyContent::Center, ..default() }).with_children(|c| {
            c.spawn((TurnPanel, Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(12.0), Val::Px(2.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(panel_bg()), BorderColor::all(NAVY), BorderRadius::all(Val::Px(10.0)))).with_children(|c| {
                c.spawn((TurnText, disp_text(a, "TURN 1", 14.0, CREAM)));
                c.spawn((HintText, body(a, "", 10.5, hex(0xffb0a0))));
            });
        });
        // Left column: momentum meter (vertical) and the draw pile.
        let pile_y = win.y - b - 58.0;
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(l + 4.0), top: Val::Px(pile_y - 156.0), width: Val::Px(62.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(2.0), padding: UiRect::all(Val::Px(4.0)), border: UiRect::all(Val::Px(2.0)), ..default() }).insert((BackgroundColor(panel_bg()), BorderColor::all(NAVY), BorderRadius::all(Val::Px(12.0)))).with_children(|c| {
            c.spawn(body(a, "MOMENTUM", 8.5, hex(0xffe27a)));
            c.spawn((MomText, disp_text(a, "3", 20.0, GOLD_HI)));
            c.spawn(Node { flex_direction: FlexDirection::ColumnReverse, row_gap: Val::Px(2.0), ..default() }).with_children(|pips| {
                for i in 0..MAX_MOMENTUM as usize {
                    pips.spawn((MomPip(i), Node { width: Val::Px(34.0), height: Val::Px(8.0), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(4.0))));
                }
            });
            c.spawn((ChainText, body(a, "", 9.5, hex(0xff9a40))));
        });
        pile_button(p, a, l + 4.0, pile_y, "DRAW", Pile::Draw);
        // Right column: end turn, discard pile.
        let rx = win.x - r.max(8.0) - 84.0;
        p.spawn((EndPrompt, Outline { width: Val::Px(0.0), offset: Val::Px(2.0), color: Color::WHITE }, Node { position_type: PositionType::Absolute, left: Val::Px(rx), top: Val::Px(win.y - b - 140.0), width: Val::Px(80.0), height: Val::Px(44.0), ..default() })).with_children(|c| {
            let mut e = button(c, a, ButtonSpec::new(ButtonKind::Gold, Val::Px(80.0), Val::Px(44.0), 14.0), "END TURN");
            e.insert(Act(Cmd::EndTurn));
        });
        pile_button(p, a, rx + 6.0, pile_y, "DISCARD", Pile::Discard);
        // Exhaust (small, only when used).
        p.spawn((Button, Act(Cmd::Open(Modal::Pile(Pile::Exhaust))), Node { position_type: PositionType::Absolute, left: Val::Px(rx + 10.0), top: Val::Px(win.y - b - 90.0), width: Val::Px(46.0), height: Val::Px(22.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(1.5)), ..default() }, BackgroundColor(panel_bg()), BorderColor::all(NAVY), BorderRadius::all(Val::Px(8.0)))).with_children(|c| {
            c.spawn((PileCount(Pile::Exhaust), body(a, "EXH 0", 9.0, hex(0xc8a0ff))));
        });
    });
    root
}

/// The core resolves instantly. Wait until the last draw, refund or potion is visible.
fn turn_cue(g: &DeckGame) -> Option<&'static str> {
    let c = g.combat()?;
    if g.busy() || g.disp.enemy_turn || c.over() || c.has_play() {
        return None;
    }
    Some(if c.hand.is_empty() { "HAND EMPTY" } else if c.momentum == 0 { "OUT OF MOMENTUM" } else { "NO PLAYABLE CARDS" })
}

fn turn_feedback(
    g: Res<DeckGame>,
    mut prompt: Query<(&mut UiTransform, &mut Outline), With<EndPrompt>>,
    mut title: Query<&mut TextColor, With<TurnText>>,
    mut panels: Query<(&mut BorderColor, &mut BackgroundColor), With<TurnPanel>>,
    mut goals: Query<(&mut Text, &mut TextColor), (With<ArenaGoal>, Without<TurnText>)>,
) {
    let Some(c) = g.combat() else { return };
    let ready = turn_cue(&g).is_some();
    for (mut border, mut bg) in &mut panels {
        *border = BorderColor::all(if ready { GOLD_HI } else { NAVY });
        bg.0 = if ready { hex(0x802521) } else { panel_bg() };
    }
    for mut color in &mut title {
        color.0 = if ready { GOLD_HI } else { CREAM };
    }
    for (mut transform, mut rim) in &mut prompt {
        let pulse = if ready { 0.5 + 0.5 * (g.t as f32 * 5.0).sin() } else { 0.0 };
        transform.scale = Vec2::splat(1.0 + 0.07 * pulse);
        rim.width = Val::Px(if ready { 2.0 + 2.0 * pulse } else { 0.0 });
        rim.color = Color::WHITE;
    }
    if let Some(id) = g.run.pos {
        let goal = g.run.arena(id).goal();
        for (mut text, mut color) in &mut goals {
            if g.busy() && !text.0.is_empty() { continue; }
            let earned = (goal.met)(c);
            let label = if earned { format!("Bonus earned +{ARENA_BONUS}") } else { format!("{} +{ARENA_BONUS}", goal.label) };
            if text.0 != label {
                text.0 = label;
                color.0 = if earned { hex(0x86ffa0) } else { GOLD_HI };
            }
        }
    }
}

fn pile_button(p: &mut ChildSpawnerCommands, a: &UiAssets, x: f32, y: f32, label: &str, pile: Pile) {
    p.spawn((Button, Act(Cmd::Open(Modal::Pile(pile))), Node { position_type: PositionType::Absolute, left: Val::Px(x), top: Val::Px(y), width: Val::Px(54.0), height: Val::Px(54.0), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(hex(0x22388a)), BorderColor::all(GOLD_LO), BorderRadius::all(Val::Px(10.0)), BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.5), Val::Px(0.0), Val::Px(3.0), Val::Px(0.0), Val::Px(2.0)))).with_children(|c| {
        c.spawn((PileCount(pile), disp_text(a, "0", 20.0, Color::WHITE)));
        c.spawn(body(a, label, 8.5, CREAM));
    });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn hud_update(
    g: Res<DeckGame>,
    ui: Res<DeckUi>,
    mut hp_fill: Query<&mut Node, (With<HpFill>, Without<MomPip>)>,
    mut texts: ParamSet<(
        Query<&mut Text, With<HpText>>,
        Query<&mut Text, With<ShellText>>,
        Query<&mut Text, With<TurnText>>,
        Query<&mut Text, With<HintText>>,
        Query<&mut Text, With<MomText>>,
        Query<&mut Text, With<ChainText>>,
        Query<(&PileCount, &mut Text)>,
        Query<(&PotionLabel, &mut Text)>,
    )>,
    mut pips: Query<(&MomPip, &mut BackgroundColor)>,
    mut potion_btn: Query<(&PotionSlot, &mut BackgroundColor, &mut BorderColor), Without<MomPip>>,
    status_row: Query<(Entity, Option<&Children>), With<StatusRow>>,
    mut commands: Commands,
    assets: Option<Res<UiAssets>>,
    mut last_st: Local<Option<(Entity, u64)>>,
) {
    if g.run.screen != Screen::Combat {
        return;
    }
    let d = &g.disp;
    let set = |t: &mut Text, s: String| {
        if t.0 != s {
            t.0 = s;
        }
    };
    for mut n in &mut hp_fill {
        let w = Val::Percent((d.hp as f32 / d.max_hp.max(1) as f32 * 100.0).clamp(0.0, 100.0));
        if n.width != w {
            n.width = w;
        }
    }
    for mut t in texts.p0().iter_mut() {
        set(&mut t, format!("{} / {}", d.hp, d.max_hp));
    }
    for mut t in texts.p1().iter_mut() {
        set(&mut t, if d.shell > 0 { format!("SHELL {}", d.shell) } else { String::new() });
    }
    let cue = turn_cue(&g);
    for mut t in texts.p2().iter_mut() {
        let label = if let Some(message) = cue {
            message.to_string()
        } else if d.enemy_turn {
            "FOES ACT".to_string()
        } else if let Some(id) = g.run.pos {
            format!("{}  /  Turn {}", g.run.arena(id).name(), d.turn.max(1))
        } else {
            format!("TURN {}", d.turn.max(1))
        };
        set(&mut t, label);
    }
    let incoming = g.combat().map_or(0, |c| (c.incoming() - d.shell).max(0));
    // Keep the current threat visible when a card is selected, even with control hints off.
    let tip = |s: &str| {
        crate::hints::note(s);
        if crate::hints::show() { format!("{s}  /  Incoming {incoming}") } else { format!("Incoming {incoming}") }
    };
    // With multiple targets wait for aim, unless the same card affects everyone.
    let preview = g.combat().and_then(|c| {
        let card = c.hand.get(g.selected?)?.card;
        let target = if card.targeted() && c.living() > 1 { g.aim? } else { c.alive_foes().next()? };
        ui.preview.get(target).copied().flatten()
    });
    let hint = if d.enemy_turn || g.busy() {
        String::new()
    } else if cue.is_some() {
        format!("Incoming {incoming}  /  End turn >")
    } else if let Some(h) = g.selected {
        match g.combat().and_then(|c| c.hand.get(h)) {
            Some(i) if i.card.def().unplayable => format!("Unplayable / Incoming {incoming}"),
            Some(i) if g.combat().is_some_and(|c| c.can_play(h) == Err(PlayErr::NeedMomentum)) =>
                format!("Need {} more / Incoming {incoming}", i.card.cost().max(1) - d.momentum),
            Some(_) if preview.is_some_and(|p| p.incoming != incoming) => {
                let p = preview.unwrap();
                let label = if p.stuns { "Stun" } else { "Incoming" };
                format!("{label}  {incoming} > {}", p.incoming)
            }
            Some(_) if g.combat().is_some_and(|c| c.links(h)) => format!("Chain +1 / Incoming {incoming}"),
            Some(i) if i.card.targeted() && g.combat().is_some_and(|c| c.living() > 1) => tip(if g.aim.is_some() { "Aim, Enter to play" } else { "Pick a foe" }),
            Some(_) => tip("Tap again to play"),
            None => String::new(),
        }
    } else if d.momentum == 0 && g.combat().is_some_and(|c| c.has_play()) {
        format!("Free play  /  Incoming {incoming}")
    } else if let Some(next) = g.combat().and_then(|c| c.last_move).and_then(Move::next) {
        format!("{} refunds 1  /  Incoming {incoming}", next.name())
    } else {
        format!("Incoming {incoming}")
    };
    for mut t in texts.p3().iter_mut() {
        set(&mut t, hint.clone());
    }
    for mut t in texts.p4().iter_mut() {
        set(&mut t, d.momentum.to_string());
    }
    for mut t in texts.p5().iter_mut() {
        set(&mut t, if d.chain >= 1 { format!("CHAIN x{}", d.chain + 1) } else { String::new() });
    }
    for (pc, mut t) in texts.p6().iter_mut() {
        let s = match pc.0 {
            Pile::Draw => d.draw_n.to_string(),
            Pile::Discard => d.discard_n.to_string(),
            Pile::Exhaust => format!("EXH {}", d.exhaust_n),
        };
        set(&mut t, s);
    }
    for (pl, mut t) in texts.p7().iter_mut() {
        set(&mut t, d.potions[pl.0].map_or("-".to_string(), |p| p.name()[..1].to_string()));
    }
    for (pip, mut bg) in &mut pips {
        let on = (pip.0 as i32) < d.momentum;
        let col = if on {
            if d.chain >= 2 { hex(0xff9a2a) } else { hex(0xffd83a) }
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.1)
        };
        if bg.0 != col {
            bg.0 = col;
        }
    }
    for (slot, mut bg, mut border) in &mut potion_btn {
        let has = d.potions[slot.0].is_some();
        let c = if has { hex(0x2e8f55) } else { hex(0x14202a) };
        if bg.0 != c {
            bg.0 = c;
        }
        let bc = if has { GOLD_HI } else { NAVY };
        if border.top != bc {
            *border = BorderColor::all(bc);
        }
    }
    // Status chips under the HP bar.
    let h = st_hash(&d.st);
    if let (Some(a), Ok((row, kids))) = (assets, status_row.single()) {
        if *last_st != Some((row, h)) {
            *last_st = Some((row, h));
            if let Some(kids) = kids {
                for k in kids.iter() {
                    commands.entity(k).despawn();
                }
            }
            let st = d.st;
            commands.entity(row).with_children(|p| status_chips(p, &a, &st, 9.0));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Foe plates
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn foe_plates(
    mut commands: Commands,
    g: Res<DeckGame>,
    assets: Option<Res<UiAssets>>,
    mut ui: ResMut<DeckUi>,
    mut plates: Query<(&FoePlate, &mut Node, &mut Visibility)>,
    mut texts: ParamSet<(Query<(&FoeIntentText, &mut Text)>, Query<(&FoeIntentName, &mut Text)>, Query<(&FoeHpText, &mut Text)>, Query<(&FoeShellText, &mut Text)>)>,
    mut badges: Query<(&FoeIntentBadge, &mut BackgroundColor), Without<FoeHpFill>>,
    mut fills: Query<(&FoeHpFill, &mut Node), Without<FoePlate>>,
    mut borders: Query<(&FoeBorder, &mut BorderColor)>,
    mut ring: Query<(&mut Node, &mut Visibility, &mut BorderColor), (With<AimRing>, Without<FoeBorder>, Without<FoePlate>, Without<FoeHpFill>)>,
    status_rows: Query<(Entity, &FoeStatusRow, Option<&Children>)>,
    area: Res<SafeArea>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Some(a) = assets else { return };
    if g.run.screen != Screen::Combat {
        return;
    }
    let win = windows.single().map_or(Vec2::new(874.0, 402.0), |w| w.size());
    let Some(root) = ui.root else { return };
    // Spawn missing plates (and the aim ring with the first one).
    while ui.plates.len() < g.disp.foes.len() {
        let i = ui.plates.len();
        if i == 0 {
            let r = commands.spawn((XpEntity, AimRing, Node { position_type: PositionType::Absolute, width: Val::Px(0.0), height: Val::Px(0.0), border: UiRect::all(Val::Px(4.0)), ..default() }, BorderColor::all(GOLD_HI), BorderRadius::MAX, Visibility::Hidden)).id();
            commands.entity(root).add_child(r);
        }
        let e = commands
            .spawn((XpEntity, FoePlate(i), Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Px(PLATE_W), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(1.0), ..default() }, Visibility::Hidden))
            .with_children(|p| {
                p.spawn((FoeIntentBadge(i), Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)), border: UiRect::all(Val::Px(2.0)), min_width: Val::Px(54.0), justify_content: JustifyContent::Center, ..default() }, BackgroundColor(hex(0xd9382c)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(11.0)))).with_children(|b| {
                    b.spawn((FoeIntentText(i), Text::new("ATK"), font(&a.display, 15.0), TextColor(Color::WHITE), TextShadow { offset: Vec2::new(0.0, 1.5), color: NAVY }));
                });
                p.spawn((FoeIntentName(i), body(&a, "", 10.0, CREAM), TextLayout::justify(Justify::Center),
                    BackgroundColor(panel_bg()), Node { padding: UiRect::horizontal(Val::Px(3.0)), ..default() }));
                p.spawn((FoeBorder(i), Node { width: Val::Px(PLATE_W - 14.0), height: Val::Px(16.0), border: UiRect::all(Val::Px(2.0)), overflow: Overflow::clip(), margin: UiRect::top(Val::Px(1.0)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.04, 0.14, 0.9)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(8.0)))).with_children(|b| {
                    b.spawn((FoeHpFill(i), Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(hex(0xe5502a))));
                    b.spawn(Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|t| {
                        t.spawn((FoeHpText(i), body(&a, "", 10.0, Color::WHITE)));
                    });
                });
                p.spawn((FoeShellText(i), body(&a, "", 10.0, hex(0x8fd0ff))));
                p.spawn((FoeStatusRow(i, 0), Node { column_gap: Val::Px(3.0), flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, max_width: Val::Px(PLATE_W), min_height: Val::Px(12.0), ..default() }));
            })
            .id();
        commands.entity(root).add_child(e);
        ui.plates.push(e);
    }
    for (pl, mut node, mut vis) in &mut plates {
        let i = pl.0;
        let fs = g.foe_screen.get(i).copied().unwrap_or_default();
        let alive = g.disp.foes.get(i).is_some_and(|f| f.alive) && g.foes3d.get(i).is_some_and(|f| f.died.is_none());
        let on = fs.on && alive;
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        if on {
            // Leave the crown and eyes visible on the tall solo fliers.
            let flier = g.disp.foes.len() == 1 && g.disp.foes[i].kind.info().model.is_none();
            let center = if flier { fs.center.x - 0.40 * win.y } else { fs.center.x };
            let x = (center - PLATE_W / 2.0).clamp(2.0, (win.x - area.right.max(8.0) - 64.0 - PLATE_W).max(2.0));
            let y = if flier { (fs.top.y - 18.0).max(48.0) } else { (fs.top.y - 74.0).max(36.0) };
            node.left = Val::Px(x);
            node.top = Val::Px(y);
        }
    }
    let selection = g.selected.filter(|&h| !g.busy() && g.combat().is_some_and(|c| c.can_play(h).is_ok()));
    let Some(core) = g.combat() else { return };
    let selected_targeted = selection.is_some_and(|h| core.hand[h].card.targeted());
    let key = selection.map(|h| (h, g.q_end));
    if key != ui.preview_key {
        ui.preview_key = key;
        ui.preview = (0..core.foes.len()).map(|i| selection.and_then(|h| core.preview_play(h, i))).collect();
    }
    for (b, mut bg) in &mut badges {
        if let Some(f) = g.disp.foes.get(b.0) {
            let col = if f.intent.counter == Some(Counter::Stunned) { hex(0x148862) } else { intent_color(f.intent.category()) };
            if bg.0 != col {
                bg.0 = col;
            }
        }
    }
    for (b, mut border) in &mut borders {
        let aimed = g.aim == Some(b.0);
        let c = if aimed { Color::WHITE } else if selected_targeted && g.disp.foes.get(b.0).is_some_and(|f| f.alive) { GOLD_HI } else { NAVY };
        if border.top != c {
            *border = BorderColor::all(c);
        }
    }
    // The aim ring: a pulsing gold ring around the aimed foe's body.
    for (mut node, mut vis, mut col) in &mut ring {
        let target = g.aim.and_then(|a| g.foe_screen.get(a).copied().filter(|s| s.on));
        if let Some(fs) = target {
            let w = (fs.half_w * 2.0 + 26.0).max(70.0);
            let h = ((fs.bottom.y - fs.top.y) + 26.0).max(70.0);
            node.width = Val::Px(w);
            node.height = Val::Px(h);
            node.left = Val::Px(fs.center.x - w / 2.0);
            node.top = Val::Px((fs.top.y + fs.bottom.y) / 2.0 - h / 2.0);
            let pulse = 0.65 + 0.35 * (g.t as f32 * 7.0).sin();
            *col = BorderColor::all(Color::srgb(1.0, 0.85 * pulse + 0.15, 0.25 + 0.5 * (1.0 - pulse)));
            *vis = Visibility::Inherited;
        } else if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
    let set = |t: &mut Text, s: String| {
        if t.0 != s {
            t.0 = s;
        }
    };
    for (it, mut t) in texts.p0().iter_mut() {
        let Some(f) = g.disp.foes.get(it.0) else { continue };
        let text = intent_label(f, core, it.0, &g);
        set(&mut t, text);
    }
    for (it, mut t) in texts.p1().iter_mut() {
        let Some(f) = g.disp.foes.get(it.0) else { continue };
        let stuns = ui.preview.get(it.0).copied().flatten().is_some_and(|p| p.stuns);
        let label = match f.intent.counter {
            _ if stuns => "Will stun!".to_string(),
            Some(Counter::Chain) => format!("{}\nChain 2 to stun", f.intent.name),
            Some(Counter::Shell(n)) => format!("{}\nShell {}/{} to stun", f.intent.name, g.disp.shell, n),
            Some(Counter::Stunned) => "Attack cancelled".to_string(),
            None => format!("{} - {}", f.kind.name(), f.intent.name),
        };
        set(&mut t, label);
    }
    for (it, mut t) in texts.p2().iter_mut() {
        let Some(f) = g.disp.foes.get(it.0) else { continue };
        let preview = ui.preview.get(it.0).copied().flatten().map(|p| p.foe_hp);
        let label = match preview {
            Some(0) => format!("{} > KO", f.hp),
            Some(hp) if hp != f.hp => format!("{} > {hp} HP", f.hp),
            _ => format!("{}/{}", f.hp, f.max_hp),
        };
        set(&mut t, label);
    }
    for (it, mut t) in texts.p3().iter_mut() {
        let Some(f) = g.disp.foes.get(it.0) else { continue };
        set(&mut t, if f.shell > 0 { format!("SHELL {}", f.shell) } else { String::new() });
    }
    for (fl, mut n) in &mut fills {
        let Some(f) = g.disp.foes.get(fl.0) else { continue };
        let w = Val::Percent((f.hp as f32 / f.max_hp.max(1) as f32 * 100.0).clamp(0.0, 100.0));
        if n.width != w {
            n.width = w;
        }
    }
    for (e, row, kids) in &status_rows {
        let Some(f) = g.disp.foes.get(row.0) else { continue };
        let h = st_hash(&f.st);
        if h != row.1 {
            if let Some(kids) = kids {
                for k in kids.iter() {
                    commands.entity(k).despawn();
                }
            }
            let st = f.st;
            let a2 = a.clone();
            commands.entity(e).insert(FoeStatusRow(row.0, h)).with_children(|p| status_chips(p, &a2, &st, 8.5));
        }
    }
}

const PLATE_W: f32 = 118.0;

fn intent_label(f: &DFoe, core: &Combat, i: usize, g: &DeckGame) -> String {
    let it = f.intent;
    if it.counter == Some(Counter::Stunned) {
        return "STUNNED".to_string();
    }
    if it.winding {
        return "!!".to_string();
    }
    // Damage as it will land right now (statuses included), from the display state.
    let _ = (core, i, g);
    let mut parts = vec![];
    if it.attacks() {
        let per = apply_damage_mods(it.dmg, &f.st, &g.disp.st);
        parts.push(if it.hits > 1 { format!("{}x{}", per, it.hits) } else { per.to_string() });
    }
    if it.shell > 0 && !it.attacks() {
        parts.push(format!("+{}", it.shell));
    }
    if parts.is_empty() {
        parts.push(
            match it.category() {
                IntentIcon::Buff => "BUFF",
                IntentIcon::Debuff => "HEX",
                IntentIcon::Guard => "GUARD",
                _ => "?",
            }
            .to_string(),
        );
    }
    let tag = match it.category() {
        IntentIcon::Attack => "ATK ",
        IntentIcon::Guard => "DEF ",
        _ => "",
    };
    let extra = if it.attacks() && (it.shell > 0 || it.buff.is_some() || it.debuff.is_some() || it.junk > 0) { "+" } else { "" };
    format!("{tag}{}{extra}", parts.join(" "))
}

// ---------------------------------------------------------------------------------------------
// The hand
// ---------------------------------------------------------------------------------------------

fn hand_layout(n: usize, win: Vec2, area: &SafeArea) -> Vec<(Vec2, f32)> {
    let l = area.left + 68.0;
    let r = win.x - area.right.max(8.0) - 92.0;
    let center = (l + r) / 2.0;
    let step = if n <= 1 { 0.0 } else { (CARD_W + 4.0).min((r - l - CARD_W) / (n as f32 - 1.0)) };
    let by = win.y - area.bottom.max(6.0) - CARD_H / 2.0 - 2.0;
    let mid = (n as f32 - 1.0) / 2.0;
    (0..n)
        .map(|i| {
            let o = i as f32 - mid;
            (Vec2::new(center + o * step, by - 5.0 + (o * o * 1.2).min(6.0)), o * 0.025)
        })
        .collect()
}

fn pile_pos(win: Vec2, area: &SafeArea, discard: bool) -> Vec2 {
    let y = win.y - area.bottom.max(6.0) - 31.0;
    if discard { Vec2::new(win.x - area.right.max(8.0) - 84.0 + 33.0, y) } else { Vec2::new(area.left + 4.0 + 27.0, y) }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn hand_sync(
    mut commands: Commands,
    g: Res<DeckGame>,
    assets: Option<Res<UiAssets>>,
    ui: Res<DeckUi>,
    area: Res<SafeArea>,
    windows: Query<&Window, With<PrimaryWindow>>,
    time: Res<Time>,
    mut cards: Query<(Entity, &mut CardEnt, &mut Node, &mut UiTransform, &mut ZIndex)>,
    mut dims: Query<(&CardDim, &mut BackgroundColor), Without<CardEnt>>,
    mut links: Query<(&CardLink, &mut BorderColor), (Without<CardEnt>, Without<CardDim>)>,
) {
    let Some(a) = assets else { return };
    let Some(hand_root) = ui.hand_root else { return };
    if g.run.screen != Screen::Combat {
        return;
    }
    let win = windows.single().map_or(Vec2::new(874.0, 402.0), |w| w.size());
    let dt = time.delta_secs().min(0.05);
    let draw_pos = pile_pos(win, &area, false);
    let disc_pos = pile_pos(win, &area, true);
    let existing: HashMap<u32, Entity> = cards.iter().map(|(e, c, ..)| (c.uid, e)).collect();
    // Spawn new hand cards at the draw pile.
    for inst in &g.disp.hand {
        if !existing.contains_key(&inst.uid) {
            let e = commands
                .spawn((XpEntity, CardEnt { uid: inst.uid, card: inst.card, pos: draw_pos, scale: 0.3, rot: -0.4, leaving: None, born: g.t }, Node { position_type: PositionType::Absolute, left: Val::Px(draw_pos.x - CARD_W / 2.0), top: Val::Px(draw_pos.y - CARD_H / 2.0), ..default() }, UiTransform::from_scale(Vec2::splat(0.3)), ZIndex(0)))
                .id();
            commands.entity(e).with_children(|p| {
                card_face(p, &a, inst.card, 1.0, inst.uid);
            });
            commands.entity(hand_root).add_child(e);
        }
    }
    let layout = hand_layout(g.disp.hand.len(), win, &area);
    let sel_uid = g.selected.and_then(|h| g.disp.hand.get(h)).map(|i| i.uid);
    let core = g.combat();
    let busy = g.busy();
    for (e, mut c, mut node, mut tf, mut z) in &mut cards {
        // Where should it be?
        let slot = g.disp.hand.iter().position(|i| i.uid == c.uid);
        let drag = ui.drag.filter(|d| d.uid == c.uid && d.moved);
        let (target, tscale, trot) = if let Some(i) = slot {
            if c.leaving.is_some() {
                c.leaving = None;
            }
            let (p, r) = layout[i];
            let mut p = p;
            let mut s = 1.0;
            if sel_uid == Some(c.uid) {
                p.y -= 44.0;
                s = 1.32;
            }
            if let Some(d) = drag {
                p = d.pos;
                s = 1.15;
            }
            (p, s, if sel_uid == Some(c.uid) || drag.is_some() { 0.0 } else { r })
        } else {
            if c.leaving.is_none() {
                let how = g.leave.get(&c.uid).copied().unwrap_or(Leave::Discard);
                c.leaving = Some((how, g.t));
            }
            let (how, t0) = c.leaving.unwrap();
            match how {
                Leave::Play => (Vec2::new(win.x * 0.5, win.y * 0.45), if g.t - t0 > 0.22 { 0.0 } else { 1.3 }, 0.0),
                Leave::Discard => (disc_pos, 0.15, 0.6),
                Leave::Exhaust => (c.pos + Vec2::new(0.0, -50.0), if g.t - t0 > 0.12 { 0.0 } else { 1.4 }, 0.3),
            }
        };
        let k = 1.0 - (-(if c.leaving.is_some() { 16.0 } else { 20.0 }) * dt).exp();
        let k = if drag.is_some() { 1.0 } else { k };
        c.pos = c.pos.lerp(target, k);
        c.scale += (tscale - c.scale) * k;
        c.rot += (trot - c.rot) * k;
        node.left = Val::Px(c.pos.x - CARD_W / 2.0);
        node.top = Val::Px(c.pos.y - CARD_H / 2.0);
        tf.scale = Vec2::splat(c.scale.max(0.001));
        tf.rotation = Rot2::radians(c.rot);
        let zi = if drag.is_some() { 60 } else if sel_uid == Some(c.uid) { 50 } else { slot.map_or(0, |i| i as i32 + 1) };
        if z.0 != zi {
            z.0 = zi;
        }
        if let Some((_, t0)) = c.leaving {
            if g.t - t0 > 0.5 || c.scale < 0.02 {
                commands.entity(e).despawn();
            }
        }
        let _ = c.born;
    }
    // Affordability dimming and chain-link glow.
    if let Some(core) = core {
        for (dim, mut bg) in &mut dims {
            let Some(idx) = core.hand.iter().position(|i| i.uid == dim.0) else { continue };
            let playable = core.can_play(idx).is_ok();
            let want = Color::srgba(0.0, 0.0, 0.05, if busy || playable { 0.0 } else if sel_uid == Some(dim.0) { 0.15 } else { 0.55 });
            if bg.0 != want {
                bg.0 = want;
            }
        }
        for (l, mut bc) in &mut links {
            let Some(idx) = core.hand.iter().position(|i| i.uid == l.0) else { continue };
            let playable = !busy && core.can_play(idx).is_ok();
            let want = if playable && core.links(idx) {
                hex(0xffbf27)
            } else if playable && core.momentum == 0 {
                hex(0x56ffbb)
            } else {
                Color::NONE
            };
            if bc.top != want {
                *bc = BorderColor::all(want);
            }
        }
    }
}

struct Ptr {
    pos: Option<Vec2>,
    down: bool,
    pressed: bool,
    released: bool,
}

fn pointer(windows: &Query<&Window, With<PrimaryWindow>>, mouse: &ButtonInput<MouseButton>, touches: &Touches) -> Ptr {
    if let Some(t) = touches.iter().next() {
        return Ptr { pos: Some(t.position()), down: true, pressed: touches.iter_just_pressed().next().is_some(), released: false };
    }
    if let Some(t) = touches.iter_just_released().next() {
        return Ptr { pos: Some(t.position()), down: false, pressed: false, released: true };
    }
    let pos = windows.single().ok().and_then(|w| w.cursor_position());
    Ptr { pos, down: mouse.pressed(MouseButton::Left), pressed: mouse.just_pressed(MouseButton::Left), released: mouse.just_released(MouseButton::Left) }
}

#[allow(clippy::too_many_arguments)]
fn hand_input(
    mut g: ResMut<DeckGame>,
    mut ui: ResMut<DeckUi>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    state: Res<AppState>,
    area: Res<SafeArea>,
    cards: Query<&CardEnt>,
) {
    if *state != AppState::Playing || g.run.screen != Screen::Combat || g.modal != Modal::None {
        ui.drag = None;
        return;
    }
    let win = windows.single().map_or(Vec2::new(874.0, 402.0), |w| w.size());
    let ptr = pointer(&windows, &mouse, &touches);
    let idle = !g.busy() && g.combat().is_some_and(|c| !c.over());
    // Keyboard / gamepad.
    let n = g.combat().map_or(0, |c| c.hand.len());
    let mut left = keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA);
    let mut right = keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD);
    let mut confirm = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space);
    let mut cancel = keys.just_pressed(KeyCode::Backspace) || keys.just_pressed(KeyCode::KeyQ);
    let mut end = keys.just_pressed(KeyCode::KeyE);
    for pad in &pads {
        left |= pad.just_pressed(GamepadButton::DPadLeft);
        right |= pad.just_pressed(GamepadButton::DPadRight);
        confirm |= pad.just_pressed(GamepadButton::South);
        cancel |= pad.just_pressed(GamepadButton::East);
        end |= pad.just_pressed(GamepadButton::North);
    }
    // Gamepad shortcuts for the combat side buttons: X deck, Select help, LT draw pile, RT discard pile, RB exhaust pile,
    // LB the first potion (drink or throw at the first living foe).
    for pad in &pads {
        if pad.just_pressed(GamepadButton::West) {
            g.cmds.push(Cmd::Open(Modal::Deck));
        }
        if pad.just_pressed(GamepadButton::Select) {
            g.cmds.push(Cmd::Open(Modal::Help));
        }
        if pad.just_pressed(GamepadButton::LeftTrigger2) {
            g.cmds.push(Cmd::Open(Modal::Pile(Pile::Draw)));
        }
        if pad.just_pressed(GamepadButton::RightTrigger2) {
            g.cmds.push(Cmd::Open(Modal::Pile(Pile::Discard)));
        }
        if pad.just_pressed(GamepadButton::RightTrigger) {
            g.cmds.push(Cmd::Open(Modal::Pile(Pile::Exhaust)));
        }
        if idle && pad.just_pressed(GamepadButton::LeftTrigger) {
            if let Some(slot) = g.run.potions.iter().position(|p| p.is_some()) {
                let t = g.combat().and_then(|c| c.alive_foes().next());
                g.cmds.push(Cmd::Potion(slot, t));
            }
        }
    }
    if idle {
        for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9].iter().enumerate() {
            if keys.just_pressed(*k) && i < n {
                activate(&mut g, i);
            }
        }
        // Aiming a targeted card at one of several foes: left / right walk the foes, confirm plays, cancel goes back to the hand.
        let sel_targeted = g.selected.and_then(|h| g.combat().and_then(|c| c.hand.get(h))).is_some_and(|i| i.card.targeted());
        let living = g.combat().map_or(0, |c| c.living());
        if !sel_targeted || living < 2 || g.selected.is_none() {
            g.aim = None;
        } else if g.aim.is_some_and(|a| !g.disp.foes.get(a).is_some_and(|f| f.alive)) {
            g.begin_aim();
        }
        if g.aim.is_some() {
            if left || right {
                g.move_aim(if right { 1 } else { -1 });
                left = false;
                right = false;
            }
            if confirm {
                if let (Some(h), Some(t)) = (g.selected, g.aim) {
                    if g.combat().is_some_and(|c| c.can_play(h).is_ok()) {
                        g.cmds.push(Cmd::Play(h, Some(t)));
                    }
                }
                confirm = false;
            }
            if cancel {
                g.aim = None;
                cancel = false;
            }
        }
        if left || right {
            let cur = g.selected.unwrap_or(if right { n.saturating_sub(1) } else { 0 });
            let next = if right { (cur + 1) % n.max(1) } else { (cur + n.max(1) - 1) % n.max(1) };
            if n > 0 {
                g.selected = Some(next);
                g.aim = None;
            }
        }
        if confirm {
            if let Some(h) = g.selected {
                activate(&mut g, h);
            }
        }
        if cancel {
            g.selected = None;
        }
        if end {
            g.cmds.push(Cmd::EndTurn);
        }
    }
    // Pointer.
    let layout = hand_layout(g.disp.hand.len(), win, &area);
    let sel_uid = g.selected.and_then(|h| g.disp.hand.get(h)).map(|i| i.uid);
    let hit = |p: Vec2| -> Option<usize> {
        // Topmost first: the selected card, then right to left.
        let rect = |i: usize| -> (Vec2, Vec2) {
            let uid = g.disp.hand[i].uid;
            let (c, scale) = cards.iter().find(|c| c.uid == uid).map_or((layout[i].0, 1.0), |c| (c.pos, c.scale.max(0.5)));
            (c, Vec2::new(CARD_W, CARD_H) * scale / 2.0)
        };
        let mut order: Vec<usize> = (0..g.disp.hand.len()).collect();
        order.sort_by_key(|i| if Some(g.disp.hand[*i].uid) == sel_uid { 1000 } else { *i });
        order.into_iter().rev().find(|i| {
            let (c, h) = rect(*i);
            (p.x - c.x).abs() <= h.x && (p.y - c.y).abs() <= h.y
        })
    };
    if let Some(p) = ptr.pos {
        if ptr.pressed && idle {
            if let Some(i) = hit(p) {
                ui.drag = Some(DragInfo { uid: g.disp.hand[i].uid, idx: i, start: p, pos: p, moved: false });
            }
        } else if let Some(d) = ui.drag.as_mut() {
            if ptr.down || ptr.released {
                d.pos = p;
                if (p - d.start).length() > 16.0 {
                    d.moved = true;
                }
            }
        }
    }
    if ptr.released {
        let released_at = ptr.pos;
        if let Some(d) = ui.drag.take() {
            if let Some(core_idx) = g.hand_index_of(d.uid) {
                if d.moved {
                    let p = released_at.unwrap_or(d.pos);
                    let hand_top = win.y - area.bottom.max(6.0) - CARD_H - 10.0;
                    if p.y < hand_top - 8.0 && idle {
                        let card = g.combat().unwrap().hand[core_idx].card;
                        if card.targeted() {
                            let target = foe_at(&g, p, 40.0).or_else(|| nearest_foe(&g, p));
                            if let Some(t) = target {
                                g.cmds.push(Cmd::Play(core_idx, Some(t)));
                            }
                        } else {
                            g.cmds.push(Cmd::Play(core_idx, None));
                        }
                    }
                } else {
                    activate(&mut g, core_idx);
                }
            }
        } else if idle {
            // A tap on a foe with a targeted card selected plays it; a tap on empty stage deselects.
            if let (Some(p), Some(h)) = (released_at, g.selected) {
                let targeted = g.combat().and_then(|c| c.hand.get(h)).is_some_and(|i| i.card.targeted());
                if targeted {
                    if let Some(t) = foe_at(&g, p, 14.0) {
                        g.cmds.push(Cmd::Play(h, Some(t)));
                        return;
                    }
                }
                if p.y < win.y - area.bottom - CARD_H - 20.0 && p.y > 70.0 {
                    g.selected = None;
                }
            }
        }
    }
}

fn foe_at(g: &DeckGame, p: Vec2, pad: f32) -> Option<usize> {
    g.disp.foes.iter().enumerate().filter(|(i, f)| f.alive && g.foe_screen.get(*i).is_some_and(|s| s.on)).find_map(|(i, _)| {
        let s = g.foe_screen[i];
        let (x0, x1) = (s.center.x - s.half_w - pad, s.center.x + s.half_w + pad);
        let (y0, y1) = (s.top.y - 70.0 - pad, s.bottom.y + pad);
        (p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1).then_some(i)
    })
}

fn nearest_foe(g: &DeckGame, p: Vec2) -> Option<usize> {
    g.disp.foes.iter().enumerate().filter(|(i, f)| f.alive && g.foe_screen.get(*i).is_some_and(|s| s.on)).min_by(|(a, _), (b, _)| g.foe_screen[*a].center.distance(p).partial_cmp(&g.foe_screen[*b].center.distance(p)).unwrap()).map(|(i, _)| i)
}

/// Tap on card `h`: select it; tap the selected card again to play it (untargeted or a single foe).
fn activate(g: &mut DeckGame, h: usize) {
    let Some(core) = g.combat() else { return };
    let Some(inst) = core.hand.get(h) else { return };
    if g.selected == Some(h) {
        if core.can_play(h).is_err() {
            return;
        }
        if inst.card.targeted() {
            let alive: Vec<usize> = core.alive_foes().collect();
            if alive.len() == 1 {
                g.cmds.push(Cmd::Play(h, Some(alive[0])));
            } else if g.aim.is_none() {
                // Several foes: confirming a selected targeted card starts aiming (left / right, confirm) instead of doing nothing.
                g.begin_aim();
            }
        } else {
            g.cmds.push(Cmd::Play(h, None));
        }
    } else {
        g.selected = Some(h);
        g.aim = None;
    }
}

// ---------------------------------------------------------------------------------------------
// Buttons: pointer, keyboard focus, gamepad
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn button_input(
    mut g: ResMut<DeckGame>,
    mut ui: ResMut<DeckUi>,
    pressed: Query<(&Interaction, &Act), Changed<Interaction>>,
    all: Query<(Entity, &Act)>,
    mut outlines: Query<(Entity, &mut Outline), With<Act>>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    state: Res<AppState>,
) {
    if *state != AppState::Playing {
        return;
    }
    for (i, act) in &pressed {
        if *i == Interaction::Pressed {
            let cmd = match act.0 {
                Cmd::Potion(s, _) => {
                    // Potions: drink out of combat; in combat throw at the only foe or first living one.
                    if g.run.screen == Screen::Combat {
                        let t = g.combat().and_then(|c| c.alive_foes().next());
                        Cmd::Potion(s, t)
                    } else {
                        Cmd::DrinkTonic(s)
                    }
                }
                c => c,
            };
            g.cmds.push(cmd);
        }
    }
    // Keyboard / gamepad focus over Act buttons (non-combat screens and modals).
    let combat_idle = g.run.screen == Screen::Combat && g.modal == Modal::None;
    let order: Vec<Entity> = if ui.focus_list.is_empty() { all.iter().map(|(e, _)| e).collect() } else { ui.focus_list.clone() };
    if ui.focus_list.is_empty() {
        ui.focus_list = order.clone();
    }
    // Drop dead entities.
    let live: Vec<Entity> = order.into_iter().filter(|e| all.get(*e).is_ok()).collect();
    let n = live.len();
    if combat_idle || n == 0 {
        return;
    }
    let mut step = 0i32;
    let mut go = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space);
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::Tab) {
        step = 1;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowUp) {
        step = -1;
    }
    let mut esc = false;
    for pad in &pads {
        if pad.just_pressed(GamepadButton::DPadRight) || pad.just_pressed(GamepadButton::DPadDown) {
            step = 1;
        }
        if pad.just_pressed(GamepadButton::DPadLeft) || pad.just_pressed(GamepadButton::DPadUp) {
            step = -1;
        }
        go |= pad.just_pressed(GamepadButton::South);
        esc |= pad.just_pressed(GamepadButton::East);
    }
    if esc && g.modal != Modal::None {
        g.cmds.push(Cmd::Close);
    }
    if step != 0 || go {
        ui.nav = true;
    }
    if step != 0 {
        ui.focus = ((ui.focus as i32 + step).rem_euclid(n as i32)) as usize;
    }
    ui.focus = ui.focus.min(n - 1);
    if go {
        if let Ok((_, act)) = all.get(live[ui.focus]) {
            g.cmds.push(act.0);
        }
    }
    let f = live[ui.focus];
    for (e, mut o) in outlines.iter_mut() {
        let on = e == f && ui.nav;
        let w = Val::Px(if on { 3.0 } else { 0.0 });
        if o.width != w {
            o.width = w;
            o.color = GOLD_HI;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Floaters, banner, toast
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn floaters_and_banner(
    mut g: ResMut<DeckGame>,
    ui: Res<DeckUi>,
    cameras: Query<(&Camera, &GlobalTransform), With<crate::camera::MainCamera>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut nodes: Query<(&FloaterNode, &mut Node, &mut Text, &mut TextColor, &mut Visibility, &mut TextFont), (Without<BannerText>, Without<ToastText>)>,
    mut banner: Query<(&mut Node, &mut Text, &mut TextColor, &mut Visibility), (With<BannerText>, Without<FloaterNode>, Without<ToastText>)>,
    mut toast: Query<(&mut Node, &mut Text, &mut Visibility), (With<ToastText>, Without<FloaterNode>, Without<BannerText>)>,
) {
    let _ = &ui;
    let win = windows.single().map_or(Vec2::new(874.0, 402.0), |w| w.size());
    let t = g.t;
    g.floaters.retain(|f| t - f.t0 < 1.3);
    let cam = cameras.single().ok();
    for (fl, mut node, mut text, mut color, mut vis, mut tf) in &mut nodes {
        let f = g.floaters.get(fl.0);
        match (f, cam) {
            (Some(f), Some((camera, gt))) => {
                let age = (t - f.t0) as f32;
                let rise = age * 34.0;
                if let Ok(p) = camera.world_to_viewport(gt, f.pos) {
                    if text.0 != f.text {
                        text.0 = f.text.clone();
                    }
                    let size = if f.big { 26.0 } else { 17.0 };
                    if tf.font_size != FontSize::Px(size) {
                        tf.font_size = FontSize::Px(size);
                    }
                    let w = f.text.len() as f32 * size * 0.28;
                    node.left = Val::Px(p.x - w);
                    node.top = Val::Px(p.y - rise - 20.0);
                    let alpha = (1.0 - ((age - 0.8) / 0.5).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                    color.0 = f.color.with_alpha(alpha);
                    *vis = Visibility::Inherited;
                    continue;
                }
                *vis = Visibility::Hidden;
            }
            _ => {
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
            }
        }
    }
    if let Ok((mut node, mut text, mut color, mut vis)) = banner.single_mut() {
        match &g.banner {
            Some((s, t0, c)) => {
                let age = (t - t0) as f32;
                if text.0 != *s {
                    text.0 = s.clone();
                }
                let w = s.len() as f32 * 11.0;
                node.left = Val::Px(win.x / 2.0 - w);
                node.top = Val::Px(win.y * 0.30 - age * 8.0);
                let alpha = (1.0 - ((age - 0.9) / 0.5).clamp(0.0, 1.0)).min((age / 0.12).clamp(0.0, 1.0));
                color.0 = c.with_alpha(alpha);
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
    if let Ok((mut node, mut text, mut vis)) = toast.single_mut() {
        match &g.toast {
            Some((s, _)) => {
                if text.0 != *s {
                    text.0 = s.clone();
                }
                node.left = Val::Px(win.x / 2.0 - s.len() as f32 * 3.4);
                node.top = Val::Px(win.y * 0.5);
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Map
// ---------------------------------------------------------------------------------------------

fn node_color(k: NodeKind) -> Color {
    match k {
        NodeKind::Battle => hex(0xc9462e),
        NodeKind::Elite => hex(0x7b3fd0),
        NodeKind::Shop => hex(0xd9a21b),
        NodeKind::Rest => hex(0xe8742a),
        NodeKind::Event => hex(0x2f9fd8),
        NodeKind::Treasure => hex(0x2d9d5a),
        NodeKind::Boss => hex(0xb01c1c),
    }
}

pub fn map_pos(n: &Node_, g: &DeckGame, rect: Rect) -> Vec2 {
    let _ = g;
    let cols = (BOSS_ROW + 1) as f32;
    let x = rect.min.x + (n.row as f32 + 0.5) / cols * rect.width();
    let y = rect.min.y + n.x * rect.height();
    Vec2::new(x, y)
}

type Node_ = super::deck_run::Node;

/// Each act's map has its own look: the castle lawn at dusk, then the high country's cold violet night.
fn act_look(act: u8) -> (Color, Color, Color, &'static str) {
    if act >= 2 {
        (hex(0x1d0f3a).with_alpha(0.88), hex(0x0d3b4a).with_alpha(0.9), hex(0x9fe7ff), "ACT 2 - THE HIGH COUNTRY")
    } else {
        (Color::srgba(0.02, 0.03, 0.12, 0.8), Color::srgba(0.05, 0.12, 0.08, 0.82), GOLD_HI, "ACT 1 - THE CASTLE LAWN")
    }
}

/// The start screen's Ascension picker: arrows either side of the chosen level and its modifier, or a locked chip.
fn ascension_picker(p: &mut ChildSpawnerCommands, a: &UiAssets, g: &DeckGame) {
    let open = g.saved.asc_unlocked;
    let cur = g.run.ascension;
    p.spawn((Node { position_type: PositionType::Absolute, left: Val::Percent(50.0), top: Val::Px(40.0), margin: UiRect::left(Val::Px(-200.0)), width: Val::Px(400.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)), border: UiRect::all(Val::Px(2.0)), row_gap: Val::Px(2.0), ..default() }, BackgroundColor(panel_bg()), BorderColor::all(if cur > 0 { hex(0xff7a5a) } else { GOLD_LO }), BorderRadius::all(Val::Px(12.0)))).with_children(|c| {
        if open == 0 {
            c.spawn(disp_text(a, "ASCENSION LOCKED", 13.0, CREAM.with_alpha(0.7)));
            c.spawn(body(a, "Win both acts to open Ascension 1: a harder climb, worth more score.", 10.0, CREAM.with_alpha(0.8)));
            return;
        }
        c.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
            let mut b = act_button(r, a, ButtonKind::Blue, 34.0, 26.0, 14.0, "<", Cmd::SetAscension(cur.saturating_sub(1)));
            if cur == 0 {
                b.insert(Disabled);
            }
            r.spawn(disp_text(a, &ascension_name(cur).to_uppercase(), 16.0, if cur > 0 { hex(0xffa07a) } else { GOLD_HI }));
            let mut b = act_button(r, a, ButtonKind::Blue, 34.0, 26.0, 14.0, ">", Cmd::SetAscension((cur + 1).min(open)));
            if cur >= open {
                b.insert(Disabled);
            }
            r.spawn(body(a, &format!("{open}/{ASCENSIONS} open"), 9.5, CREAM.with_alpha(0.75)));
        });
        let text = if cur == 0 { "The standard climb.".to_string() } else { format!("Adds: {}", ascension_text(cur)) };
        c.spawn((Text::new(clean(text)), font(&a.body, 10.0), TextColor(CREAM), TextLayout::justify(Justify::Center)));
        if cur > 1 {
            c.spawn(body(a, &format!("plus every lower level ({})", (1..cur).map(|l| l.to_string()).collect::<Vec<_>>().join(", ")), 8.5, CREAM.with_alpha(0.7)));
        }
    });
}

fn boss_choice(p: &mut ChildSpawnerCommands, a: &UiAssets, g: &DeckGame, height: f32) {
    let small = height < 355.;
    p.spawn(Node {
        width: Val::Percent(100.), flex_grow: 1., flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center, justify_content: JustifyContent::Center,
        row_gap: Val::Px(if small { 8. } else { 14. }), ..default()
    }).with_children(|col| {
        outlined(col, a, "CHOOSE YOUR BOSS", if small { 22. } else { 28. }, GOLD);
        col.spawn(Node { width: Val::Percent(100.), justify_content: JustifyContent::Center,
            column_gap: Val::Px(18.), ..default() }).with_children(|row| {
            for &id in &g.run.map.rows[BOSS_ROW] {
                let kind = g.run.boss_kind(id);
                let (accent, shade, pattern, tip) = match kind {
                    EnemyKind::FuseKing => (0xff9771, 0x842d36, "Calls guards and adds Bruises.", "Hit the whole group."),
                    EnemyKind::HoneyQueen => (0xffd85c, 0x914307, "Royal Rush hits three times.", "Chain 2 moves to stun her."),
                    EnemyKind::Bulwark => (0x91e5ff, 0x1a5096, "Summons diggers and builds Shell.", "Save a big hit for the windup."),
                    EnemyKind::StormOwl => (0xc7afff, 0x503698, "Thunderclap hits harder each cycle.", "Hold 8 Shell to stun it."),
                    _ => unreachable!(),
                };
                let hp = kind.info().hp.0 * super::deck_run::hp_percent(g.run.ascension, true) / 100;
                let size = if small { 56. } else { 82. };
                row.spawn((
                    Button, Act(Cmd::Node(id)),
                    Node { width: Val::Percent(46.), max_width: Val::Px(320.), flex_direction: FlexDirection::Column,
                        padding: UiRect::vertical(Val::Px(if small { 8. } else { 14. })),
                        align_items: AlignItems::Center, row_gap: Val::Px(if small { 4. } else { 7. }),
                        border: UiRect::all(Val::Px(3.)), ..default() },
                    BackgroundGradient::from(LinearGradient::to_bottom(vec![
                        ColorStop::percent(hex(shade), 0.), ColorStop::percent(hex(0x141638), 77.),
                    ])),
                    BorderRadius::all(Val::Px(18.)), BorderColor::all(hex(accent)),
                    Outline { width: Val::Px(0.), offset: Val::Px(3.), color: Color::WHITE },
                    BoxShadow::new(Color::BLACK.with_alpha(0.45), Val::Px(0.), Val::Px(5.), Val::Px(0.), Val::Px(4.)),
                )).with_children(|card| {
                    card.spawn((Picture::Boss(kind), ImageNode::default(), BorderRadius::MAX,
                        Node { width: Val::Px(size), height: Val::Px(size), ..default() }));
                    card.spawn(disp_text(a, kind.name(), 21., Color::WHITE));
                    card.spawn(body(a, &format!("{}   /   {} HP", g.run.arena(id).name(), hp), 11., hex(accent)));
                    card.spawn(body(a, pattern, if small { 11. } else { 12. }, CREAM));
                    card.spawn(body(a, tip, if small { 11. } else { 12. }, hex(accent)));
                    card.spawn((Node { padding: UiRect::axes(Val::Px(28.), Val::Px(4.)),
                        margin: UiRect::top(Val::Px(3.)), ..default() },
                        BackgroundColor(hex(accent)), BorderRadius::all(Val::Px(7.))))
                        .with_children(|cta| { cta.spawn(disp_text(a, "FIGHT", 15., NAVY)); });
                });
            }
        });
        col.spawn(body(a, &format!("Win by turn 8 for +{ARENA_BONUS} coins"), 11., CREAM));
    });
}

fn build_map(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame, win: Vec2) -> Entity {
    let (tint, low, trail, act_title) = act_look(g.run.act);
    let root = screen_root(commands, area, tint);
    commands.entity(root).insert(BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(tint, 0.0), ColorStop::percent(tint, 45.0), ColorStop::percent(low, 100.0)])));
    let top = 40.0;
    let bottom = 34.0;
    let fresh = g.fresh_start();
    let top_pad = if fresh { 76.0 } else { 18.0 };
    let rect = Rect::new(area.left + 10.0, area.top + top + top_pad, win.x - area.right - 10.0, win.y - area.bottom - bottom - 6.0);
    let avail = g.run.available();
    commands.entity(root).with_children(|p| {
        top_bar(p, a, g, true);
        if avail == g.run.map.rows[BOSS_ROW] {
            boss_choice(p, a, g, win.y - area.top - area.bottom);
            return;
        }
        // The act banner, top centre (left of the picker when it is up).
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(if fresh { 112.0 } else { 40.0 }), justify_content: JustifyContent::Center, ..default() }).with_children(|c| {
            c.spawn((Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(1.0)), border: UiRect::all(Val::Px(1.5)), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.05, 0.55)), BorderColor::all(trail.with_alpha(0.7)), BorderRadius::all(Val::Px(9.0)))).with_children(|t| {
                t.spawn(disp_text(a, act_title, 11.0, trail));
            });
        });
        if fresh {
            ascension_picker(p, a, g);
        }
        // Edges as dotted trails.
        for n in &g.run.map.nodes {
            for t in &n.next {
                let (p0, p1) = (map_pos(n, g, rect), map_pos(&g.run.map.nodes[*t], g, rect));
                let walked = g.run.cleared.contains(&n.id) && (g.run.pos == Some(*t) || g.run.cleared.contains(t));
                let live = g.run.pos == Some(n.id) && avail.contains(t) || (g.run.pos.is_none() && false);
                let dots = ((p1 - p0).length() / 9.0) as i32;
                for k in 1..dots {
                    let q = p0.lerp(p1, k as f32 / dots as f32);
                    p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(q.x - 2.0), top: Val::Px(q.y - 2.0), width: Val::Px(4.0), height: Val::Px(4.0), ..default() }, BackgroundColor(if walked { trail } else if live { Color::WHITE } else { Color::srgba(1.0, 1.0, 1.0, 0.28) }), BorderRadius::all(Val::Px(2.0))));
                }
            }
        }
        for n in &g.run.map.nodes {
            let q = map_pos(n, g, rect);
            let can = avail.contains(&n.id);
            let done = g.run.cleared.contains(&n.id);
            let here = g.run.pos == Some(n.id);
            let size = if n.kind == NodeKind::Boss { 50.0 } else { 44.0 };
            let col = node_color(n.kind);
            let mut e = p.spawn((
                Button,
                Node { position_type: PositionType::Absolute, left: Val::Px(q.x - size / 2.0), top: Val::Px(q.y - size / 2.0), width: Val::Px(size), height: Val::Px(size), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(if can { 4.0 } else { 2.0 })), ..default() },
                BackgroundColor(if done { col.with_alpha(0.35) } else if can { col } else { col.with_alpha(0.55) }),
                BorderColor::from(if can { Color::WHITE } else if here { GOLD_HI } else { NAVY }),
                BorderRadius::all(Val::Px(99.0)),
                Outline { width: Val::Px(0.0), offset: Val::Px(3.0), color: GOLD_HI },
            ));
            if can {
                e.insert(Act(Cmd::Node(n.id)));
            }
            e.with_children(|b| {
                if done && !here {
                    b.spawn(disp_text(a, "OK", 14.0, CREAM));
                } else {
                    let tint = if can || here { Color::WHITE } else { Color::srgb(0.72, 0.72, 0.8) };
                    let icon = if n.kind == NodeKind::Boss { Picture::Boss(g.run.boss_kind(n.id)) } else { Picture::Pin(n.kind) };
                    b.spawn((icon, ImageNode { color: tint, ..default() },
                        Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BorderRadius::MAX));
                }
            });
            if can || here || n.kind == NodeKind::Boss {
                p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(q.x - 40.0), top: Val::Px(q.y + size / 2.0 + 1.0), width: Val::Px(80.0), justify_content: JustifyContent::Center, ..default() }).with_children(|c| {
                    let label = if here {
                        "YOU ARE HERE".into()
                    } else if n.kind == NodeKind::Boss {
                        g.run.boss_kind(n.id).name().into()
                    } else if matches!(n.kind, NodeKind::Battle | NodeKind::Elite) {
                        format!("{} +{ARENA_BONUS}", g.run.arena(n.id).goal().short)
                    } else {
                        n.kind.name().into()
                    };
                    c.spawn(body(a, &label, 9.5, if here { GOLD_HI } else { CREAM }));
                });
            }
        }
        // Legend.
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(area.left + 10.0), bottom: Val::Px(area.bottom + 4.0), column_gap: Val::Px(10.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
            for k in [NodeKind::Battle, NodeKind::Elite, NodeKind::Shop, NodeKind::Rest, NodeKind::Event, NodeKind::Treasure, NodeKind::Boss] {
                r.spawn(Node { column_gap: Val::Px(3.0), align_items: AlignItems::Center, ..default() }).with_children(|c| {
                    let icons = if k == NodeKind::Boss {
                        g.run.map.rows[BOSS_ROW].iter().map(|&id| Picture::Boss(g.run.boss_kind(id))).collect()
                    } else {
                        vec![Picture::Pin(k)]
                    };
                    for pic in icons {
                        c.spawn((pic, ImageNode::default(), Node { width: Val::Px(18.0), height: Val::Px(18.0), ..default() }, BorderRadius::MAX));
                    }
                    c.spawn(body(a, k.name(), 10.0, CREAM));
                });
            }
        });
        p.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(area.right + 10.0), bottom: Val::Px(area.bottom + 4.0), ..default() }).with_children(|r| {
            r.spawn(body(a, &format!("Best: {} stops   Score {}", g.saved.best_depth, g.saved.best_score), 10.0, trail));
        });
    });
    root
}

// ---------------------------------------------------------------------------------------------
// Reward
// ---------------------------------------------------------------------------------------------

fn build_reward(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame) -> Entity {
    let root = screen_root(commands, area, Color::srgba(0.02, 0.03, 0.12, 0.55));
    let Some(r) = g.run.reward.clone() else { return root };
    let boss_node = g.run.pos.is_some_and(|p| g.run.map.nodes[p].kind == NodeKind::Boss);
    // The final boss has no card pick; the Act 1 boss offers rares for the climb.
    let boss = boss_node && r.cards.is_empty();
    let title = if boss_node {
        format!("{} DEFEATED!", g.run.boss_kind(g.run.pos.unwrap()).name().to_uppercase())
    } else {
        "VICTORY!".to_string()
    };
    commands.entity(root).with_children(|p| {
        top_bar(p, a, g, true);
        p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, margin: UiRect::top(Val::Px(2.0)), ..default() }).with_children(|c| {
            outlined(c, a, &title, 26.0, GOLD);
        });
        p.spawn(Node { width: Val::Percent(100.0), flex_grow: 1.0, align_items: AlignItems::Center, justify_content: JustifyContent::Center, column_gap: Val::Px(16.0), ..default() }).with_children(|row| {
            // Loot column.
            row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), width: Val::Px(150.0), ..default() }).with_children(|c| {
                let gold_label = if r.gold_taken { "Gold taken".to_string() } else { format!("+{} COINS", r.gold) };
                let mut b = act_button(c, a, if r.gold_taken { ButtonKind::Chip } else { ButtonKind::Gold }, 150.0, 44.0, 16.0, &gold_label, Cmd::TakeGold);
                if r.gold_taken {
                    b.insert(Disabled);
                }
                if r.arena_bonus {
                    c.spawn(body(a, &format!("Includes +{ARENA_BONUS} bonus"), 10.0, GOLD_HI));
                }
                if let Some(rl) = r.relic {
                    let mut b = act_button(c, a, if r.relic_taken { ButtonKind::Chip } else { ButtonKind::Blue }, 150.0, 56.0, 12.0, &format!("RELIC: {}", rl.name()), Cmd::TakeRelic);
                    if r.relic_taken {
                        b.insert(Disabled);
                    }
                    c.spawn(body(a, rl.desc(), 9.5, CREAM)).insert(Node { max_width: Val::Px(150.0), ..default() });
                }
                if let Some(po) = r.potion {
                    let full = !g.run.potions.iter().any(|s| s.is_none());
                    let mut b = act_button(c, a, if r.potion_taken || full { ButtonKind::Chip } else { ButtonKind::Green }, 150.0, 44.0, 12.0, &format!("POTION: {}", po.name()), Cmd::TakePotion);
                    if r.potion_taken || full {
                        b.insert(Disabled);
                    }
                }
            });
            // Card choices.
            if !boss && !r.card_done {
                row.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(4.0), ..default() }).with_children(|c| {
                    c.spawn(body(a, if boss_node { "A rare card for the climb ahead" } else { "Add a card to your deck" }, 12.0, if boss_node { GOLD_HI } else { CREAM }));
                    c.spawn(Node { column_gap: Val::Px(12.0), ..default() }).with_children(|cards| {
                        for (i, card) in r.cards.iter().enumerate() {
                            cards.spawn((Button, Act(Cmd::RewardCard(i)), Node { ..default() }, Outline { width: Val::Px(0.0), offset: Val::Px(3.0), color: GOLD_HI }, BackgroundColor(Color::NONE))).with_children(|b| {
                                card_face(b, a, *card, 1.18, 0);
                            });
                        }
                    });
                    act_button(c, a, ButtonKind::Blue, 120.0, 30.0, 13.0, "SKIP CARD", Cmd::SkipCard);
                });
            } else if !boss {
                row.spawn(body(a, if r.cards.is_empty() { "" } else { "Card added to your deck." }, 14.0, hex(0xb6ff9a)));
            }
        });
        p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, margin: UiRect::bottom(Val::Px(4.0)), ..default() }).with_children(|c| {
            act_button(c, a, ButtonKind::Gold, 190.0, 40.0, 17.0, if boss { "CLAIM VICTORY" } else if boss_node { "ONWARD" } else { "CONTINUE" }, Cmd::LeaveReward);
        });
    });
    root
}

// ---------------------------------------------------------------------------------------------
// Shop
// ---------------------------------------------------------------------------------------------

fn build_shop(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame) -> Entity {
    let root = screen_root(commands, area, Color::srgba(0.02, 0.03, 0.12, 0.5));
    let Some(shop) = g.run.shop.clone() else { return root };
    let coins = g.run.coins;
    commands.entity(root).with_children(|p| {
        top_bar(p, a, g, true);
        p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() }).with_children(|c| {
            outlined(c, a, "TOAD'S SHOP", 22.0, GOLD);
        });
        p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, column_gap: Val::Px(8.0), margin: UiRect::top(Val::Px(4.0)), ..default() }).with_children(|row| {
            for (i, (card, price, sold)) in shop.cards.iter().enumerate() {
                row.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(3.0), ..default() }).with_children(|c| {
                    c.spawn((Button, Act(Cmd::BuyCard(i)), Node::default(), Outline { width: Val::Px(0.0), offset: Val::Px(3.0), color: GOLD_HI }, BackgroundColor(Color::NONE))).with_children(|b| {
                        card_face(b, a, *card, 0.9, 0);
                        if *sold {
                            b.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.05, 0.7)), BorderRadius::all(Val::Px(9.0)))).with_children(|s| {
                                s.spawn(disp_text(a, "SOLD", 18.0, Color::WHITE));
                            });
                        }
                    });
                    price_tag(c, a, *price, coins >= *price && !*sold);
                });
            }
        });
        p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: Val::Px(8.0), margin: UiRect::top(Val::Px(6.0)), ..default() }).with_children(|row| {
            for (i, (rl, price, sold)) in shop.relics.iter().enumerate() {
                shop_item(row, a, &format!("{}\n{}", rl.name(), rl.desc()), *price, coins, *sold, Cmd::BuyRelic(i), 150.0);
            }
            for (i, (po, price, sold)) in shop.potions.iter().enumerate() {
                shop_item(row, a, &format!("{}\n{}", po.name(), po.desc()), *price, coins, *sold, Cmd::BuyPotion(i), 110.0);
            }
            let rp = g.run.removal_price();
            shop_item(row, a, "Remove a card\nPurge one from your deck", rp, coins, shop.removal_used, Cmd::Open(Modal::PickRemove), 120.0);
        });
        p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, margin: UiRect::top(Val::Px(4.0)), ..default() }).with_children(|c| {
            act_button(c, a, ButtonKind::Gold, 170.0, 36.0, 16.0, "LEAVE SHOP", Cmd::LeaveShop);
        });
    });
    root
}

fn price_tag(p: &mut ChildSpawnerCommands, a: &UiAssets, price: i32, ok: bool) {
    p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(3.0), ..default() }).with_children(|c| {
        icon(c, &a.coin, 14.0);
        c.spawn(body(a, &price.to_string(), 13.0, if ok { GOLD_HI } else { hex(0xff8a7a) }));
    });
}

#[allow(clippy::too_many_arguments)]
fn shop_item(row: &mut ChildSpawnerCommands, a: &UiAssets, text: &str, price: i32, coins: i32, sold: bool, cmd: Cmd, w: f32) {
    let (title, desc) = text.split_once('\n').unwrap_or((text, ""));
    row.spawn((Button, Act(cmd), Node { width: Val::Px(w), height: Val::Px(66.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, padding: UiRect::all(Val::Px(4.0)), border: UiRect::all(Val::Px(2.0)), row_gap: Val::Px(1.0), ..default() }, BackgroundColor(if sold { hex(0x10183a) } else { hex(0x1d2f78) }), BorderColor::from(if sold { NAVY } else { GOLD_LO }), BorderRadius::all(Val::Px(10.0)), Outline { width: Val::Px(0.0), offset: Val::Px(3.0), color: GOLD_HI })).with_children(|c| {
        c.spawn(disp_text(a, title, 12.0, if sold { hex(0x7080a8) } else { CREAM }));
        c.spawn((Text::new(clean(desc.to_string())), font(&a.body, 8.5), TextColor(Color::WHITE.with_alpha(0.85)), TextLayout::justify(Justify::Center), Node { max_width: Val::Px(w - 10.0), ..default() }));
        if sold {
            c.spawn(body(a, "SOLD", 10.0, hex(0x7080a8)));
        } else {
            price_tag(c, a, price, coins >= price);
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Rest, event, treasure
// ---------------------------------------------------------------------------------------------

fn side_panel(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame, fill: impl FnOnce(&mut ChildSpawnerCommands)) -> Entity {
    let root = screen_root(commands, area, Color::NONE);
    commands.entity(root).with_children(|p| {
        top_bar(p, a, g, true);
        p.spawn(Node { width: Val::Percent(100.0), flex_grow: 1.0, justify_content: JustifyContent::FlexEnd, align_items: AlignItems::Center, padding: UiRect::right(Val::Px(14.0)), ..default() }).with_children(|row| {
            panel(row, a, Node { width: Val::Px(360.0), padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)), row_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|c| fill(c));
        });
    });
    root
}

fn build_rest(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame) -> Entity {
    let rested = g.run.rested;
    let heal = (g.run.max_hp as f32 * g.run.rest_fraction()).round() as i32;
    side_panel(commands, a, area, g, |c| {
        kicker(c, a, "CAMPFIRE");
        outlined(c, a, "A quiet fire", 24.0, GOLD);
        c.spawn((Text::new(clean("The flames hold off the dark. Rest your bones, or sharpen a move.".to_string())), font(&a.body, 12.0), TextColor(CREAM), TextLayout::justify(Justify::Center), Node { width: Val::Percent(100.0), ..default() }));
        if !rested {
            act_button(c, a, ButtonKind::Green, 300.0, 48.0, 16.0, &format!("REST: heal {heal} HP"), Cmd::RestHeal);
            let can_up = g.run.deck.iter().any(|d| d.can_upgrade());
            let mut b = act_button(c, a, ButtonKind::Blue, 300.0, 48.0, 16.0, "SMITH: upgrade a card", Cmd::Open(Modal::PickUpgrade));
            if !can_up {
                b.insert(Disabled);
            }
        } else {
            c.spawn(body(a, "You feel better.", 15.0, hex(0xb6ff9a)));
        }
        act_button(c, a, ButtonKind::Gold, 200.0, 40.0, 16.0, "BREAK CAMP", Cmd::LeaveRest);
    })
}

fn build_event(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame) -> Entity {
    let Some(ev) = g.run.event else { return screen_root(commands, a_none(), Color::NONE) };
    let result = g.run.event_result.clone();
    let run = g.run.clone();
    side_panel(commands, a, area, g, move |c| {
        kicker(c, a, "MYSTERY");
        outlined(c, a, ev.title(), 20.0, GOLD);
        c.spawn((Text::new(clean(ev.text().to_string())), font(&a.body, 12.0), TextColor(CREAM), TextLayout::justify(Justify::Center), Node { width: Val::Percent(100.0), ..default() }));
        match &result {
            None => {
                for (i, (label, detail)) in ev.options().iter().enumerate() {
                    let enabled = run.event_enabled(i);
                    let mut b = button(c, a, ButtonSpec::new(if i + 1 == ev.options().len() { ButtonKind::Chip } else { ButtonKind::Blue }, Val::Px(320.0), Val::Px(46.0), 13.0), "");
                    b.insert(Act(Cmd::EventChoice(i)));
                    if !enabled {
                        b.insert(Disabled);
                    }
                    b.despawn_related::<Children>();
                    b.with_children(|bb| {
                        bb.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|t| {
                            t.spawn(disp_text(a, label, 14.0, Color::WHITE));
                            t.spawn(body(a, detail, 9.5, CREAM));
                        });
                    });
                }
            }
            Some(msg) => {
                c.spawn((Text::new(clean(msg.clone())), font(&a.display, 16.0), TextColor(hex(0xb6ff9a)), TextLayout::justify(Justify::Center), Node { width: Val::Percent(100.0), margin: UiRect::vertical(Val::Px(6.0)), ..default() }));
                act_button(c, a, ButtonKind::Gold, 200.0, 40.0, 16.0, "CONTINUE", Cmd::LeaveEvent);
            }
        }
    })
}

fn a_none() -> &'static SafeArea {
    static ZERO: SafeArea = SafeArea { left: 0.0, right: 0.0, bottom: 0.0, top: 0.0 };
    &ZERO
}

fn build_treasure(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame) -> Entity {
    let relic = g.run.treasure;
    side_panel(commands, a, area, g, |c| {
        kicker(c, a, "TREASURE");
        outlined(c, a, "A dusty chest", 24.0, GOLD);
        match relic {
            Some(r) => {
                c.spawn(disp_text(a, r.name(), 20.0, GOLD_HI));
                c.spawn((Text::new(clean(r.desc().to_string())), font(&a.body, 13.0), TextColor(CREAM), TextLayout::justify(Justify::Center), Node { width: Val::Percent(100.0), ..default() }));
            }
            None => {
                c.spawn(body(a, "Only coins inside.", 14.0, CREAM));
            }
        }
        act_button(c, a, ButtonKind::Gold, 240.0, 44.0, 17.0, "TAKE EVERYTHING", Cmd::TakeTreasure);
    })
}

// ---------------------------------------------------------------------------------------------
// Summary
// ---------------------------------------------------------------------------------------------

/// A row of star icons, `lit` of `n` gold.
fn star_strip(p: &mut ChildSpawnerCommands, a: &UiAssets, n: u32, lit: u32, size: f32) {
    p.spawn(Node { column_gap: Val::Px(size * 0.15), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        for i in 0..n {
            r.spawn((ImageNode { image: a.star.clone(), color: if i < lit { Color::WHITE } else { Color::srgba(0.12, 0.16, 0.38, 0.95) }, ..default() }, Node { width: Val::Px(size), height: Val::Px(size), ..default() }));
        }
    });
}

/// Between the acts: the first boss is down, the road climbs. A moment of its own before the new map.
fn build_act_clear(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame) -> Entity {
    let root = screen_root(commands, area, Color::srgba(0.03, 0.02, 0.12, 0.62));
    commands.entity(root).insert(BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(Color::srgba(0.02, 0.03, 0.12, 0.55), 0.0), ColorStop::percent(hex(0x1d0f3a).with_alpha(0.85), 100.0)])));
    let s = g.run.stats;
    let heal = ((g.run.max_hp - g.run.hp) * 3 + 3) / 4;
    commands.entity(root).with_children(|p| {
        top_bar(p, a, g, false);
        p.spawn(Node { width: Val::Percent(100.0), flex_grow: 1.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|row| {
            panel(row, a, Node { padding: UiRect::axes(Val::Px(34.0), Val::Px(14.0)), row_gap: Val::Px(6.0), width: Val::Px(470.0), align_items: AlignItems::Center, ..default() }).with_children(|c| {
                if let Some(id) = g.run.pos {
                    kicker(c, a, &format!("{} DEFEATED", g.run.boss_kind(id).name().to_uppercase()));
                }
                outlined(c, a, "ACT 1 CLEARED!", 38.0, GOLD);
                star_strip(c, a, 2, 1, 34.0);
                c.spawn((Text::new(clean("The road climbs into the high country. At the summit, choose between the Bulwark and the Storm Owl.".to_string())), font(&a.body, 12.0), TextColor(CREAM), TextLayout::justify(Justify::Center), Node { width: Val::Percent(100.0), ..default() }));
                c.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::SpaceEvenly, margin: UiRect::vertical(Val::Px(4.0)), ..default() }).with_children(|r| {
                    for (label, value) in [("STOPS", s.nodes_cleared.to_string()), ("BATTLES", s.battles.to_string()), ("ELITES", s.elites.to_string()), ("DECK", g.run.deck.len().to_string())] {
                        r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|col| {
                            col.spawn(disp_text(a, &value, 20.0, Color::WHITE));
                            col.spawn(body(a, label, 9.0, CREAM.with_alpha(0.8)));
                        });
                    }
                });
                if heal > 0 {
                    c.spawn(disp_text(a, &format!("A rest on the climb: +{heal} HP"), 14.0, hex(0xb6ff9a)));
                }
                act_button(c, a, ButtonKind::Gold, 230.0, 46.0, 18.0, "CLIMB ON", Cmd::NextAct);
            });
        });
    });
    root
}

fn build_summary(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame) -> Entity {
    let won = g.run.won();
    let root = screen_root(commands, area, if won { Color::srgba(0.06, 0.03, 0.0, 0.5) } else { Color::srgba(0.04, 0.0, 0.1, 0.45) });
    if won {
        commands.entity(root).insert(BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(hex(0xffcc33).with_alpha(0.4), 0.0), ColorStop::percent(Color::srgba(0.1, 0.04, 0.12, 0.5), 45.0), ColorStop::percent(Color::srgba(0.04, 0.0, 0.1, 0.7), 100.0)])));
    }
    let s = g.run.stats;
    commands.entity(root).with_children(|p| {
        p.spawn(Node { width: Val::Percent(100.0), flex_grow: 1.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|row| {
            panel(row, a, Node { padding: UiRect::axes(Val::Px(30.0), Val::Px(10.0)), row_gap: Val::Px(3.0), width: Val::Px(440.0), align_items: AlignItems::Center, ..default() }).with_children(|c| {
                kicker(c, a, &format!("STAR DECK - {}", ascension_name(g.run.ascension).to_uppercase()));
                outlined(c, a, if won { "THE CLIMB IS WON!" } else { "RUN OVER" }, 32.0, if won { GOLD } else { RED_HI });
                star_strip(c, a, ACTS as u32, s.bosses.min(ACTS as u32), if won { 38.0 } else { 26.0 });
                if g.asc_new {
                    c.spawn(disp_text(a, &format!("ASCENSION {} UNLOCKED!", g.saved.asc_unlocked), 16.0, hex(0xffa07a)));
                    c.spawn(body(a, ascension_text(g.saved.asc_unlocked), 10.0, CREAM));
                }
                if g.record_new {
                    c.spawn(disp_text(a, "NEW BEST!", 16.0, hex(0xb6ff9a)));
                }
                let mut row = |label: &str, value: String, color: Color| {
                    c.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                        r.spawn(body(a, label, 13.0, CREAM));
                        r.spawn(disp_text(a, &value, 16.0, color));
                    });
                };
                row("Hero", g.hero_name().to_string(), Color::WHITE);
                row("Acts cleared", format!("{} / {}", s.bosses.min(ACTS as u32), ACTS), if s.bosses > 0 { GOLD_HI } else { Color::WHITE });
                row("Stops cleared", format!("{} / {}", s.nodes_cleared, (BOSS_ROW + 1) * ACTS as usize), Color::WHITE);
                row("Battles won", s.battles.to_string(), Color::WHITE);
                row("Longest chain", format!("x{}", s.best_chain + 1), Color::WHITE);
                row("Deck size", g.run.deck.len().to_string(), Color::WHITE);
                row("Score", g.run.score().to_string(), GOLD_HI);
                row("Best score", g.saved.best_score.to_string(), GOLD_HI);
                c.spawn(Node { column_gap: Val::Px(12.0), margin: UiRect::top(Val::Px(6.0)), ..default() }).with_children(|r| {
                    act_button(r, a, ButtonKind::Gold, 116.0, 44.0, 18.0, "RETRY", Cmd::Retry);
                    act_button(r, a, if g.daily { ButtonKind::Green } else { ButtonKind::Blue }, 116.0, 44.0, 13.0, if g.daily { "DAILY: ON" } else { "DAILY: OFF" }, Cmd::ToggleDaily);
                    act_button(r, a, ButtonKind::Blue, 116.0, 44.0, 13.0, "MAIN MENU", Cmd::Menu);
                });
                c.spawn(body(a, if g.daily { "Retry replays today's shared seed" } else { "Daily: one shared map per UTC day" }, 10.0, CREAM));
            });
        });
    });
    root
}

// ---------------------------------------------------------------------------------------------
// Modals: piles, deck, pickers
// ---------------------------------------------------------------------------------------------

fn build_help(commands: &mut Commands, a: &UiAssets, area: &SafeArea) -> Entity {
    let root = commands
        .spawn((XpEntity, GlobalZIndex(Z + 2), Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), padding: UiRect { left: Val::Px(area.left + 10.0), right: Val::Px(area.right + 10.0), top: Val::Px(area.top + 6.0), bottom: Val::Px(area.bottom + 4.0) }, flex_direction: FlexDirection::Column, ..default() }, BackgroundColor(Color::srgba(0.02, 0.03, 0.1, 0.94))))
        .id();
    let rules = [
        ("Momentum", "Spend momentum to play cards. End turn to refill to at least 3. Free cards still work at 0."),
        ("Chains", "Play Jump, then Dive, then Pound, then Jump...: every link refunds 1 momentum and adds +2 damage per chain level. A gold ring marks a card that links."),
        ("Breaks", "Strike and Spin cards break the chain. Brace and Trick cards leave it alone. Star Spin spends all (min 1)."),
        ("Shell", "Blocks damage; clears at the start of its owner's turn. Spiky punishes attackers."),
        ("Intents", "Each foe shows its next attack, guard, buff, hex or !! warning."),
        ("Bonus", "Win with the arena goal for 5 extra coins. Chain 2 means two linked moves, like Jump then Dive."),
    ];
    commands.entity(root).with_children(|p| {
        p.spawn(Node { width: Val::Percent(100.0), height: Val::Px(36.0), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: UiRect::right(Val::Px(52.0)), ..default() }).with_children(|r| {
            r.spawn(disp_text(a, "HOW TO PLAY", 20.0, GOLD));
            act_button(r, a, ButtonKind::Blue, 90.0, 30.0, 14.0, "CLOSE", Cmd::Close);
        });
        p.spawn(Node { width: Val::Percent(100.0), flex_grow: 1.0, column_gap: Val::Px(18.0), ..default() }).with_children(|cols| {
            cols.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), width: Val::Percent(52.0), ..default() }).with_children(|c| {
                for (t, d) in rules {
                    c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|b| {
                        b.spawn(disp_text(a, t, 13.0, GOLD_HI));
                        b.spawn((Text::new(clean(d.to_string())), font(&a.body, 11.0), TextColor(CREAM), Node { width: Val::Percent(100.0), ..default() }));
                    });
                }
            });
            cols.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), flex_grow: 1.0, ..default() }).with_children(|c| {
                c.spawn(disp_text(a, "Statuses", 13.0, GOLD_HI));
                for s in STATUSES {
                    c.spawn(Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                        chip(r, a, s.tag(), if s.debuff() { hex(0xa6401e) } else { hex(0x2d8a4a) }, 9.5);
                        r.spawn((Text::new(clean(format!("{}: {}", s.name(), s.desc()))), font(&a.body, 10.0), TextColor(CREAM), Node { max_width: Val::Px(300.0), ..default() }));
                    });
                }
            });
        });
    });
    root
}

fn build_modal(commands: &mut Commands, a: &UiAssets, area: &SafeArea, g: &DeckGame, win: Vec2) -> Entity {
    if g.modal == Modal::Help {
        return build_help(commands, a, area);
    }
    let _ = win;
    let (title, cards, pick): (String, Vec<Card>, Option<fn(usize) -> Cmd>) = match g.modal {
        Modal::Pile(pile) => {
            let mut cards: Vec<Card> = match (pile, g.combat()) {
                (Pile::Draw, Some(c)) => c.draw.iter().map(|i| i.card).collect(),
                (Pile::Discard, Some(c)) => c.discard.iter().map(|i| i.card).collect(),
                (Pile::Exhaust, Some(c)) => c.exhaust.iter().map(|i| i.card).collect(),
                _ => vec![],
            };
            // The draw pile is shown sorted: its order is a secret.
            cards.sort_by_key(|c| (c.def().rarity, c.id));
            (format!("{} PILE ({})", match pile { Pile::Draw => "DRAW", Pile::Discard => "DISCARD", Pile::Exhaust => "EXHAUST" }, cards.len()), cards, None)
        }
        Modal::PickUpgrade => ("UPGRADE WHICH CARD?".to_string(), g.run.deck.iter().map(|c| if c.can_upgrade() { Card { up: true, ..*c } } else { *c }).collect(), Some(Cmd_RestUpgrade as fn(usize) -> Cmd)),
        Modal::PickRemove => (format!("REMOVE WHICH CARD? ({} coins)", g.run.removal_price()), g.run.deck.clone(), Some(Cmd_RemoveCard as fn(usize) -> Cmd)),
        _ => (format!("YOUR DECK ({})", g.run.deck.len()), g.run.deck.clone(), None),
    };
    let upgrade_mode = g.modal == Modal::PickUpgrade;
    let deck = g.run.deck.clone();
    let root = commands
        .spawn((XpEntity, GlobalZIndex(Z + 2), Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), padding: UiRect { left: Val::Px(area.left + 8.0), right: Val::Px(area.right + 8.0), top: Val::Px(area.top + 6.0), bottom: Val::Px(area.bottom + 4.0) }, flex_direction: FlexDirection::Column, ..default() }, BackgroundColor(Color::srgba(0.02, 0.03, 0.1, 0.92))))
        .id();
    commands.entity(root).with_children(|p| {
        p.spawn(Node { width: Val::Percent(100.0), height: Val::Px(36.0), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: UiRect::right(Val::Px(52.0)), ..default() }).with_children(|r| {
            r.spawn(disp_text(a, &title, 20.0, GOLD));
            act_button(r, a, ButtonKind::Blue, 90.0, 30.0, 14.0, "CLOSE", Cmd::Close);
        });
        p.spawn((ScrollBox, Node { width: Val::Percent(100.0), flex_grow: 1.0, min_height: Val::Px(0.0), flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(8.0), row_gap: Val::Px(10.0), overflow: Overflow::scroll_y(), padding: UiRect::all(Val::Px(6.0)), align_content: AlignContent::FlexStart, justify_content: JustifyContent::Center, ..default() }, ScrollPosition::default())).with_children(|grid| {
            if cards.is_empty() {
                grid.spawn(body(a, "Nothing here.", 16.0, CREAM));
            }
            for (i, c) in cards.iter().enumerate() {
                let enabled = match g.modal {
                    Modal::PickUpgrade => deck.get(i).is_some_and(|d| d.can_upgrade()),
                    _ => true,
                };
                let mut b = grid.spawn((Button, Node::default(), Outline { width: Val::Px(0.0), offset: Val::Px(3.0), color: GOLD_HI }, BackgroundColor(Color::NONE)));
                if let Some(f) = pick {
                    if enabled {
                        b.insert(Act(f(i)));
                    }
                }
                b.with_children(|bb| {
                    card_face(bb, a, *c, 0.92, 0);
                    if !enabled && upgrade_mode {
                        bb.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.05, 0.55)), BorderRadius::all(Val::Px(9.0))));
                    }
                });
            }
        });
    });
    root
}

#[allow(non_snake_case)]
fn Cmd_RestUpgrade(i: usize) -> Cmd {
    Cmd::RestUpgrade(i)
}
#[allow(non_snake_case)]
fn Cmd_RemoveCard(i: usize) -> Cmd {
    Cmd::RemoveCard(i)
}

/// Drag / wheel scrolling for the card grids.
fn modal_scroll(mut boxes: Query<(&mut ScrollPosition, &ComputedNode, &Children), With<ScrollBox>>, nodes: Query<&ComputedNode, Without<ScrollBox>>, mut wheel: MessageReader<MouseWheel>, mut ui: ResMut<DeckUi>, windows: Query<&Window, With<PrimaryWindow>>, mouse: Res<ButtonInput<MouseButton>>, touches: Res<Touches>) {
    let Ok((mut pos, cn, kids)) = boxes.single_mut() else { return };
    let mut delta = 0.0;
    for e in wheel.read() {
        delta -= e.y * 30.0;
    }
    let ptr = pointer(&windows, &mouse, &touches);
    if ptr.pressed {
        ui.scroll_drag = ptr.pos.map(|p| (p.y, pos.y));
    }
    if let (Some(p), true, Some((y0, off0))) = (ptr.pos, ptr.down, ui.scroll_drag) {
        pos.y = off0 + (y0 - p.y);
    }
    if !ptr.down {
        ui.scroll_drag = None;
    }
    pos.y += delta;
    // Clamp to the content.
    let inv = cn.inverse_scale_factor();
    let content_h = kids.iter().filter_map(|k| nodes.get(k).ok()).map(|n| n.size().y).fold(0.0f32, f32::max);
    let _ = content_h;
    let content = cn.content_size().y * inv;
    let view = cn.size().y * inv;
    let max = (content - view).max(0.0);
    pos.y = pos.y.clamp(0.0, max);
}

#[cfg(test)]
mod pad_tests {
    use super::*;
    use crate::last_input::testing::*;

    #[test]
    fn illustration_order_matches_the_card_table() {
        let keys = [
            "hop", "dive", "pound", "crouch", "punch", "fire_flower",
            "triple_jump", "spin_slash", "raise_shield", "seed_shot", "deku_nut", "beak_barge",
            "flap_flip", "cap_throw", "sweep_kick", "wall_kick", "belly_slide", "quake_pound",
            "side_flip", "long_jump", "spin_dash", "pocket_change", "shell_kick", "rolling_bash",
            "backflip", "heel_stomp", "butt_bounce", "ember_toss", "super_mushroom", "shoulder_bash",
            "twirl", "combo_stomp", "star_spin", "fire_storm", "metal_cap", "vanish_cap",
            "wing_dash", "slide_kick", "shell_smash", "run_up", "second_wind", "taunt",
            "stride_training", "spiky_boots", "mushroom_diet", "fast_hands", "regen_cap", "tough_hide",
            "mega_quake", "super_star", "rapid_hops", "final_flourish", "star_burst", "bruise",
            "moon_bounce", "frost_breath", "comet_dive", "power_bloom",
        ];
        assert!(CARDS.iter().map(|card| card.key).eq(keys));
        assert_eq!([NodeKind::Battle, NodeKind::Elite, NodeKind::Shop, NodeKind::Rest, NodeKind::Event, NodeKind::Treasure, NodeKind::Boss].map(|k| k as usize), [0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn end_prompt_waits_for_animation_and_clears_on_refill() {
        let mut g = DeckGame::new(crate::characters::Character::Mario, 1, 3);
        g.execute(Cmd::Node(0));
        let c = g.run.combat.as_mut().unwrap();
        c.momentum = 0;
        assert_eq!(turn_cue(&g), None);
        g.queue.clear();
        g.t = g.q_end;
        assert_eq!(turn_cue(&g), Some("OUT OF MOMENTUM"));
        let c = g.run.combat.as_mut().unwrap();
        c.hand[0].card = Card::new(card_id("run_up"));
        assert_eq!(turn_cue(&g), None);
        let c = g.run.combat.as_mut().unwrap();
        c.hand.truncate(1);
        c.hand[0].card = Card::new(card_id("pound"));
        c.momentum = 1;
        assert_eq!(turn_cue(&g), Some("NO PLAYABLE CARDS"));
        g.run.combat.as_mut().unwrap().hand.clear();
        assert_eq!(turn_cue(&g), Some("HAND EMPTY"));
        g.execute(Cmd::EndTurn);
        assert_eq!(turn_cue(&g), None);
        g.queue.clear();
        g.t = g.q_end;
        g.disp.enemy_turn = false;
        assert_eq!(turn_cue(&g), None);
    }

    #[test]
    fn combat_side_buttons_have_pad_shortcuts() {
        let (mut app, pad) = base_app();
        app.init_resource::<ButtonInput<MouseButton>>().init_resource::<Touches>().init_resource::<SafeArea>().init_resource::<DeckUi>().insert_resource(DeckGame::new(crate::characters::Character::Mario, 1, 3)).add_systems(Update, hand_input);
        app.world_mut().resource_mut::<DeckGame>().run.screen = Screen::Combat;
        for (button, want) in [
            (GamepadButton::West, Cmd::Open(Modal::Deck)),
            (GamepadButton::Select, Cmd::Open(Modal::Help)),
            (GamepadButton::LeftTrigger2, Cmd::Open(Modal::Pile(Pile::Draw))),
            (GamepadButton::RightTrigger2, Cmd::Open(Modal::Pile(Pile::Discard))),
            (GamepadButton::RightTrigger, Cmd::Open(Modal::Pile(Pile::Exhaust))),
        ] {
            app.world_mut().resource_mut::<DeckGame>().cmds.clear();
            tap_update(&mut app, pad, button);
            assert_eq!(app.world().resource::<DeckGame>().cmds.last(), Some(&want), "{button:?}");
        }
    }
}
