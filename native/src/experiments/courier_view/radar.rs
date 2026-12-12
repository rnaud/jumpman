//! Heading-up map. Cache geography once and rotate the crop, never the icons.
use super::*;
use crate::game::courier_city::{self as cc, Kind};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::sync::OnceLock;

const N: i32 = 192;
const R: i32 = N / 2;
const SIDE: i32 = 440;
const UNIT: f64 = 80.;
type Pixel = [u8; 4];
const INK: Pixel = [12, 19, 39, 255];
const WHITE: Pixel = [255, 253, 223, 255];
const SEA: Pixel = [23, 100, 145, 235];
const AQUA: Pixel = [77, 244, 240, 255];

#[derive(Default)]
pub struct Radar {
    pub pos: [f64; 2],
    pub yaw: f64,
    pub fares: Vec<[f64; 2]>,
    pub focus: Option<[f64; 2]>,
    pub events: Vec<[f64; 2]>,
    pub goal: Option<[f64; 2]>,
    pub district: &'static str,
}

#[derive(Component)]
pub(super) struct Map;
#[derive(Component)]
pub(super) struct Neighborhood;

pub(super) fn spawn(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    root: Entity,
    assets: &UiAssets,
    area: &SafeArea,
    touch: bool,
) {
    let size = if touch { Val::VMin(22.) } else { Val::Px(136.) };
    commands.entity(root).with_children(|p| {
        p.spawn((
            Map,
            ImageNode::new(images.add(texture())),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(area.left.max(14.)),
                top: Val::Px(area.top + if touch { 77. } else { 100. }),
                width: size,
                height: size,
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((
                Neighborhood,
                txt(assets, "", if touch { 10. } else { 13. }, CREAM),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Percent(102.),
                    ..default()
                },
                BackgroundColor(CARD_BG),
            ));
        });
    });
}

fn put(data: &mut [u8], w: i32, x: i32, y: i32, c: Pixel) {
    if (0..w).contains(&x) && (0..w).contains(&y) {
        let i = ((y * w + x) * 4) as usize;
        data[i..i + 4].copy_from_slice(&c);
    }
}
fn disk(d: &mut [u8], w: i32, x: i32, y: i32, r: i32, c: Pixel) {
    for j in -r..=r {
        for i in -r..=r {
            if i * i + j * j <= r * r {
                put(d, w, x + i, y + j, c);
            }
        }
    }
}
fn geography() -> &'static [u8] {
    static BASE: OnceLock<Vec<u8>> = OnceLock::new();
    BASE.get_or_init(|| {
        let mut d = vec![0; (SIDE * SIDE * 4) as usize];
        let city = cc::city();
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (a, b) = ((x - SIDE / 2) as f64 * UNIT, (y - SIDE / 2) as f64 * UNIT);
                let c = if city.pier.iter().any(|r| r.contains(a, b)) {
                    [212, 166, 113, 255]
                } else if cc::shore(a, b).0 < 0. {
                    SEA
                } else if b < -2150. {
                    [29, 68, 72, 235]
                } else if a < -4300. {
                    [79, 55, 67, 235]
                } else {
                    [34, 40, 65, 235]
                };
                put(&mut d, SIDE, x, y, c);
            }
        }
        let mut stamp = |[x, z]: [f64; 2], r, c| {
            disk(
                &mut d,
                SIDE,
                (x / UNIT).round() as i32 + SIDE / 2,
                (z / UNIT).round() as i32 + SIDE / 2,
                r,
                c,
            )
        };
        for road in &city.roads {
            let mut s = 0.;
            while s < road.length() {
                stamp(
                    road.at(s).0,
                    (road.width / (2. * UNIT)) as i32,
                    [133, 158, 176, 255],
                );
                s += UNIT * 0.65;
            }
        }
        for r in &city.roundabouts {
            stamp(r.c, (r.r_out / UNIT) as i32, [133, 158, 176, 255]);
            stamp(r.c, (r.r_in / UNIT) as i32, INK);
        }
        for cut in &cc::SHORTCUTS {
            for i in 0..=36 {
                let p = std::array::from_fn(|k| {
                    cut.start[k] + (cut.end[k] - cut.start[k]) * i as f64 / 36.
                });
                stamp(p, 2, AQUA);
            }
        }
        d
    })
}

impl Radar {
    fn project(&self, [x, z]: [f64; 2], edge: bool) -> Option<(i32, i32)> {
        let (sin, cos) = self.yaw.sin_cos();
        let (a, b) = ((x - self.pos[0]) / UNIT, (z - self.pos[1]) / UNIT);
        let len = a.hypot(b);
        let scale = ((R - 12) as f64 / len).min(1.);
        if scale < 1. && !edge {
            return None;
        }
        Some((
            R + ((-a * cos + b * sin) * scale).round() as i32,
            R - ((a * sin + b * cos) * scale).round() as i32,
        ))
    }
    fn draw(&self, d: &mut [u8]) {
        let base = geography();
        let (sin, cos) = self.yaw.sin_cos();
        let (x, z) = (
            self.pos[0] / UNIT + f64::from(SIDE / 2),
            self.pos[1] / UNIT + f64::from(SIDE / 2),
        );
        for j in -R..R {
            for i in -R..R {
                let rr = i * i + j * j;
                if rr >= R * R {
                    continue;
                }
                let u = (x - cos * i as f64 - sin * j as f64).round() as i32;
                let v = (z + sin * i as f64 - cos * j as f64).round() as i32;
                let c = if rr > (R - 2).pow(2) {
                    INK
                } else if rr > (R - 5).pow(2) {
                    WHITE
                } else if (0..SIDE).contains(&u) && (0..SIDE).contains(&v) {
                    let k = ((v * SIDE + u) * 4) as usize;
                    base[k..k + 4].try_into().unwrap()
                } else {
                    SEA
                };
                put(d, N, R + i, R + j, c);
            }
        }
        for l in &cc::city().landmarks {
            let Some((x, y)) = self.project(l.at, false) else {
                continue;
            };
            // Upright silhouettes for the landmarks even when the streets rotate.
            let rows = match l.kind {
                Kind::Lighthouse => [4, 14, 10, 14, 4, 14, 31],
                Kind::Clocktower => [4, 14, 31, 21, 19, 31, 14],
                Kind::Market => [14, 31, 31, 21, 17, 17, 31],
                Kind::Windmill => [17, 10, 4, 10, 17, 14, 31],
                Kind::Fountain => [4, 21, 14, 4, 31, 14, 4],
                Kind::Keep => [21, 31, 31, 27, 17, 17, 31],
                Kind::Station => [14, 31, 17, 31, 31, 10, 17],
                Kind::Stadium => [0, 14, 17, 17, 31, 14, 0],
                Kind::Pier => [4, 14, 4, 21, 21, 14, 4],
                Kind::Chomp => [14, 31, 23, 28, 16, 31, 14],
                Kind::Observatory => [1, 2, 12, 14, 31, 17, 31],
            };
            disk(d, N, x, y, 10, INK);
            for (j, bits) in rows.into_iter().enumerate() {
                for i in 0..5 {
                    if bits & (1 << i) != 0 {
                        for a in 0..2 {
                            for b in 0..2 {
                                put(d, N, x + 2 * i - 5 + a, y + j as i32 * 2 - 7 + b, WHITE);
                            }
                        }
                    }
                }
            }
        }
        for &p in &self.events {
            let (x, y) = self.project(p, true).unwrap();
            for j in -9i32..=9 {
                for i in -9i32..=9 {
                    let radius = i.abs() + j.abs();
                    if radius <= 9 {
                        put(d, N, x + i, y + j, if radius > 7 { INK } else { AQUA });
                    }
                }
            }
        }
        for &p in &self.fares {
            let (x, y) = self.project(p, true).unwrap();
            disk(d, N, x, y, 9, INK);
            disk(d, N, x, y, 6, [255, 192, 12, 255]);
            disk(d, N, x - 1, y - 1, 2, WHITE);
        }
        if let Some(p) = self.focus {
            let (x, y) = self.project(p, true).unwrap();
            disk(d, N, x, y, 12, WHITE);
            disk(d, N, x, y, 9, INK);
            disk(d, N, x, y, 6, [255, 192, 12, 255]);
        }
        if let Some(p) = self.goal {
            let (x, y) = self.project(p, true).unwrap();
            disk(d, N, x, y, 12, [69, 255, 115, 255]);
            for j in 0..12 {
                for i in 0..16 {
                    put(
                        d,
                        N,
                        x - 8 + i,
                        y - 6 + j,
                        if (j / 4 + i / 4) % 2 == 0 { INK } else { WHITE },
                    );
                }
            }
        }
        for (size, c) in [(14i32, INK), (10, WHITE), (7, [255, 68, 66, 255])] {
            for j in -size..size {
                for i in -size..=size {
                    if i.abs() * 2 <= j + size && j < size / 2 + i.abs() / 2 {
                        put(d, N, R + i, R + j, c);
                    }
                }
            }
        }
    }
}

fn texture() -> Image {
    Image::new_fill(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Rgba8UnormSrgb,
        default(),
    )
}

pub(super) fn update(
    bridge: Res<CourierBridge>,
    mut images: ResMut<Assets<Image>>,
    mut map: Query<(&ImageNode, &mut Visibility), With<Map>>,
    mut label: Query<&mut Text, With<Neighborhood>>,
    mut next: Local<f64>,
    time: Res<Time>,
) {
    let Ok((node, mut visible)) = map.single_mut() else {
        return;
    };
    let Some(radar) = &bridge.radar else {
        *visible = Visibility::Hidden;
        return;
    };
    if *visible != Visibility::Hidden && time.elapsed_secs_f64() < *next {
        return;
    }
    *next = time.elapsed_secs_f64() + 1. / 32.;
    *visible = Visibility::Inherited;
    if let Ok(mut t) = label.single_mut() {
        set_text(&mut t, radar.district);
    }
    if let Some(mut img) = images.get_mut(&node.image) {
        if let Some(d) = img.data.as_mut() {
            radar.draw(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_has_a_private_full_size_texture() {
        let mut image = texture();
        let data = image.data.as_mut().unwrap();
        assert_eq!(data.len(), (N * N * 4) as usize);
        Radar::default().draw(data);
        assert_eq!(data[3], 0);
        assert_eq!(data[((R * N + R) * 4 + 3) as usize], 255);
    }
    #[test]
    fn forward_stays_up_and_distant_fares_hug_the_rim() {
        for a in 0..12 {
            let radar = Radar {
                yaw: a as f64 * std::f64::consts::TAU / 12.,
                ..default()
            };
            let (s, c) = radar.yaw.sin_cos();
            assert_eq!(
                radar.project([800. * s, 800. * c], false),
                Some((R, R - 10))
            );
            assert_eq!(
                radar.project([-30000. * c, 30000. * s], true),
                Some((R * 2 - 12, R))
            );
        }
    }
}
