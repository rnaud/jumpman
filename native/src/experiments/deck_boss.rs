//! Original airborne bosses. Each wing rotates about its shoulder, separate from the body lunge.
use super::{Counter, DeckGame, EnemyKind, FoeBody, XpEntity};
use crate::shell::theme::hex;
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Component)]
pub(super) struct Wing {
    foe: usize,
    side: f32,
    bee: bool,
}

pub(super) fn flap(game: Res<DeckGame>, mut wings: Query<(&Wing, &mut Transform)>) {
    for (wing, mut transform) in &mut wings {
        let counter = game.disp.foes.get(wing.foe).and_then(|f| f.intent.counter);
        let (speed, rest, reach) = if wing.bee { (22., 0.48, 0.35) } else { (5., -0.13, 0.56) };
        let angle = match counter {
            Some(Counter::Stunned) => -0.96,
            _ => rest + (game.t as f32 * speed).sin() * reach + if counter.is_some() { 0.23 } else { 0. },
        };
        transform.rotation = Quat::from_rotation_z(wing.side * angle);
    }
}

pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    kind: EnemyKind,
    foe: usize,
) -> Entity {
    let bee = kind == EnemyKind::HoneyQueen;
    let ball = meshes.add(Sphere::new(1.).mesh().ico(2).unwrap());
    let tip = meshes.add(Cone::new(1., 2.).mesh().resolution(8));
    let mut paints = HashMap::new();
    let mut part = |p: &mut ChildSpawnerCommands, shape: &Handle<Mesh>, rgb, pos: [f32; 3], size: [f32; 3], tilt| {
        let paint = paints.entry(rgb).or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: hex(rgb),
                emissive: LinearRgba::from(hex(rgb)) * 0.22,
                ..default()
            })
        });
        let transform = Transform::from_translation(pos.into())
            .with_scale(size.into())
            .with_rotation(Quat::from_rotation_z(tilt));
        p.spawn((Mesh3d(shape.clone()), MeshMaterial3d(paint.clone()), transform));
    };
    let ink = 0x211631;
    let gold = 0xffae12;
    let blue = 0x423591;
    let white = 0xfff6d7;
    let mut body = commands.spawn((XpEntity, FoeBody(foe), Transform::default(), Visibility::Hidden));
    body.with_children(|p| {
        if bee {
            part(p, &ball, ink, [0., 0.92, -0.1], [0.91, 0.88, 0.83], 0.);
            part(p, &ball, gold, [0., 0.75, -0.1], [0.96, 0.36, 0.87], 0.);
            part(p, &ball, 0xffc527, [0., 1.8, 0.14], [1.05, 0.86, 0.9], 0.);
            part(p, &ball, 0xc0435d, [0., 2.55, 0.1], [0.57, 0.17, 0.52], 0.);
            for x in [-0.38, 0., 0.38] {
                part(p, &tip, gold, [x, 2.78, 0.15], [0.26, 0.25, 0.29], -x);
                part(p, &ball, 0xffed72, [1.22 * x, 3., 0.15], [0.09; 3], 0.);
            }
            part(p, &ball, 0xef235b, [0., 2.66, 0.58], [0.13, 0.17, 0.12], 0.);
            part(p, &ball, ink, [0., 1.49, 1.], [0.13, 0.08, 0.05], 0.);
        } else {
            part(p, &ball, blue, [0., 1.22, 0.], [1.12, 1.16, 0.83], 0.);
            part(p, &ball, 0xabeaff, [0., 1.03, 0.35], [0.81, 0.88, 0.58], 0.);
            part(p, &ball, blue, [0., 1.96, 0.], [1.22, 0.9, 0.92], 0.);
            part(p, &tip, gold, [0., 1.61, 1.04], [0.19, 0.27, 0.19], std::f32::consts::PI);
        }
        for side in [-1., 1.] {
            let x = |v: f32| side * v;
            if bee {
                part(p, &ball, ink, [x(0.81), 1.08, 0.5], [0.21, 0.35, 0.24], x(0.38));
                part(p, &ball, 0xff6254, [x(0.57), 1.59, 0.87], [0.17, 0.08, 0.07], 0.);
            } else {
                part(p, &tip, blue, [x(0.88), 2.63, 0.], [0.43, 0.53, 0.35], x(-0.58));
                part(p, &ball, gold, [x(0.48), 0.22, 0.26], [0.32, 0.19, 0.35], 0.);
                part(p, &ball, white, [x(0.47), 1.94, 0.69], [0.61, 0.58, 0.35], 0.);
                part(p, &ball, 0x32cdff, [x(0.54), 2.38, 0.91], [0.68, 0.14, 0.16], x(0.42));
            }
            let eye = x(if bee { 0.39 } else { 0.47 });
            part(p, &ball, if bee { white } else { gold }, [eye, 1.95, 0.98], [0.29, 0.35, 0.15], 0.);
            part(p, &ball, ink, [eye, 1.94, 1.1], [0.17, 0.24, 0.1], 0.);
            part(p, &ball, 0xffffff, [eye - 0.05, 2.04, 1.2], [0.066; 3], 0.);
            p.spawn((Wing { foe, side, bee }, Transform::from_xyz(x(0.73), 1.53, -0.35), Visibility::Inherited))
                .with_children(|wing| {
                    if bee {
                        part(wing, &ball, 0xd7ffff, [x(0.7), 0.15, 0.], [0.93, 0.42, 0.15], x(0.25));
                        part(wing, &ball, 0x89cfed, [x(0.55), -0.26, 0.], [0.7, 0.29, 0.14], x(-0.28));
                    } else {
                        for (i, col) in [0x55dfff, 0x5970db, blue].into_iter().enumerate() {
                            let j = i as f32;
                            part(
                                wing,
                                &ball,
                                col,
                                [x(0.84 - j * 0.16), 0.23 - j * 0.32, j * 0.08],
                                [1.02 - j * 0.12, 0.27, 0.23],
                                x(0.22 - j * 0.18),
                            );
                        }
                    }
                });
        }
    });
    body.id()
}
