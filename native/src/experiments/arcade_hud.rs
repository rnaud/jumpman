//! A shared arcade HUD for the solo modes that have no presentation module of their own (Endless Run, Summit Race; Last
//! Star Standing uses its how-to-play card): big readable numbers in the in-game heads-up look (the classic theme set,
//! the display face Gem Clash and Star Swarm use), coin / star icons, a progress strip with rival markers, a leaderboard,
//! a multiplier meter, a centre banner, and two full cards: the title / intro card (goal in one line, how to play rows,
//! the run's goals) and the end-of-run results card (score, best, a NEW RECORD flash, medal, goals, unlocks, buttons).
//!
//! A mode fills [`ArcadeHud`] (through [`super::Host::hud`]) each frame; the systems here only draw it. Card buttons
//! deliver a key to the mode's `keydown` (through the dock's click queue), so a button and its keyboard key are one path.
use super::dock::DockClicks;
use super::XpEntity;
use crate::button_marker::BorderRadius;
use crate::safe_area::SafeArea;
use crate::shell::theme::*;
use crate::shell::AppState;
use crate::touch::{TouchControls, MARGIN_X, MARGIN_Y, PAUSE_SIZE};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Icon {
    #[default]
    None,
    Coin,
    Star,
}

/// One number on the HUD: `value` in the big display face, `label` small above or beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub label: String,
    pub value: String,
    pub color: Color,
    pub icon: Icon,
}

impl Stat {
    pub fn new(label: &str, value: impl Into<String>, color: Color) -> Self {
        Self { label: label.to_string(), value: value.into(), color, icon: Icon::None }
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }
}

/// A leaderboard line (Summit Race).
#[derive(Clone, Debug, PartialEq)]
pub struct BoardRow {
    pub place: String,
    pub name: String,
    pub value: String,
    pub color: Color,
    pub me: bool,
}

/// A progress strip across the bottom: the player's fraction, coloured markers (rivals, the ghost) and the end labels.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub frac: f32,
    pub marks: Vec<(f32, Color)>,
    pub left: String,
    pub right: String,
}

/// A fill meter under the corner number (the coin multiplier).
#[derive(Clone, Debug, PartialEq)]
pub struct Meter {
    pub label: String,
    pub frac: f32,
    pub color: Color,
}

/// A how-to-play row: a coloured chip (the key or button), a heading and one line.
#[derive(Clone, Debug, PartialEq)]
pub struct HelpRow {
    pub chip: String,
    pub color: Color,
    pub head: String,
    pub text: String,
}

impl HelpRow {
    pub fn new(chip: &str, color: u32, head: &str, text: &str) -> Self {
        Self { chip: chip.to_string(), color: hex(color), head: head.to_string(), text: text.to_string() }
    }
}

/// A goal for the run (a mission, a medal time, an unlock) and whether it is met.
#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub text: String,
    pub done: bool,
}

/// A card button: label, the key it delivers, and its look.
#[derive(Clone, Debug, PartialEq)]
pub struct CardButton {
    pub label: String,
    pub key: KeyCode,
    pub kind: ButtonKind,
}

impl CardButton {
    pub fn new(label: &str, key: KeyCode, kind: ButtonKind) -> Self {
        Self { label: label.to_string(), key, kind }
    }
}

/// The title card shown before the first run.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Intro {
    pub kicker: String,
    pub title: String,
    /// The goal in one line.
    pub goal: String,
    pub rows: Vec<HelpRow>,
    pub goals_head: String,
    pub goals: Vec<Goal>,
    /// A small line under the goals (the best so far).
    pub note: String,
    pub buttons: Vec<CardButton>,
}

/// One labelled value on the results card.
#[derive(Clone, Debug, PartialEq)]
pub struct ResultRow {
    pub label: String,
    pub value: String,
    pub color: Color,
}

impl ResultRow {
    pub fn new(label: &str, value: impl Into<String>, color: Color) -> Self {
        Self { label: label.to_string(), value: value.into(), color }
    }
}

/// The end-of-run card.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Results {
    pub kicker: String,
    pub title: String,
    pub title_color: Option<Color>,
    /// The headline number (distance, place) and the word under it.
    pub big: String,
    pub big_label: String,
    /// Flash "NEW RECORD!" over the headline.
    pub record: bool,
    /// A medal (name, colour) beside the headline.
    pub medal: Option<(String, Color)>,
    pub rows: Vec<ResultRow>,
    pub goals_head: String,
    pub goals: Vec<Goal>,
    /// Things this run unlocked, one per line.
    pub unlocks: Vec<String>,
    pub buttons: Vec<CardButton>,
}

/// What the mode wants drawn this frame (see the module doc).
#[derive(Resource, Default)]
pub struct ArcadeHud {
    pub active: bool,
    /// Top-left headline (distance, place) and the small stats under it.
    pub corner: Option<Stat>,
    pub left: Vec<Stat>,
    pub meter: Option<Meter>,
    /// Top-centre (the clock).
    pub center: Option<Stat>,
    /// Top-right stats, and the leaderboard under them.
    pub right: Vec<Stat>,
    pub board: Vec<BoardRow>,
    pub track: Option<Track>,
    /// Big centre text (countdown, GO!, milestones) and a line under it.
    pub banner: String,
    pub banner_color: Option<Color>,
    pub sub: String,
    pub intro: Option<Intro>,
    pub results: Option<Results>,
}

impl ArcadeHud {
    /// Forget everything (a mode's enter / exit).
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

pub struct ArcadeHudPlugin;

impl Plugin for ArcadeHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, direct_card_touch.after(crate::last_input::detect));
        app.init_resource::<ArcadeHud>().init_resource::<UiState>().add_systems(Update, (manage, update, card_buttons, overlay_display).chain().after(super::run_frame)).add_systems(Update, super::ghost_look::ghostify);
    }
}

#[derive(Resource, Default)]
struct UiState {
    hud: Option<(Entity, LayoutKey)>,
    intro: Option<(Entity, Intro, bool)>,
    results: Option<(Entity, Results, bool)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct LayoutKey {
    corner: bool,
    left: usize,
    meter: bool,
    center: bool,
    right: usize,
    board: usize,
    track: Option<usize>,
    touch: bool,
    area: [i32; 4],
}

#[derive(Component)]
struct Overlay;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Slot {
    CornerValue,
    CornerLabel,
    LeftValue(usize),
    LeftLabel(usize),
    CenterValue,
    CenterLabel,
    RightValue(usize),
    RightLabel(usize),
    BoardPlace(usize),
    BoardName(usize),
    BoardValue(usize),
    MeterLabel,
    Banner,
    Sub,
    TrackLeft,
    TrackRight,
}
#[derive(Component)]
struct BoardBg(usize);
#[derive(Component)]
struct MeterFill;
#[derive(Component)]
struct TrackFill;
#[derive(Component)]
struct TrackMark(usize);
#[derive(Component)]
struct TrackMe;
#[derive(Component)]
struct RecordFlash;
#[derive(Component)]
pub(super) struct KeyButton(pub(super) KeyCode);

fn layout_key(h: &ArcadeHud, touch: bool, area: &SafeArea) -> LayoutKey {
    LayoutKey {
        corner: h.corner.is_some(),
        left: h.left.len(),
        meter: h.meter.is_some(),
        center: h.center.is_some(),
        right: h.right.len(),
        board: h.board.len(),
        track: h.track.as_ref().map(|t| t.marks.len()),
        touch,
        area: [area.left as i32, area.right as i32, area.top as i32, area.bottom as i32],
    }
}

fn txt(a: &UiAssets, s: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(clean(s.to_string())), font(&a.body, size), TextColor(color), TextShadow { offset: Vec2::new(0.0, 1.5), color: NAVY })
}

fn big(a: &UiAssets, s: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(clean(s.to_string())), font(&a.display, size), TextColor(color), TextShadow { offset: Vec2::new(0.0, size / 9.0), color: NAVY })
}

fn pill() -> (BackgroundColor, BorderRadius) {
    (BackgroundColor(Color::srgba(0.02, 0.04, 0.16, 0.72)), BorderRadius::all(Val::Px(12.0)))
}

fn icon_of(a: &UiAssets, i: Icon) -> Option<Handle<Image>> {
    match i {
        Icon::None => None,
        Icon::Coin => Some(a.coin.clone()),
        Icon::Star => Some(a.star.clone()),
    }
}

fn spawn_hud(commands: &mut Commands, ui: &UiAssets, area: &SafeArea, h: &ArcadeHud, touch: bool) -> Entity {
    let a = ui.hud();
    let compact = touch;
    let k = if compact { 0.78 } else { 1.0 };
    let left = MARGIN_X.max(area.left);
    let right = MARGIN_X.max(area.right) + if touch { PAUSE_SIZE + 10.0 } else { 0.0 };
    let top = MARGIN_Y.max(area.top);
    let root = commands.spawn((XpEntity, Overlay, GlobalZIndex(11), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() })).id();
    commands.entity(root).with_children(|p| {
        // Top left: the headline number, its meter, then the small stats.
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(left), top: Val::Px(top), flex_direction: FlexDirection::Column, row_gap: Val::Px(5.0), align_items: AlignItems::FlexStart, ..default() }).with_children(|c| {
            if let Some(s) = &h.corner {
                c.spawn((Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)), min_width: Val::Px(120.0 * k), ..default() }, pill())).with_children(|b| {
                    b.spawn((Slot::CornerLabel, txt(a, &s.label, 12.0 * k, CREAM)));
                    b.spawn((Slot::CornerValue, big(a, &s.value, 44.0 * k, s.color)));
                });
            }
            if let Some(m) = &h.meter {
                c.spawn((Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)), row_gap: Val::Px(3.0), width: Val::Px(160.0 * k), ..default() }, pill())).with_children(|b| {
                    b.spawn((Slot::MeterLabel, big(a, &m.label, 20.0 * k, m.color)));
                    b.spawn((Node { width: Val::Percent(100.0), height: Val::Px(8.0), overflow: Overflow::clip(), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(4.0)))).with_children(|bar| {
                        bar.spawn((MeterFill, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(m.color)));
                    });
                });
            }
            for (i, s) in h.left.iter().enumerate() {
                stat_pill(c, a, s, k, Slot::LeftLabel(i), Slot::LeftValue(i));
            }
        });
        // Top centre: the clock.
        if let Some(s) = &h.center {
            p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(top), justify_content: JustifyContent::Center, ..default() }).with_children(|c| {
                c.spawn((Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(14.0), Val::Px(3.0)), min_width: Val::Px(110.0 * k), ..default() }, pill())).with_children(|b| {
                    b.spawn((Slot::CenterValue, big(a, &s.value, 30.0 * k, s.color)));
                    b.spawn((Slot::CenterLabel, txt(a, &s.label, 11.0 * k, CREAM)));
                });
            });
        }
        // Top right: stats, then the board.
        p.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(right), top: Val::Px(top), flex_direction: FlexDirection::Column, row_gap: Val::Px(5.0), align_items: AlignItems::FlexEnd, ..default() }).with_children(|c| {
            for (i, s) in h.right.iter().enumerate() {
                stat_pill(c, a, s, k, Slot::RightLabel(i), Slot::RightValue(i));
            }
            if !h.board.is_empty() {
                c.spawn((Node { flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(4.0)), row_gap: Val::Px(2.0), width: Val::Px(200.0 * k), ..default() }, pill())).with_children(|b| {
                    for i in 0..h.board.len() {
                        b.spawn((BoardBg(i), Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)), ..default() }, BackgroundColor(Color::NONE), BorderRadius::all(Val::Px(6.0)))).with_children(|r| {
                            r.spawn((Node { width: Val::Px(34.0 * k), ..default() },)).with_child((Slot::BoardPlace(i), big(a, "", 15.0 * k, GOLD_HI)));
                            r.spawn((Node { flex_grow: 1.0, ..default() },)).with_child((Slot::BoardName(i), txt(a, "", 12.0 * k, Color::WHITE)));
                            r.spawn((Slot::BoardValue(i), txt(a, "", 11.0 * k, CREAM)));
                        });
                    }
                });
            }
        });
        // The banner.
        p.spawn(Node { position_type: PositionType::Absolute, top: Val::Percent(22.0), left: Val::Px(0.0), width: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|c| {
            c.spawn((Slot::Banner, big(a, "", if compact { 44.0 } else { 64.0 }, GOLD_HI)));
            c.spawn((Slot::Sub, txt(a, "", if compact { 14.0 } else { 18.0 }, CREAM)));
        });
        // The progress strip.
        if let Some(t) = &h.track {
            let bottom = MARGIN_Y.max(area.bottom) + if touch { 6.0 } else { 70.0 };
            p.spawn(Node { position_type: PositionType::Absolute, left: Val::Percent(if touch { 30.0 } else { 25.0 }), right: Val::Percent(if touch { 30.0 } else { 25.0 }), bottom: Val::Px(bottom), column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|c| {
                c.spawn((Slot::TrackLeft, txt(a, &t.left, 11.0 * k, CREAM)));
                c.spawn((Node { flex_grow: 1.0, height: Val::Px(12.0), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.04, 0.16, 0.72)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(6.0)))).with_children(|bar| {
                    bar.spawn((TrackFill, Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), height: Val::Percent(100.0), width: Val::Percent(0.0), ..default() }, BackgroundColor(GOLD.with_alpha(0.75)), BorderRadius::all(Val::Px(4.0))));
                    for i in 0..t.marks.len() {
                        bar.spawn((TrackMark(i), Node { position_type: PositionType::Absolute, top: Val::Px(-3.0), width: Val::Px(10.0), height: Val::Px(14.0), margin: UiRect::left(Val::Px(-5.0)), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(Color::WHITE), BorderColor::all(NAVY), BorderRadius::all(Val::Px(4.0))));
                    }
                    bar.spawn((TrackMe, Node { position_type: PositionType::Absolute, top: Val::Px(-7.0), width: Val::Px(18.0), height: Val::Px(22.0), margin: UiRect::left(Val::Px(-9.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(hex(0xe5302a)), BorderColor::all(Color::WHITE), BorderRadius::all(Val::Px(9.0))));
                });
                c.spawn((Slot::TrackRight, txt(a, &t.right, 11.0 * k, CREAM)));
            });
        }
    });
    root
}

fn stat_pill(c: &mut ChildSpawnerCommands, a: &UiAssets, s: &Stat, k: f32, label: Slot, value: Slot) {
    c.spawn((Node { align_items: AlignItems::Center, column_gap: Val::Px(6.0), padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)), ..default() }, pill())).with_children(|b| {
        if let Some(img) = icon_of(a, s.icon) {
            icon(b, &img, 22.0 * k);
        }
        b.spawn((value, big(a, &s.value, 22.0 * k, s.color)));
        b.spawn((label, txt(a, &s.label, 11.0 * k, CREAM)));
    });
}

fn backdrop(commands: &mut Commands, area: &SafeArea, z: i32, tint: Color) -> Entity {
    commands
        .spawn((
            XpEntity,
            Overlay,
            GlobalZIndex(z),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                padding: UiRect { left: Val::Px(area.left), right: Val::Px(area.right), top: Val::Px(area.top), bottom: Val::Px(area.bottom) },
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(tint),
        ))
        .id()
}

fn goal_rows(b: &mut ChildSpawnerCommands, a: &UiAssets, head: &str, goals: &[Goal], compact: bool) {
    if goals.is_empty() {
        return;
    }
    if !head.is_empty() {
        b.spawn(txt(a, head, if compact { 11.0 } else { 13.0 }, GOLD_HI));
    }
    b.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(if compact { 2.0 } else { 4.0 }), width: Val::Percent(100.0), ..default() }).with_children(|col| {
        for g in goals {
            col.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                let (fill, mark) = if g.done { (hex(0x39c24a), "OK") } else { (Color::srgba(0.0, 0.0, 0.0, 0.4), "") };
                r.spawn((Node { width: Val::Px(26.0), height: Val::Px(18.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(2.0)), flex_shrink: 0.0, ..default() }, BackgroundColor(fill), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.7)), BorderRadius::all(Val::Px(6.0))))
                    .with_child(txt(a, mark, 9.0, Color::WHITE));
                r.spawn(txt(a, &g.text, if compact { 11.0 } else { 13.0 }, if g.done { Color::WHITE } else { CREAM }));
            });
        }
    });
}

fn card_buttons_row(b: &mut ChildSpawnerCommands, a: &UiAssets, buttons: &[CardButton], compact: bool) {
    b.spawn(Node { column_gap: Val::Px(10.0), margin: UiRect::top(Val::Px(if compact { 4.0 } else { 8.0 })), ..default() }).with_children(|r| {
        for (i, btn) in buttons.iter().enumerate() {
            let w = if i == 0 { 170.0 } else { 160.0 };
            let mut e = button(r, a, ButtonSpec::new(btn.kind, Val::Px(w), Val::Px(if compact { 34.0 } else { 42.0 }), if i == 0 { 18.0 } else { 15.0 }), &btn.label);
            e.insert(KeyButton(btn.key));
        }
    });
}

fn spawn_intro(commands: &mut Commands, ui: &UiAssets, area: &SafeArea, c: &Intro, touch: bool) -> Entity {
    let a = ui.hud();
    let compact = touch;
    let root = backdrop(commands, area, 28, Color::srgba(0.01, 0.0, 0.08, 0.62));
    commands.entity(root).with_children(|p| {
        panel(p, a, Node { padding: UiRect::axes(Val::Px(24.0), Val::Px(if compact { 8.0 } else { 14.0 })), row_gap: Val::Px(if compact { 3.0 } else { 6.0 }), width: Val::Px(if compact { 640.0 } else { 760.0 }), max_width: Val::Percent(96.0), align_items: AlignItems::Center, ..default() }).with_children(|b| {
            if !c.kicker.is_empty() && !compact {
                kicker(b, a, &c.kicker);
            }
            outlined(b, a, &c.title, if compact { 28.0 } else { 38.0 }, GOLD);
            b.spawn((txt(a, &c.goal, if compact { 13.0 } else { 16.0 }, Color::WHITE), TextLayout::justify(Justify::Center)));
            if !c.rows.is_empty() {
                b.spawn(Node { column_gap: Val::Px(16.0), width: Val::Percent(100.0), align_items: AlignItems::FlexStart, margin: UiRect::top(Val::Px(4.0)), ..default() }).with_children(|cols| {
                    let half = c.rows.len().div_ceil(2);
                    for chunk in c.rows.chunks(half.max(1)) {
                        cols.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(if compact { 3.0 } else { 6.0 }), flex_grow: 1.0, flex_basis: Val::Px(0.0), ..default() }).with_children(|col| {
                            for r in chunk {
                                help_row(col, a, r, compact);
                            }
                        });
                    }
                });
            }
            // A short screen has no room for the goal list (the results card repeats it).
            if !compact || c.rows.len() <= 3 {
                goal_rows(b, a, &c.goals_head, &c.goals, compact);
            }
            if !c.note.is_empty() {
                b.spawn(txt(a, &c.note, if compact { 11.0 } else { 12.0 }, GOLD_HI));
            }
            card_buttons_row(b, a, &c.buttons, compact);
        });
    });
    root
}

/// One how-to-play row (shared with Last Star Standing's card).
pub fn help_row(col: &mut ChildSpawnerCommands, a: &UiAssets, r: &HelpRow, compact: bool) {
    col.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::FlexStart, ..default() }).with_children(|row| {
        row.spawn((Node { width: Val::Px(if compact { 58.0 } else { 74.0 }), min_height: Val::Px(if compact { 22.0 } else { 26.0 }), padding: UiRect::axes(Val::Px(3.0), Val::Px(2.0)), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(r.color), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.7)), BorderRadius::all(Val::Px(9.0))))
            .with_child((Text::new(clean(r.chip.clone())), font(&a.body, if compact { 10.0 } else { 12.0 }), TextColor(Color::WHITE), TextLayout::justify(Justify::Center)));
        row.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 1.0, ..default() }).with_children(|t| {
            t.spawn(txt(a, &r.head, if compact { 11.0 } else { 13.0 }, GOLD_HI));
            t.spawn(txt(a, &r.text, if compact { 10.0 } else { 12.0 }, CREAM));
        });
    });
}

fn spawn_results(commands: &mut Commands, ui: &UiAssets, area: &SafeArea, c: &Results, touch: bool) -> Entity {
    let a = ui.hud();
    let compact = touch;
    let root = backdrop(commands, area, 26, Color::srgba(0.02, 0.0, 0.08, 0.6));
    commands.entity(root).with_children(|p| {
        panel(p, a, Node { padding: UiRect::axes(Val::Px(28.0), Val::Px(if compact { 6.0 } else { 12.0 })), row_gap: Val::Px(if compact { 2.0 } else { 5.0 }), width: Val::Px(if compact { 520.0 } else { 560.0 }), max_width: Val::Percent(96.0), align_items: AlignItems::Center, ..default() }).with_children(|b| {
            if !c.kicker.is_empty() && !compact {
                kicker(b, a, &c.kicker);
            }
            outlined(b, a, &c.title, if compact { 26.0 } else { 32.0 }, c.title_color.unwrap_or(GOLD));
            if c.record {
                b.spawn((RecordFlash, big(a, "NEW RECORD!", if compact { 18.0 } else { 22.0 }, GOLD)));
            }
            b.spawn(Node { column_gap: Val::Px(16.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                if let Some((name, color)) = &c.medal {
                    r.spawn((Node { width: Val::Px(64.0), height: Val::Px(64.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(4.0)), ..default() }, BackgroundColor(*color), BorderColor::all(Color::WHITE), BorderRadius::MAX, BoxShadow(vec![ShadowStyle { color: NAVY, x_offset: Val::Px(0.0), y_offset: Val::Px(4.0), spread_radius: Val::Px(0.0), blur_radius: Val::Px(0.0) }])))
                        .with_child(big(a, name, 13.0, Color::WHITE));
                }
                r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|v| {
                    v.spawn(big(a, &c.big, if compact { 40.0 } else { 54.0 }, Color::WHITE));
                    if !c.big_label.is_empty() {
                        v.spawn(txt(a, &c.big_label, 12.0, CREAM));
                    }
                });
            });
            for row in &c.rows {
                b.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                    r.spawn(txt(a, &row.label, if compact { 13.0 } else { 15.0 }, CREAM));
                    r.spawn(big(a, &row.value, if compact { 16.0 } else { 19.0 }, row.color));
                });
            }
            goal_rows(b, a, &c.goals_head, &c.goals, compact);
            for u in &c.unlocks {
                b.spawn(Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)), ..default() }).insert((BackgroundColor(hex(0x6a3fd0)), BorderRadius::all(Val::Px(9.0)))).with_children(|r| {
                    icon(r, &a.star, 16.0);
                    r.spawn(txt(a, &format!("UNLOCKED: {u}"), if compact { 11.0 } else { 13.0 }, Color::WHITE));
                });
            }
            card_buttons_row(b, a, &c.buttons, compact);
        });
    });
    root
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn manage(mut commands: Commands, hud: Res<ArcadeHud>, assets: Option<Res<UiAssets>>, area: Res<SafeArea>, touch: Res<TouchControls>, windows: Query<&Window, With<bevy::window::PrimaryWindow>>, mut ui: ResMut<UiState>, mut minimal: ResMut<crate::hud::HudMinimal>, mut was: Local<bool>) {
    let Some(a) = assets else { return };
    // Cards go compact on touch screens and on any short window (a phone held sideways).
    let small = touch.visible || windows.single().is_ok_and(|w| w.height() < 480.0);
    if hud.active != *was {
        *was = hud.active;
        minimal.0 = hud.active;
    }
    if !hud.active {
        for e in [ui.hud.take().map(|h| h.0), ui.intro.take().map(|h| h.0), ui.results.take().map(|h| h.0)].into_iter().flatten() {
            if let Ok(mut ec) = commands.get_entity(e) {
                ec.despawn();
            }
        }
        return;
    }
    let key = layout_key(&hud, touch.visible, &area);
    if ui.hud.as_ref().map(|h| h.1) != Some(key) {
        if let Some((e, _)) = ui.hud.take() {
            commands.entity(e).despawn();
        }
        ui.hud = Some((spawn_hud(&mut commands, &a, &area, &hud, touch.visible), key));
    }
    match (&ui.intro, &hud.intro) {
        (Some((e, old, t)), Some(new)) if old != new || *t != small => {
            commands.entity(*e).despawn();
            ui.intro = Some((spawn_intro(&mut commands, &a, &area, new, small), new.clone(), small));
        }
        (None, Some(new)) => ui.intro = Some((spawn_intro(&mut commands, &a, &area, new, small), new.clone(), small)),
        (Some((e, _, _)), None) => {
            commands.entity(*e).despawn();
            ui.intro = None;
        }
        _ => {}
    }
    match (&ui.results, &hud.results) {
        (Some((e, old, t)), Some(new)) if old != new || *t != small => {
            commands.entity(*e).despawn();
            ui.results = Some((spawn_results(&mut commands, &a, &area, new, small), new.clone(), small));
        }
        (None, Some(new)) => ui.results = Some((spawn_results(&mut commands, &a, &area, new, small), new.clone(), small)),
        (Some((e, _, _)), None) => {
            commands.entity(*e).despawn();
            ui.results = None;
        }
        _ => {}
    }
}

fn set_text(t: &mut Text, s: &str) {
    let s = clean(s.to_string());
    if t.0 != s {
        t.0 = s;
    }
}

#[allow(clippy::type_complexity)]
fn update(
    hud: Res<ArcadeHud>,
    time: Res<Time>,
    mut texts: Query<(&Slot, &mut Text, &mut TextColor)>,
    mut nodes: ParamSet<(
        Query<(&mut Node, &mut BackgroundColor), With<MeterFill>>,
        Query<&mut Node, With<TrackFill>>,
        Query<(&TrackMark, &mut Node, &mut BackgroundColor)>,
        Query<&mut Node, With<TrackMe>>,
        Query<(&BoardBg, &mut BackgroundColor)>,
        Query<&mut TextColor, (With<RecordFlash>, Without<Slot>)>,
    )>,
) {
    if !hud.active {
        return;
    }
    let pick = |s: Slot| -> Option<(String, Color)> {
        let stat = |o: Option<&Stat>, value: bool| o.map(|s| if value { (s.value.clone(), s.color) } else { (s.label.clone(), CREAM) });
        match s {
            Slot::CornerValue => stat(hud.corner.as_ref(), true),
            Slot::CornerLabel => stat(hud.corner.as_ref(), false),
            Slot::LeftValue(i) => stat(hud.left.get(i), true),
            Slot::LeftLabel(i) => stat(hud.left.get(i), false),
            Slot::CenterValue => stat(hud.center.as_ref(), true),
            Slot::CenterLabel => stat(hud.center.as_ref(), false),
            Slot::RightValue(i) => stat(hud.right.get(i), true),
            Slot::RightLabel(i) => stat(hud.right.get(i), false),
            Slot::BoardPlace(i) => hud.board.get(i).map(|r| (r.place.clone(), if r.me { GOLD } else { GOLD_HI })),
            Slot::BoardName(i) => hud.board.get(i).map(|r| (r.name.clone(), r.color)),
            Slot::BoardValue(i) => hud.board.get(i).map(|r| (r.value.clone(), CREAM)),
            Slot::MeterLabel => hud.meter.as_ref().map(|m| (m.label.clone(), m.color)),
            Slot::Banner => Some((hud.banner.clone(), hud.banner_color.unwrap_or(GOLD_HI))),
            Slot::Sub => Some((hud.sub.clone(), CREAM)),
            Slot::TrackLeft => hud.track.as_ref().map(|t| (t.left.clone(), CREAM)),
            Slot::TrackRight => hud.track.as_ref().map(|t| (t.right.clone(), CREAM)),
        }
    };
    for (slot, mut t, mut c) in &mut texts {
        if let Some((s, col)) = pick(*slot) {
            set_text(&mut t, &s);
            if c.0 != col {
                c.0 = col;
            }
        }
    }
    if let Some(m) = &hud.meter {
        for (mut n, mut bg) in nodes.p0().iter_mut() {
            let w = Val::Percent(m.frac.clamp(0.0, 1.0) * 100.0);
            if n.width != w {
                n.width = w;
            }
            if bg.0 != m.color {
                bg.0 = m.color;
            }
        }
    }
    if let Some(t) = &hud.track {
        let f = t.frac.clamp(0.0, 1.0) * 100.0;
        for mut n in nodes.p1().iter_mut() {
            if n.width != Val::Percent(f) {
                n.width = Val::Percent(f);
            }
        }
        for (m, mut n, mut bg) in nodes.p2().iter_mut() {
            if let Some((x, c)) = t.marks.get(m.0) {
                let l = Val::Percent(x.clamp(0.0, 1.0) * 100.0);
                if n.left != l {
                    n.left = l;
                }
                if bg.0 != *c {
                    bg.0 = *c;
                }
            }
        }
        for mut n in nodes.p3().iter_mut() {
            if n.left != Val::Percent(f) {
                n.left = Val::Percent(f);
            }
        }
    }
    for (b, mut bg) in nodes.p4().iter_mut() {
        let c = if hud.board.get(b.0).is_some_and(|r| r.me) { Color::srgba(1.0, 0.8, 0.2, 0.28) } else { Color::NONE };
        if bg.0 != c {
            bg.0 = c;
        }
    }
    let flash = (time.elapsed_secs() * 6.0).sin() > 0.0;
    for mut c in nodes.p5().iter_mut() {
        let col = if flash { GOLD } else { Color::WHITE };
        if c.0 != col {
            c.0 = col;
        }
    }
}

// Use the bounds displayed when the finger landed, before the intro can switch layouts.
// An offscreen camera (and some touch devices) has no mouse pointer for UI picking.
fn direct_card_touch(
    slot: Res<super::ExperimentSlot>,
    state: Res<AppState>,
    touches: Res<Touches>,
    buttons: Query<(&KeyButton, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>,
    mut clicks: ResMut<DockClicks>,
) {
    if *state != AppState::Playing || !matches!(slot.id, Some(super::ExperimentId::Race | super::ExperimentId::LastStar)) {
        return;
    }
    for finger in touches.iter_just_pressed() {
        if let Some((key, ..)) = buttons.iter().find(|(_, node, transform, visible)| {
            let scale = node.inverse_scale_factor();
            visible.get() && Rect::from_center_size(transform.translation * scale, node.size() * scale).contains(finger.start_position())
        }) {
            clicks.0.push(key.0);
            break;
        }
    }
}

fn card_buttons(q: Query<(&Interaction, &KeyButton), Changed<Interaction>>, mut clicks: ResMut<DockClicks>, state: Res<AppState>, slot: Res<super::ExperimentSlot>, last: Res<crate::last_input::LastInput>) {
    if matches!(slot.id, Some(super::ExperimentId::Race | super::ExperimentId::LastStar)) && last.touch() {
        return;
    }
    // Endless Run routes touch presses before its card can change layout. Don't
    // send the same key again here (a second track toggle would cancel the first).
    if *state != AppState::Playing || super::runner_touch::swipes_on() {
        return;
    }
    for (i, b) in &q {
        if *i == Interaction::Pressed {
            clicks.0.push(b.0);
        }
    }
}

/// Menus (pause, settings) draw over the game; hide ours meanwhile so they cannot take their taps.
fn overlay_display(state: Res<AppState>, mut roots: Query<&mut Visibility, With<Overlay>>) {
    let v = if *state == AppState::Playing { Visibility::Inherited } else { Visibility::Hidden };
    for mut vis in &mut roots {
        if *vis != v {
            *vis = v;
        }
    }
}

/// Ordinal for a 1-based place.
pub fn ordinal(place: usize) -> String {
    let suffix = match (place % 10, place % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{place}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinals_read_right() {
        let got: Vec<String> = [1, 2, 3, 4, 8, 11, 12, 13, 21, 22, 40].iter().map(|p| ordinal(*p)).collect();
        assert_eq!(got, ["1st", "2nd", "3rd", "4th", "8th", "11th", "12th", "13th", "21st", "22nd", "40th"]);
    }

    #[test]
    fn the_layout_key_tracks_what_needs_a_rebuild() {
        let area = SafeArea::default();
        let mut h = ArcadeHud { active: true, corner: Some(Stat::new("M", "0", Color::WHITE)), ..default() };
        let k1 = layout_key(&h, false, &area);
        h.corner.as_mut().unwrap().value = "120".into();
        assert_eq!(k1, layout_key(&h, false, &area), "a new value is an update, not a rebuild");
        h.right.push(Stat::new("COINS", "3", GOLD));
        assert_ne!(k1, layout_key(&h, false, &area), "a new stat rebuilds");
        assert_ne!(layout_key(&h, false, &area), layout_key(&h, true, &area), "touch rebuilds");
    }
}
