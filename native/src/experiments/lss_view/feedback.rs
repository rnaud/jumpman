//! Player-involved contacts only. Feedback survives multiple fixed steps in one
//! frame, but each confirmed hit emits particles just once.
use super::*;
use crate::fx::pickup_fx::PickupFx;

const COUNT: usize = 6;
pub struct Impact {
    pub start: f32,
    at: Vec3,
    label: String,
    color: Color,
    large: bool,
    ko: bool,
    fresh: bool,
}
impl Impact {
    pub fn hit(at: Vec3, start: f32, hurt: bool, dmg: f32, shield: f32) -> Self {
        let label = if dmg <= 0. {
            format!("BLOCK {:.0}", shield.ceil())
        } else if shield > 0. {
            format!("BREAK  -{:.0}", dmg.ceil())
        } else {
            format!("-{:.0}", dmg.ceil())
        };
        let color = if dmg <= 0. {
            hex(0x75ecff)
        } else if hurt {
            hex(0xff7159)
        } else if dmg >= 15. {
            GOLD_HI
        } else {
            Color::WHITE
        };
        Self {
            start,
            at,
            label,
            color,
            large: dmg >= 15.,
            ko: false,
            fresh: true,
        }
    }
    pub fn knockout(at: Vec3, start: f32) -> Self {
        Self {
            start,
            at,
            label: String::new(),
            color: GOLD_HI,
            large: true,
            ko: true,
            fresh: true,
        }
    }
}

impl LssBridge {
    pub fn push_impact(&mut self, impact: Impact) {
        if self.impacts.len() >= COUNT {
            self.impacts.remove(0);
        }
        self.impacts.push(impact);
    }
}

#[derive(Component)]
pub(super) struct Number(usize);
#[derive(Component)]
pub(super) struct Notice;
#[derive(Component)]
pub(super) struct Ribbon;
#[derive(Component)]
pub(super) struct Confetti(usize);
#[derive(Component)]
pub(super) struct Medallion;

pub(super) fn spawn(commands: &mut Commands, a: &UiAssets) {
    commands
        .spawn((XpEntity, Overlay, GlobalZIndex(14), abs(Some(0.), Some(0.), Some(0.), Some(0.))))
        .with_children(|p| {
            for i in 0..COUNT {
                p.spawn((
                    Number(i),
                    Text::new(""),
                    TextLayout::justify(Justify::Center),
                    font(&a.display, 24.),
                    TextColor(GOLD_HI),
                    TextShadow {
                        offset: Vec2::new(1., 2.),
                        color: NAVY,
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(160.),
                        ..default()
                    },
                ));
            }
            for i in 0..56 {
                let c = [GOLD, hex(0xff5886), hex(0x55ecff), CREAM, hex(0xbe97ff)][i % 5];
                p.spawn((
                    Confetti(i),
                    Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        width: Val::Px(6.),
                        height: Val::Px(12.),
                        ..default()
                    },
                    BackgroundColor(c),
                ));
            }
            p.spawn((
                Ribbon,
                Node {
                    display: Display::None,
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.),
                    top: Val::Percent(25.),
                    padding: UiRect::axes(Val::Px(15.), Val::Px(4.)),
                    border: UiRect::all(Val::Px(2.)),
                    column_gap: Val::Px(10.),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BorderColor::all(GOLD),
                BorderRadius::all(Val::Px(18.)),
                BackgroundColor(NAVY.with_alpha(0.96)),
            ))
            .with_children(|r| {
                r.spawn((
                    Medallion,
                    ImageNode::default(),
                    Node {
                        width: Val::Px(33.),
                        height: Val::Px(33.),
                        ..default()
                    },
                ));
                r.spawn((
                    Notice,
                    Text::new(""),
                    font(&a.display, 22.),
                    TextLayout::justify(Justify::Center),
                    TextColor(GOLD_HI),
                    TextShadow {
                        offset: Vec2::new(0., 2.),
                        color: hex(0x784124),
                    },
                ));
            });
        });
}

pub(super) fn impacts(
    mut b: ResMut<LssBridge>,
    mut fx: ResMut<PickupFx>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut labels: Query<(
        &Number,
        &mut Text,
        &mut Node,
        &mut TextFont,
        &mut TextColor,
        &mut TextShadow,
        &mut UiTransform,
    )>,
) {
    let Ok((cam, gt)) = cam.single() else { return };
    let Some(rect) = cam.logical_viewport_rect() else { return };
    let now = b.time;
    let show = b.card.is_none();
    let mut positions = [None; COUNT];
    for (i, hit) in b.impacts.iter_mut().enumerate() {
        if std::mem::take(&mut hit.fresh) {
            let c = hit.color.to_srgba();
            let rgb = [c.red, c.green, c.blue];
            let (n, r) = if hit.ko {
                (20, 260.)
            } else if hit.large {
                (9, 165.)
            } else {
                (4, 96.)
            };
            fx.halo(hit.at, rgb, r, if hit.ko { 0.48 } else { 0.22 });
            fx.sparkle(hit.at, rgb, n, if hit.ko { 480. } else { 285. }, if hit.large { 55. } else { 35. });
        }
        if !show || hit.ko {
            continue;
        }
        if let Ok(mut p) = cam.world_to_viewport(gt, hit.at) {
            let t = (now - hit.start).max(0.);
            if !rect.contains(p) {
                continue;
            }
            p.x += if p.x < rect.center().x { -40. } else { 40. };
            p.y -= 22. + 46. * t;
            for _ in 0..i {
                if positions[..i]
                    .iter()
                    .flatten()
                    .any(|q: &Vec2| (p.x - q.x).abs() < 60. && (p.y - q.y).abs() < 26.)
                {
                    p.y -= 27.;
                } else {
                    break;
                }
            }
            positions[i] = Some(p);
        }
    }
    for (idx, mut txt, mut node, mut font, mut color, mut shadow, mut tr) in &mut labels {
        let Some(p) = positions[idx.0] else {
            set_display(&mut node, false);
            continue;
        };
        let hit = &b.impacts[idx.0];
        let t = now - hit.start;
        set_display(&mut node, true);
        node.left = Val::Px(p.x - 80.);
        node.top = Val::Px(p.y - 15.);
        if txt.0 != hit.label {
            txt.0.clone_from(&hit.label);
        }
        font.font_size = FontSize::Px(if hit.large { 29. } else { 22. });
        let alpha = ((0.82 - t) / 0.24).clamp(0., 1.);
        color.0 = hit.color.with_alpha(alpha);
        shadow.color = NAVY.with_alpha(alpha);
        tr.scale = Vec2::splat(1. + 0.38 * (1. - t / 0.16).max(0.).powi(2));
    }
}

pub(super) fn celebration(
    b: Res<LssBridge>,
    pools: Res<Pools>,
    mut ribbon: Query<(&mut Node, &mut UiTransform), With<Ribbon>>,
    mut label: Query<(&mut Text, &mut TextFont), With<Notice>>,
    mut medals: Query<&mut ImageNode, With<Medallion>>,
    mut bits: Query<(&Confetti, &mut Node, &mut UiTransform), Without<Ribbon>>,
) {
    let win = b.victory;
    let ko = b.knockout.as_ref().filter(|(t, _)| b.time - *t < 1.28 && b.card.is_none());
    let show = win.is_some() || ko.is_some();
    let age = win.or_else(|| ko.map(|(t, _)| b.time - *t)).unwrap_or(0.);
    for (mut node, mut tr) in &mut ribbon {
        set_display(&mut node, show);
        if !show {
            continue;
        }
        let w = if win.is_some() { 354. } else { 264. };
        node.width = Val::Px(w);
        node.margin = UiRect::left(Val::Px(-w / 2.));
        node.top = Val::Percent(if win.is_some() { 14. } else { 28. });
        tr.scale = Vec2::splat(1. - 0.42 * (1. - age / 0.18).max(0.).powi(2));
    }
    if show {
        if let Some(shared) = &pools.shared {
            for mut m in &mut medals {
                if m.image != shared.icons[3] {
                    m.image = shared.icons[3].clone();
                }
            }
        }
        for (mut txt, mut font) in &mut label {
            let title = if win.is_some() { "LAST STAR STANDING" } else { &ko.unwrap().1 };
            if txt.0 != title {
                txt.0 = title.into();
            }
            font.font_size = FontSize::Px(if win.is_some() { 30. } else { 20. });
        }
    }
    for (bit, mut node, mut tr) in &mut bits {
        let i = bit.0 as f32;
        let t = age - (i * 0.38197).fract() * if win.is_some() { 1.35 } else { 0.14 };
        let big = win.is_some();
        let visible = show && t >= 0. && (big || (bit.0 < 16 && t < 0.68));
        set_display(&mut node, visible);
        if !visible {
            continue;
        }
        let side = if bit.0 % 2 == 0 { 1. } else { -1. };
        let v = (i * 0.75488).fract();
        let (x, y) = if big {
            (
                (i * 0.61803).fract() * 100. + 3. * (t * 5. + i).sin(),
                -5. + (27. + v * 31.) * t + 6. * t * t,
            )
        } else {
            (50. + side * (12. + (13. + v * 16.) * t), 32. - (25. + v * 30.) * t + 90. * t * t)
        };
        node.left = Val::Percent(x);
        node.top = Val::Percent(y);
        tr.rotation = Rot2::radians(i + t * (5. + v * 8.));
        tr.scale = Vec2::new((i + t * 10.).cos().abs(), if big { 1. } else { 0.64 });
    }
}

// A cool violet dusk builds through the last five. Switch to warm light
// for the win shot, then hand the exact camera and sunlight back on exit.
#[derive(Default)]
pub(super) struct Lights {
    sun: Option<(Entity, Color, f32)>,
    grade: Option<(Entity, bevy::render::view::ColorGradingGlobal)>,
    dusk: f32,
    gold: f32,
}
pub(super) fn lighting(
    b: Res<LssBridge>,
    time: Res<Time>,
    mut saved: Local<Lights>,
    mut sun: Query<(Entity, &mut DirectionalLight)>,
    mut cam: Query<(Entity, &mut bevy::render::view::ColorGrading), With<MainCamera>>,
) {
    let win = b.active && (b.victory.is_some() || b.card.as_ref().is_some_and(|c| c.kind == CardKind::Win));
    let closing = b.active && b.closing;
    if !win && !closing {
        if let Some((e, c, p)) = saved.sun.take() {
            if let Ok((_, mut s)) = sun.get_mut(e) {
                s.color = c;
                s.illuminance = p;
            }
        }
        if let Some((e, grade)) = saved.grade.take() {
            if let Ok((_, mut c)) = cam.get_mut(e) {
                c.global = grade;
            }
        }
        saved.dusk = 0.;
        saved.gold = 0.;
        return;
    }
    let k = 1. - (-time.delta_secs() * if win { 4. } else { 1.35 }).exp();
    saved.dusk += ((if closing { 1. } else { 0. }) - saved.dusk) * k;
    saved.gold += ((if win { 1. } else { 0. }) - saved.gold) * k;
    let (d, w) = (saved.dusk, saved.gold);
    if let Ok((id, mut s)) = sun.single_mut() {
        let (_, c, p) = *saved.sun.get_or_insert((id, s.color, s.illuminance));
        s.illuminance = p * (1. - 0.32 * d + 0.15 * w);
        s.color = c.mix(&hex(0xaf84ff), d).mix(&hex(0xffce77), w);
    }
    if let Ok((id, mut c)) = cam.single_mut() {
        let (_, orig) = saved.grade.get_or_insert_with(|| (id, c.global.clone()));
        c.global.exposure = orig.exposure - 0.38 * d + 0.23 * w;
        c.global.tint = orig.tint + 0.021 * d;
        c.global.temperature = orig.temperature - 0.016 * d + 0.023 * w;
    }
}
