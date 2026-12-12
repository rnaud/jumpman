//! Kart Courier presentation: the [`CourierBridge`] between the experiment (`courier.rs`) and the bevy UI systems, the
//! HUD (run clock, tips and chain, the passenger card with its time bar, banners), the title card and the results card.
//! Built from the shell theme widgets in the same in-house look as Gem Clash and Star Swarm.
mod radar;
mod street;
pub use radar::Radar;
use super::XpEntity;
use crate::button_marker::BorderRadius;
use crate::safe_area::SafeArea;
use crate::shell::theme::*;
use crate::shell::{AppState, ReturnToMenu};
use crate::touch::TouchControls;
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Screen {
    #[default]
    None,
    Intro,
    Results,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    Start(Drive),
    Modes,
    Compare,
    Again,
    /// The next route (course).
    Route,
    Leave,
}

#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]
pub enum Drive {
    #[default]
    Shift,
    Free,
    Sprint,
}

/// What the passenger card says.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum JobView {
    #[default]
    None,
    /// Any marked fare can board.
    Waiting { title: String, detail:String },
    /// A passenger rides: time left over their limit (0..1), seconds left, and the landmark they asked for (empty on a
    /// route without named places).
    Riding { name: String, color: [f32; 3], frac: f32, left: f32, dest: String },
}

#[derive(Clone, Debug, Default)]
pub struct HudView {
    pub active: bool,
    pub drive: Drive,
    pub trial: String,
    pub ghost: String,
    pub sprint_goal: String,
    pub style: String,
    pub street: String,
    pub cuts: u32,
    pub speed: u32,
    pub clock: f32,
    pub score: u32,
    pub chain: u32,
    pub deliveries: u32,
    pub job: JobView,
    /// A short control reminder at the start of a run (empty once it has faded).
    pub hint: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct IntroView {
    pub ghost: Option<String>,
    pub best: Option<u32>,
    /// How to drive, phrased for the device in use.
    pub controls: Vec<String>,
    pub course: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResultsView {
    pub sprint: Option<String>,
    pub score: u32,
    pub verdict: String,
    pub record: bool,
    pub rows: Vec<(String, String)>,
}

#[derive(Resource, Default)]
pub struct CourierBridge {
    /// The mode runs: the HUD is up.
    pub on: bool,
    pub daylight: Option<(f32, f32)>,
    pub honk: bool,
    #[cfg(target_os="ios")]
    pub direction: Option<(&'static str, f32)>,
    pub radar: Option<Radar>,
    pub screen: Screen,
    pub hud: HudView,
    pub intro: IntroView,
    pub results: ResultsView,
    /// A banner: big line, small line, and a counter that changes with each new one.
    pub banner: (String, String, u32),
    /// Banner colour.
    pub banner_color: [f32; 3],
    pub cmds: Vec<Cmd>,
}

impl CourierBridge {
    pub fn banner(&mut self, big: impl Into<String>, small: impl Into<String>, color: [f32; 3]) {
        self.banner = (big.into(), small.into(), self.banner.2.wrapping_add(1));
        self.banner_color = color;
    }
}

pub struct CourierViewPlugin;

impl Plugin for CourierViewPlugin {
    fn build(&self, app: &mut App) {
        street::setup(app);
        app.init_resource::<CourierBridge>().init_resource::<UiState>();
        app.add_systems(Update, (manage_ui, radar::update, update_hud, ui_buttons, overlay_display).chain().after(super::run_frame).run_if(|b: Res<CourierBridge>| b.on));
        app.add_systems(Update, cleanup.after(super::run_frame).run_if(|b: Res<CourierBridge>| !b.on));
    }
}

#[derive(Component)]
struct Overlay;

#[derive(Component, Clone, Copy, PartialEq)]
enum Act {
    Start(Drive),
    Modes,
    Compare,
    Again,
    Route,
    Leave,
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum HudText {
    Label,
    Style,
    Street,
    Clock,
    Score,
    Chain,
    Name,
    Status,
    Banner,
    Sub,
    Hint,
}

#[derive(Component)]
struct TimeFill;
#[derive(Component)]
struct TimeBar;
#[derive(Component)]
struct ChainPill;
#[derive(Component)]
struct JobCard;

#[derive(Resource, Default)]
struct UiState {
    hud: Option<Entity>,
    hud_key: (bool, i32),
    screen: Option<(Entity, Screen, u64)>,
    banner_seen: u32,
    banner_t: f32,
}

fn cleanup(mut ui: ResMut<UiState>) {
    if ui.hud.is_some() || ui.screen.is_some() {
        *ui = UiState::default();
    }
}

fn root_node(area: &SafeArea) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        padding: UiRect { left: Val::Px(area.left), right: Val::Px(area.right), top: Val::Px(area.top), bottom: Val::Px(area.bottom) },
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn txt(a: &UiAssets, s: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(clean(s.to_string())), font(&a.body, size), TextColor(color), TextShadow { offset: Vec2::new(0.0, 1.5), color: NAVY })
}

const CARD_BG: Color = Color::srgba(0.02, 0.04, 0.16, 0.78);

fn spawn_hud(commands: &mut Commands, images: &mut Assets<Image>, a: &UiAssets, area: &SafeArea, touch: bool) -> Entity {
    let a = a.hud();
    let compact = touch;
    let mut node = root_node(area);
    node.padding.top = Val::Px(area.top.max(0.0) + if compact { 4.0 } else { 8.0 });
    node.padding.left = Val::Px(area.left.max(if compact { 10.0 } else { 14.0 }));
    // On touch the pause button sits at the top right.
    let right=if touch {area.right.max(crate::touch::MARGIN_X)+crate::touch::PAUSE_SIZE+10.}else{area.right.max(14.)};
    node.padding.right = Val::Px(right);
    node.align_items = AlignItems::Stretch;
    let root = commands.spawn((XpEntity, Overlay, GlobalZIndex(12), node,Visibility::Hidden)).id();
    let card = |w: f32| (Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(if compact { 7.0 } else { 10.0 }), Val::Px(if compact { 3.0 } else { 5.0 })), row_gap: Val::Px(2.0), width: Val::Px(w), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(CARD_BG), BorderRadius::all(Val::Px(10.0)));
    commands.entity(root).with_children(|p| {
        p.spawn(Node { align_items: AlignItems::FlexStart, justify_content: JustifyContent::SpaceBetween, width: Val::Percent(100.0), ..default() }).with_children(|row| {
            // Tips and chain.
            row.spawn((card(if compact { 128.0 } else { 170.0 }), BorderColor::all(GOLD_LO))).with_children(|c| {
                c.spawn((HudText::Label,txt(a, "TIPS", if compact { 9.0 } else { 11.0 }, CREAM)));
                c.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(5.0), ..default() }).with_children(|r| {

                    r.spawn((HudText::Score, Text::new("0"), font(&a.display, if compact { 18.0 } else { 26.0 }), TextColor(GOLD_HI), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY }));
                });
                c.spawn((ChainPill, Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)), align_self: AlignSelf::FlexStart, ..default() }, BackgroundColor(hex(0xe5302a)), BorderRadius::all(Val::Px(6.0)), Visibility::Hidden)).with_children(|k| {
                    k.spawn((HudText::Chain, Text::new(""), font(&a.body, if compact { 10.0 } else { 12.0 }), TextColor(Color::WHITE)));
                });
            });
            // The run clock.
            row.spawn((Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(12.0), Val::Px(2.0)), min_width: Val::Px(if compact { 76.0 } else { 104.0 }), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(CARD_BG), BorderColor::all(NAVY_2), BorderRadius::all(Val::Px(12.0)))).with_children(|c| {
                c.spawn((HudText::Clock, Text::new(""), font(&a.display, if compact { 24.0 } else { 34.0 }), TextColor(GOLD_HI), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY }));
            });
            // The passenger.
            row.spawn((JobCard, crate::button_marker::Button,Act::Compare,card(if compact { 175.0 } else { 218.0 }), BorderColor::all(CREAM), Visibility::Hidden)).with_children(|c| {
                c.spawn((HudText::Name, Text::new(""), font(&a.body, if compact { 11.0 } else { 14.0 }), TextColor(CREAM), TextShadow { offset: Vec2::new(0.0, 1.5), color: NAVY }));
                c.spawn((HudText::Status, Text::new(""), font(&a.body, if compact { 9.0 } else { 11.0 }), TextColor(Color::srgba(1.0, 0.96, 0.86, 0.85))));
                c.spawn((TimeBar, Node { height: Val::Px(if compact { 8.0 } else { 11.0 }), width: Val::Percent(100.0), border: UiRect::all(Val::Px(1.0)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)), BorderColor::all(NAVY), BorderRadius::all(Val::Px(4.0)))).with_children(|bar| {
                    bar.spawn((TimeFill, Node { height: Val::Percent(100.0), width: Val::Percent(100.0), ..default() }, BackgroundColor(hex(0x58d26a))));
                });
            });
        });
        p.spawn(Node { position_type: PositionType::Absolute, top: Val::Px(area.top+if compact{66.}else{88.}), right:Val::Px(right),flex_direction:FlexDirection::Column,align_items:AlignItems::FlexEnd,row_gap:Val::Px(3.),..default() }).with_children(|c|{
            for (k,color) in [(HudText::Style,GOLD_HI),(HudText::Street,hex(0x83ffef))]{
                c.spawn((k,txt(a,"",if compact{11.}else{14.},color),BackgroundColor(CARD_BG)));
            }
        });
        p.spawn(Node { position_type: PositionType::Absolute, top: Val::Percent(26.0), left: Val::Px(0.0), width: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|c| {
            c.spawn((HudText::Banner, Text::new(""), font(&a.display, if compact { 34.0 } else { 52.0 }), TextColor(GOLD_HI), TextShadow { offset: Vec2::new(0.0, 3.0), color: NAVY }, UiTransform::default()));
            c.spawn((HudText::Sub, Text::new(""), font(&a.body, if compact { 13.0 } else { 18.0 }), TextColor(CREAM), TextShadow { offset: Vec2::new(0.0, 2.0), color: NAVY }));
        });
        p.spawn(Node { position_type: PositionType::Absolute, bottom: Val::Px(if compact { 6.0 } else { 16.0 }), left: Val::Px(0.0), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() }).with_children(|c| {
            c.spawn((HudText::Hint, Text::new(""), font(&a.body, if compact { 11.0 } else { 13.0 }), TextColor(Color::srgba(1.0, 0.96, 0.86, 0.8)), TextShadow { offset: Vec2::new(0.0, 1.5), color: NAVY }));
        });
    });
    radar::spawn(commands, images, root, a, area, touch);
    root
}

fn spawn_intro(commands: &mut Commands, a: &UiAssets, area: &SafeArea, v: &IntroView, touch: bool) -> Entity {
    let mut node = root_node(area);
    node.justify_content = JustifyContent::Center;
    let root = commands.spawn((XpEntity, Overlay, GlobalZIndex(26), node, BackgroundColor(Color::srgba(0.01, 0.02, 0.1, 0.45)))).id();
    let compact = touch;
    commands.entity(root).with_children(|p| {
        panel(p, a, Node { padding: UiRect::axes(Val::Px(if compact { 18.0 } else { 30.0 }), Val::Px(if compact { 8.0 } else { 14.0 }), ), row_gap: Val::Px(if compact { 3.0 } else { 6.0 }), width: Val::Px(560.0), max_width: Val::Percent(94.0), align_items: AlignItems::Center, ..default() }).with_children(|b| {
            kicker(b, a, &v.course);
            outlined(b, a, "KART COURIER", if compact { 26.0 } else { 36.0 }, GOLD);
            b.spawn(txt(a, "Compare fares, pick up any gold marker and follow the arrow. Mix tricks for combos. Your rider's favorite adds 15.", if compact { 11.0 } else { 14.0 }, CREAM)).insert(Node { max_width: Val::Px(500.0), ..default() }).insert(TextLayout::justify(Justify::Center));
            b.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, margin: UiRect::top(Val::Px(4.0)), ..default() }).with_children(|c| {
                // Touch can become active after the title was first presented.
                let touch_controls;
                let controls=if touch {
                    touch_controls=super::courier::controls_text(super::courier::Device::Touch);
                    &touch_controls
                } else {&v.controls};
                for l in controls {
                    c.spawn(txt(a, l, if compact { 10.0 } else { 12.0 }, GOLD_HI));
                }
            });
            let best=v.best.map_or("-".into(),coins);
            let pb=v.ghost.as_deref().unwrap_or("-");
            b.spawn(txt(a,&format!("BEST SHIFT   {best}      GHOST   {pb}"),if compact{11.}else{14.},GOLD));
            let h=if compact {36.} else {44.};
            for row in [
                &[(Act::Start(Drive::Shift),"START SHIFT",ButtonKind::Green),(Act::Start(Drive::Free),"FREE DRIVE",ButtonKind::Blue),(Act::Start(Drive::Sprint),"GHOST RUN",ButtonKind::Gold)][..],
                &[(Act::Route,"ROUTE",ButtonKind::Chip),(Act::Leave,"LEAVE",ButtonKind::Chip)][..]
            ] {
                b.spawn(Node { column_gap:Val::Px(9.),margin:UiRect::top(Val::Px(3.)),..default() }).with_children(|r|{
                    for &(action,label,kind) in row {
                            button(r,a,ButtonSpec::new(kind,Val::Px(if compact{132.}else{151.}),Val::Px(h),if compact{14.}else{16.}),label).insert(action);
                    }
                });
            }
            b.spawn(txt(a,"FREE DRIVE   No timer       GHOST RUN   Race through 3 gates",if compact{10.}else{12.},CREAM));
        });
    });
    root
}

fn spawn_results(commands: &mut Commands, a: &UiAssets, area: &SafeArea, v: &ResultsView, touch: bool) -> Entity {
    let mut node = root_node(area);
    node.justify_content = JustifyContent::Center;
    let root = commands.spawn((XpEntity, Overlay, GlobalZIndex(26), node, BackgroundColor(Color::srgba(0.08, 0.06, 0.0, 0.72)))).id();
    let compact = touch;
    commands.entity(root).with_children(|p| {
        panel(p, a, Node { padding: UiRect::axes(Val::Px(if compact { 18.0 } else { 30.0 }), Val::Px(if compact { 8.0 } else { 14.0 })), row_gap: Val::Px(if compact { 2.0 } else { 5.0 }), width: Val::Px(520.0), max_width: Val::Percent(94.0), align_items: AlignItems::Center, ..default() }).with_children(|b| {
            kicker(b, a, if v.sprint.is_some() {"GHOST RUN"} else {"SHIFT OVER"});
            b.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() }).with_children(|r| {
                if v.sprint.is_none(){icon(r, &a.coin, if compact { 24.0 } else { 34.0 });}
                outlined(r, a, &v.sprint.clone().unwrap_or_else(||coins(v.score)), if compact { 28.0 } else { 40.0 }, GOLD);
            });
            b.spawn(txt(a, &v.verdict, if compact { 12.0 } else { 15.0 }, if v.record { GOLD_HI } else { CREAM }));
            b.spawn(Node { flex_direction: FlexDirection::Column, width: Val::Percent(100.0), row_gap: Val::Px(if compact { 1.0 } else { 3.0 }), margin: UiRect::top(Val::Px(4.0)), padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), ..default() }).insert(tray(NAVY_2)).with_children(|t| {
                for (k, val) in &v.rows {
                    t.spawn(Node { justify_content: JustifyContent::SpaceBetween, width: Val::Percent(100.0), ..default() }).with_children(|r| {
                        r.spawn(txt(a, k, if compact { 11.0 } else { 14.0 }, CREAM));
                        r.spawn(txt(a, val, if compact { 11.0 } else { 14.0 }, GOLD_HI));
                    });
                }
            });
            b.spawn(Node { column_gap: Val::Px(12.0), margin: UiRect::top(Val::Px(6.0)), ..default() }).with_children(|r| {
                let mut x = button(r, a, ButtonSpec::new(ButtonKind::Green, Val::Px(162.0), Val::Px(if compact { 36.0 } else { 44.0 }), 18.0), "DRIVE AGAIN");
                x.insert(Act::Again);
                button(r,a,ButtonSpec::new(ButtonKind::Blue,Val::Px(106.),Val::Px(if compact{36.}else{44.}),15.),"MODES").insert(Act::Modes);
                let mut m = button(r, a, ButtonSpec::new(ButtonKind::Blue, Val::Px(120.0), Val::Px(if compact { 36.0 } else { 44.0 }), 16.0), "LEAVE");
                m.insert(Act::Leave);
            });
        });
    });
    root
}

/// `1234` -> `1,234`.
pub fn coins(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `75.2` -> `1:16` (rounded up, as a clock counting down reads).
pub fn clock_text(secs: f32) -> String {
    let s = secs.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn manage_ui(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    bridge: Res<CourierBridge>,
    assets: Option<Res<UiAssets>>,
    area: Res<SafeArea>,
    tc: Res<TouchControls>,
    mut ui: ResMut<UiState>,
) {
    let Some(a) = assets else { return };
    let key = (tc.visible, area.left as i32 + area.right as i32 * 7 + area.top as i32 * 13);
    if ui.hud.is_none() || ui.hud_key != key {
        if let Some(e) = ui.hud.take() {
            commands.entity(e).despawn();
        }
        ui.hud = Some(spawn_hud(&mut commands, &mut images, &a, &area, tc.visible));
        ui.hud_key = key;
    }
    let sig: u64 = match bridge.screen {
        Screen::None => 0,
        Screen::Intro => 1 + bridge.intro.controls.iter().map(|l| l.len() as u64 * 31).sum::<u64>() + bridge.intro.best.unwrap_or(0) as u64 * 7 + key.1 as u64 * 1_000_003 + key.0 as u64 * 13,
        Screen::Results => 2 + bridge.results.score as u64 * 11 + bridge.results.rows.len() as u64 * 977 + key.1 as u64 * 1_000_003 + key.0 as u64 * 13,
    };
    let have = ui.screen.map(|(_, s, g)| (s, g));
    if have != Some((bridge.screen, sig)) && !(bridge.screen == Screen::None && ui.screen.is_none()) {
        if let Some((e, ..)) = ui.screen.take() {
            commands.entity(e).despawn();
        }
        let e = match bridge.screen {
            Screen::None => None,
            Screen::Intro => Some(spawn_intro(&mut commands, &a, &area, &bridge.intro, tc.visible)),
            Screen::Results => Some(spawn_results(&mut commands, &a, &area, &bridge.results, tc.visible)),
        };
        ui.screen = e.map(|e| (e, bridge.screen, sig));
    }
}

fn set_text(t: &mut Text, s: &str) {
    if t.0 != s {
        t.0 = s.to_string();
    }
}

fn rgb(c: [f32; 3]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}

/// Green, then yellow, then red as a passenger's time runs down.
pub fn time_color(frac: f32) -> Color {
    if frac > 0.5 {
        hex(0x58d26a)
    } else if frac > 0.25 {
        hex(0xffcc33)
    } else {
        hex(0xff5a3c)
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_hud(
    bridge: Res<CourierBridge>,
    time: Res<Time<Real>>,
    mut ui: ResMut<UiState>,
    mut texts: Query<(&HudText, &mut Text, &mut TextColor, Option<&mut UiTransform>)>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), (With<TimeFill>, Without<ChainPill>)>,
    mut bar: Query<&mut Visibility, (With<TimeBar>, Without<ChainPill>, Without<JobCard>)>,
    mut pill: Query<&mut Visibility, (With<ChainPill>, Without<TimeBar>, Without<JobCard>)>,
    mut card: Query<(&mut Visibility, &mut BorderColor), (With<JobCard>, Without<TimeBar>, Without<ChainPill>)>,
) {
    let dt = time.delta_secs().min(0.1);
    let h = &bridge.hud;
    if bridge.banner.2 != ui.banner_seen {
        ui.banner_seen = bridge.banner.2;
        ui.banner_t = 0.0;
    } else {
        ui.banner_t += dt;
    }
    let bt = ui.banner_t;
    let show_banner = bt < 1.8 && !bridge.banner.0.is_empty() && bridge.screen == Screen::None;
    let t = time.elapsed_secs();
    for (kind, mut text, mut color, tf) in &mut texts {
        match kind {
            HudText::Label=>set_text(&mut text,match h.drive {Drive::Shift=>"TIPS",Drive::Free=>"FREE DRIVE",Drive::Sprint=>"GHOST RUN"}),
            HudText::Style=>set_text(&mut text,&h.style),
            HudText::Street=>set_text(&mut text,&h.street),
            HudText::Clock => {
                let clock=match h.drive {Drive::Free=>format!("{} KM/H",h.speed),Drive::Sprint=>h.trial.clone(),Drive::Shift=>clock_text(h.clock)};
                set_text(&mut text, &clock);
                let low = h.drive==Drive::Shift && h.clock < 10.0;
                color.0 = if low && (t * 4.0).fract() < 0.5 { RED_HI } else if low { hex(0xff3020) } else { GOLD_HI };
            }
            HudText::Score => set_text(&mut text, &match h.drive {
                Drive::Shift=>coins(h.score),Drive::Sprint=>h.ghost.clone(),
                Drive::Free if bridge.radar.is_some()=>format!("{}/6 CUTS",h.cuts),
                Drive::Free=>"EXPLORE".into()
            }),
            HudText::Chain => set_text(&mut text, &if h.chain > 0 { format!("CHAIN x{}  TIPS x{:.2}", h.chain, super::courier_core::chain_mult(h.chain)) } else { String::new() }),
            HudText::Name => match &h.job {
                JobView::Waiting { title,.. } => {
                    set_text(&mut text, title);
                    color.0 = GOLD_HI;
                }
                JobView::Riding { name, color: c, .. } => {
                    set_text(&mut text, &name.to_uppercase());
                    color.0 = rgb(*c);
                }
                JobView::None => {
                    color.0=GOLD_HI;
                    set_text(&mut text,if h.drive==Drive::Sprint{&h.sprint_goal}else{"FREE DRIVE"});
                }
            },
            HudText::Status => set_text(
                &mut text,
                &match &h.job {
                    JobView::Waiting { detail,.. } => detail.clone(),
                    JobView::Riding { frac, dest, .. } if *frac < 0.25 && !dest.is_empty() => format!("HURRY! TO {dest}"),
                    JobView::Riding { frac, .. } if *frac < 0.25 => "HURRY UP!".to_string(),
                    JobView::Riding { dest, .. } if !dest.is_empty() => format!("TAKE ME TO {dest}"),
                    JobView::Riding { .. } => "TAKE ME TO THE GREEN BEAM".to_string(),
                    JobView::None => "TAP FOR MODES".into(),
                },
            ),
            HudText::Banner => {
                set_text(&mut text, if show_banner { &bridge.banner.0 } else { "" });
                color.0 = rgb(bridge.banner_color);
                if let Some(mut tf) = tf {
                    // Pops in big, settles, then fades out.
                    let k = if bt < 0.18 { 1.5 - bt / 0.18 * 0.5 } else { 1.0 };
                    tf.scale = Vec2::splat(k);
                }
                let fade = ((1.8 - bt) / 0.4).clamp(0.0, 1.0);
                color.0 = color.0.with_alpha(fade);
            }
            HudText::Sub => {
                set_text(&mut text, if show_banner { &bridge.banner.1 } else { "" });
                color.0 = CREAM.with_alpha(((1.8 - bt) / 0.4).clamp(0.0, 1.0));
            }
            HudText::Hint => set_text(&mut text, if bridge.screen == Screen::None { &h.hint } else { "" }),
        }
    }
    let riding = matches!(h.job, JobView::Riding { .. });
    for (mut node, mut bg) in &mut fill {
        if let JobView::Riding { frac, .. } = h.job {
            node.width = Val::Percent(frac.clamp(0.0, 1.0) * 100.0);
            bg.0 = time_color(frac);
        }
    }
    for mut v in &mut bar {
        let want = if riding { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    for mut v in &mut pill {
        let want = if h.chain > 0 { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    for (mut v, mut border) in &mut card {
        let want = if h.drive!=Drive::Shift || h.job != JobView::None { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
        let c = match &h.job {
            JobView::Riding { frac, .. } => time_color(*frac),
            JobView::Waiting { .. } => GOLD,
            JobView::None => CREAM,
        };
        *border = BorderColor::all(c);
    }
}

fn ui_buttons(mut bridge: ResMut<CourierBridge>, q: Query<(&Interaction, &Act), Changed<Interaction>>, state: Res<AppState>, mut leave: MessageWriter<ReturnToMenu>) {
    if *state != AppState::Playing {
        return;
    }
    for (i, act) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        match act {
            Act::Start(drive) => bridge.cmds.push(Cmd::Start(*drive)),
            Act::Modes => bridge.cmds.push(Cmd::Modes),
            Act::Compare if bridge.screen==Screen::None && bridge.hud.active => {
                if bridge.hud.drive!=Drive::Shift { bridge.cmds.push(Cmd::Modes); }
                else if matches!(bridge.hud.job,JobView::Waiting{..}) {bridge.cmds.push(Cmd::Compare);}
            }
            Act::Compare=>{},
            Act::Again => bridge.cmds.push(Cmd::Again),
            Act::Route => bridge.cmds.push(Cmd::Route),
            Act::Leave => {
                leave.write(ReturnToMenu);
            }
        }
    }
}

/// Menus (pause, settings) draw over the game; hide ours meanwhile so it cannot take their taps.
fn overlay_display(state: Res<AppState>,ui:Res<UiState>,bridge:Res<CourierBridge>,mut roots: Query<(Entity,&mut Visibility), With<Overlay>>) {
    for (e,mut vis) in &mut roots {
        let v = if *state == AppState::Playing && (ui.hud!=Some(e) || bridge.screen==Screen::None) { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != v {
            *vis = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_like_a_game() {
        assert_eq!(coins(0), "0");
        assert_eq!(coins(999), "999");
        assert_eq!(coins(1234), "1,234");
        assert_eq!(coins(1234567), "1,234,567");
        assert_eq!(clock_text(60.0), "1:00");
        assert_eq!(clock_text(59.01), "1:00");
        assert_eq!(clock_text(9.5), "0:10");
        assert_eq!(clock_text(-3.0), "0:00");
    }
}
