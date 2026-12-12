//! Card Run set dressing. The fighting line, collision and camera are shared across arenas.
//! Build just the current backdrop, behind even the rear reinforcement slot (z = -2.6).
use super::{at, on_floor, stage, to_bevy, Arena, DeckGame, Screen, XpEntity};
use crate::shell::theme::hex;
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Component)]
pub(super) struct Backdrop(Arena);

#[derive(Component)]
pub(super) struct Mote {
    origin: Vec3,
    speed: f32,
}

pub(super) fn scenery(
    g: Res<DeckGame>,
    mut commands: Commands,
    existing: Query<(Entity, &Backdrop)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let wanted = g.run.pos.filter(|_| g.run.screen == Screen::Combat).map(|id| g.run.arena(id));
    for (e, old) in &existing {
        if Some(old.0) == wanted {
            return;
        }
        commands.entity(e).despawn();
    }
    let Some(arena) = wanted else { return };
    let center = stage();
    let foot = |x: f32, z: f32| to_bevy(on_floor(at(center, x as f64 * 100., 0., z as f64 * 100.))) - to_bevy(center);
    let cube = meshes.add(Cuboid::default());
    let ball = meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap());
    let comb = meshes.add(Cylinder::new(1., 1.).mesh().resolution(6));
    let cone = meshes.add(Cone::new(0.5, 1.).mesh().resolution(8));
    // Keep the course's actual footing. Drape snow, ice or a runner across it in short
    // sections so changes in slope near the edges don't clip through a single large quad.
    let floor = match arena {
        Arena::Hive => Some(0xd67527),
        Arena::Tempest => Some(0x6465af),
        Arena::Pines => Some(0xe0faff),
        Arena::Crystal => Some(0x9ce6ff),
        Arena::Foundry => Some(0xab2542),
        Arena::Citadel => Some(0x667cda),
        _ => None,
    };
    let tile = meshes.add(Plane3d::default().mesh().size(6.02, 6.02));
    let mut paints = HashMap::new();
    let mut paint = |rgb, lit| {
        paints
            .entry((rgb, lit))
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: hex(rgb),
                    // Opaque emissive solids keep their shape in the retro effects pass.
                    emissive: LinearRgba::from(hex(rgb)) * if lit { 1.0 } else { 0.12 },
                    perceptual_roughness: 0.9,
                    ..default()
                })
            })
            .clone()
    };
    let (glow, speed) = match arena {
        Arena::Hive => (0xffdb58, 0.65),
        Arena::Tempest => (0x7becff, -2.4),
        Arena::Garden => (0xffd6e4, -0.55),
        Arena::Festival => (0xffed78, 0.38),
        Arena::Pines => (0xffffff, -0.78),
        Arena::Crystal => (0x88ffff, 0.52),
        Arena::Foundry => (0xff9a36, 1.1),
        Arena::Citadel => (0xbefaff, -0.85),
    };
    commands
        .spawn((
            XpEntity,
            Backdrop(arena),
            Transform::from_translation(to_bevy(center)),
            Visibility::Inherited,
        ))
        .with_children(|p| {
            if let Some(color) = floor {
                let material = paint(color, false);
                for i in -2..=2 {
                    for j in -1..=1 {
                        p.spawn((
                            Mesh3d(tile.clone()),
                            MeshMaterial3d(material.clone()),
                            Transform::from_translation(foot(i as f32 * 6., j as f32 * 6.)),
                            crate::render::drape::Drape::new(0.026),
                        ));
                    }
                }
            }
            let mut piece = |shape: &Handle<Mesh>, pos: Vec3, dims: Vec3, angle: f32, rgb: u32| {
                p.spawn((
                    Mesh3d(shape.clone()),
                    MeshMaterial3d(paint(rgb, rgb == glow || (arena == Arena::Festival && shape == &ball))),
                    Transform::from_translation(pos)
                        .with_scale(dims)
                        .with_rotation(Quat::from_rotation_z(angle) * if shape == &comb {
                            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)
                        } else { Quat::IDENTITY }),
                ));
            };
            match arena {
                Arena::Hive => {
                    piece(&cube, foot(0., -8.) + Vec3::Y * 2., Vec3::new(34., 9., 0.6), 0., 0x923926);
                    for i in -7i32..=7 {
                        let base = foot(i as f32 * 2.08, -7.);
                        for j in 0..(2 + (i * i % 3)) {
                            let cell = base + Vec3::new(0., 0.35 + j as f32 * 2.4 + (i.abs() % 2) as f32 * 1.2, 0.);
                            let honey = if (i + j) % 4 == 0 { glow } else { 0x923926 };
                            piece(&comb, cell, Vec3::new(1.37, 0.8, 1.37), 0., 0xf3962c);
                            piece(&comb, cell + Vec3::Z * 0.4, Vec3::new(1.13, 0.1, 1.13), 0., honey);
                        }
                    }
                }
                Arena::Tempest => {
                    piece(&cube, foot(0., -12.) + Vec3::Y * 3., Vec3::new(40., 12., 0.4), 0., 0x6259aa);
                    for i in -4..=4 {
                        let base = foot(i as f32 * 3.9, -8.);
                        piece(&cone, base + Vec3::new(1.8, 0., -2.1), Vec3::new(10., 8., 4.), 0., 0x35316c);
                        let h = 4.05 + (i as f32 * 3.4).sin();
                        for (dx, y, col) in [(-1.2, 0., 0x47438f), (0., 0.6, 0x393675), (1., -0.1, 0x6259aa)] {
                            piece(&ball, base + Vec3::new(dx, h + y, 0.), Vec3::new(3.9, 2.4, 3.), 0., col);
                        }
                        if i % 2 == 0 {
                            for (x, y, a) in [(0., 1.45, -0.45), (-0.16, 2.25, 0.1), (-0.35, 3.1, -0.55)] {
                                piece(&cube, base + Vec3::new(x, h-y, 0.), Vec3::new(if a > 0. { 1.1 } else { 0.25 }, if a > 0. { 0.22 } else { 2. }, 0.24), a, glow);
                            }
                        }
                        piece(&cone, base, Vec3::new(6., 4.5, 4.), 0., 0x393675);
                    }
                }
                Arena::Garden => {
                    // Mounds of flowers in front of pink, rounded tree crowns.
                    for i in -3..=3 {
                        let base = foot(i as f32 * 4.6, -7.5);
                        piece(&cube, base + Vec3::Y, Vec3::new(0.45, 3.3, 0.5), 0., 0x784129);
                        for (dx, h, pink) in [(-0.96, 2.35, 0xe25289), (0.85, 2.6, 0xfa79a2), (0., 3.5, 0xffadbd)] {
                            piece(&ball, base + Vec3::new(dx, h, 0.), Vec3::new(2.9, 2.6, 2.9), 0., pink);
                        }
                    }
                    for i in -8i32..=8 {
                        let base = foot(i as f32 * 1.65, -4.6 - (i as f32).sin() * 0.5);
                        piece(&ball, base, Vec3::new(2.3, 1.55, 1.65), 0., if i % 2 == 0 { 0x4bb750 } else { 0x239654 });
                        for (j, color) in [0xff609e, 0xffdb36, 0xfff8cd].into_iter().enumerate() {
                            let a = (i * 3 + j as i32) as f32;
                            let pos = base + Vec3::new(j as f32 * 0.51 - 0.51, 0.46 + 0.16 * a.cos(), 0.57);
                            piece(&ball, pos, Vec3::splat(0.38), 0., color);
                            piece(&ball, pos + Vec3::Z * 0.17, Vec3::splat(0.17), 0., 0xffaa24);
                        }
                    }
                }
                Arena::Festival => {
                    // Lanterns hung in scallops with gold caps and tassels.
                    for i in -2..=2 {
                        let x = i as f32 * 6.4;
                        let base = foot(x, -5.8);
                        piece(&cube, base + Vec3::Y * 1.8, Vec3::new(0.22, 4.8, 0.22), 0., 0x8a3a24);
                        piece(&ball, base + Vec3::Y * 4.24, Vec3::splat(0.49), 0., 0xffce41);
                        if i == 2 {
                            continue;
                        }
                        let end = foot(x + 6.4, -5.8);
                        let cord = |t: f32| base.lerp(end, t) + Vec3::Y * (3.88 - 4.5 * t * (1. - t));
                        for j in 0..6 {
                            let a = cord(j as f32 / 6.);
                            let b = cord((j + 1) as f32 / 6.);
                            let d = b - a;
                            piece(&cube, (a + b) * 0.5, Vec3::new(d.length() + 0.02, 0.055, 0.055), d.y.atan2(d.x), 0x573339);
                            if j == 0 {
                                continue;
                            }
                            let col = [0xff455a, 0xffb72f, 0x22c7c7][j % 3];
                            piece(&cube, a - Vec3::Y * 0.65, Vec3::new(0.09, 1.3, 0.09), 0., 0xffbf34);
                            piece(&cube, a - Vec3::Y * 0.59, Vec3::new(0.38, 0.93, 0.38), 0., 0x742c26);
                            piece(&ball, a - Vec3::Y * 0.59, Vec3::new(0.8, 0.9, 0.8), 0., col);
                            piece(&ball, a + Vec3::new(0., -0.54, 0.41), Vec3::new(0.24, 0.39, 0.13), 0., glow);
                        }
                    }
                }
                Arena::Pines | Arena::Crystal => {
                    for i in -7i32..=7 {
                        let base = foot(i as f32 * 2.25, -6.2 + (i as f32 * 4.).cos());
                        let k = 1. + 0.32 * (i as f32 * 2.6).cos();
                        if arena == Arena::Pines {
                            piece(&cube, base + Vec3::Y * 0.6, Vec3::new(0.4, 1.6, 0.4), 0., 0x523852);
                            for j in 0..3 {
                                let y = (1.45 + j as f32 * 0.94) * k;
                                let size = Vec3::new(3.3 - j as f32 * 0.66, 2.9, 3.1 - j as f32 * 0.65) * k;
                                piece(&cone, base + Vec3::Y * y, size, 0., 0x105367);
                                piece(&cone, base + Vec3::Y * (y + 0.47 * k), size * 0.91, 0., 0xc7ecff);
                            }
                        } else {
                            for (lean, h, color) in [(-0.48, 2.6, 0x5378ff), (0.32, 3.1, 0x8448cc), (0., 4.1, 0x37cbee)] {
                                let axis = Vec3::new(-f32::sin(lean), lean.cos(), 0.);
                                let root = base + Vec3::Z * (h - 3.);
                                piece(&cube, root + axis * (h * k * 0.35), Vec3::new(0.71, h * k, 0.7), lean, color);
                                piece(&cone, root + axis * (h * k * 0.85 + 0.47), Vec3::new(1., 1., 1.), lean, glow);
                            }
                        }
                        piece(&ball, base + Vec3::Z * 1.5, Vec3::new(4., 1.52, 3.2), 0., 0xb8dcff);
                    }
                }
                Arena::Foundry | Arena::Citadel => {
                    let ice = arena == Arena::Citadel;
                    let stone = if ice { 0x485aa7 } else { 0x583646 };
                    let trim = if ice { 0xaedaff } else { 0xef8723 };
                    for i in -4..=4 {
                        let base = foot(i as f32 * 3.6, -5.5);
                        piece(&cube, base, Vec3::new(3.62, 2.5, 1.), 0., stone);
                        for x in [-1.15, 1.15] {
                            piece(&cube, base + Vec3::new(x, 1.4, 0.), Vec3::new(0.55, 0.65, 1.), 0., stone);
                        }
                        piece(&cube, base + Vec3::Y, Vec3::new(1.3, 4.0, 1.6), 0., stone);
                        for y in [0.45, 2.35, 2.96] {
                            piece(&cube, base + Vec3::Y * y, Vec3::new(1.56, 0.2, 1.85), 0., trim);
                        }
                        piece(&cone, base + Vec3::Y * 3.94, Vec3::new(1.15, 1.9, 1.15), 0., glow);
                        piece(&cone, base + Vec3::new(0., 3.55, 0.39), Vec3::new(0.73, 1.17, 0.73), 0., 0xfff7b0);
                    }
                }
            }
            for i in 0..32 {
                let origin = Vec3::new((i * 73 % 101) as f32 * 0.26 - 13., (i * 43 % 71) as f32 * 0.08, -3.4 - (i % 6) as f32);
                p.spawn((
                    Mote { origin, speed },
                    Mesh3d(ball.clone()),
                    MeshMaterial3d(paint(glow, true)),
                    Transform::from_translation(origin).with_scale(Vec3::splat(0.06 + 0.03 * (i % 3) as f32)),
                ));
            }
        });
}

pub(super) fn drift(g: Res<DeckGame>, mut motes: Query<(&Mote, &mut Transform)>) {
    for (m, mut tf) in &mut motes {
        let t = g.t as f32;
        tf.translation.y = (m.origin.y + m.speed * t).rem_euclid(6.);
        tf.translation.x = m.origin.x + 0.39 * (m.origin.z + t * 1.4).sin();
    }
}
