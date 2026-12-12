//! The chase rig handles solid walls. Decorative props have no camera collision,
//! so use their actual rendered bounds after billboarding and camera shake.
use super::*;
use crate::render::course_view::StaticProp;
use bevy::camera::primitives::Aabb;
use std::collections::HashMap;

fn intersects(from: Vec3, to: Vec3, half: Vec3) -> bool {
    let (mut enter, mut exit) = (0.0f32, 1.0f32);
    for i in 0..3 {
        let d = to[i] - from[i];
        if d.abs() < 1e-6 {
            if from[i].abs() > half[i] {
                return false;
            }
            continue;
        }
        let a = (-half[i] - from[i]) / d;
        let b = (half[i] - from[i]) / d;
        enter = enter.max(a.min(b));
        exit = exit.min(a.max(b));
        if enter > exit {
            return false;
        }
    }
    true
}

pub(super) struct Fade {
    original: Handle<StandardMaterial>,
    ghost: Handle<StandardMaterial>,
    alpha: f32,
    hold: f32,
}

pub(super) fn clear_view(
    bridge: Res<LssBridge>,
    pools: Res<Pools>,
    time: Res<Time>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    props: Query<Entity, With<StaticProp>>,
    objects: Query<(Entity, &crate::render::object_view::ObjectView)>,
    sim: Res<crate::game::runner::GameSim>,
    children: Query<&Children>,
    bounds: Query<(&GlobalTransform, &Aabb)>,
    mut handles: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut fades: Local<HashMap<Entity, Fade>>,
) {
    let dt = time.delta_secs().min(0.1);
    if bridge.active {
        if let Ok(camera) = cam.single() {
            let eye = camera.translation();
            let focus = bridge.viewer + Vec3::Y * 98. * SCALE;
            // Climbable trees are gameplay objects. Their visible crowns extend
            // far past the physical trunk, so they need the same mesh test.
            let trees = objects.iter().filter_map(|(root, view)| {
                let o = sim.mario.objects.objects.get(view.0)?;
                (o.active && o.visible && o.behavior == jumpman_sim::object::ObjectBehaviorKind::Tree).then_some(root)
            });
            let blocks = |e: Entity| {
                let Ok((tr, aabb)) = bounds.get(e) else { return false };
                let inv = tr.affine().inverse();
                let local = |p| inv.transform_point3(p) - Vec3::from(aabb.center);
                let pad = tr.scale().abs().max(Vec3::splat(0.00001)).recip() * (55. * SCALE);
                intersects(local(eye), local(focus), Vec3::from(aabb.half_extents) + pad)
            };
            let mut fade = |e: Entity| {
                if let Some(f) = fades.get_mut(&e) {
                    f.hold = 0.14;
                    return;
                }
                let Ok(mut handle) = handles.get_mut(e) else { return };
                let Some(mut m) = materials.get(&handle.0).cloned() else { return };
                // Shared originals must stay opaque on every other instance.
                m.alpha_mode = AlphaMode::Blend;
                let ghost = materials.add(m);
                let original = std::mem::replace(&mut handle.0, ghost.clone());
                fades.insert(
                    e,
                    Fade {
                        original,
                        ghost,
                        alpha: 1.,
                        hold: 0.14,
                    },
                );
            };
            for root in props.iter().chain(trees) {
                // Fade the whole prop together, including split texture panels.
                if children.iter_descendants(root).any(blocks) {
                    children.iter_descendants(root).for_each(&mut fade);
                }
            }
            // The camera can pass through a pickup on the lip of a cliff or
            // an open chest. Keep its ground ring visible for orientation.
            for (p, slot) in bridge.pickups.iter().zip(&pools.pick) {
                if p.kind == 0 || p.pos.distance_squared(eye) > (1650. * SCALE).powi(2) {
                    continue;
                }
                if let Some(body) = slot.body {
                    let lid = slot.extra.filter(|_| slot.kind == 10);
                    if blocks(body) || lid.is_some_and(blocks) {
                        fade(body);
                        if let Some(e) = lid {
                            fade(e);
                        }
                    }
                }
            }
            if let Some((_, beacon)) = pools.beacon {
                if blocks(beacon) {
                    fade(beacon);
                }
            }
        }
    }
    fades.retain(|e, f| {
        let Ok(mut h) = handles.get_mut(*e) else { return false };
        if h.0 != f.ghost {
            return false;
        }
        let obscured = f.hold > 0.;
        f.hold -= dt;
        f.alpha = if obscured {
            (f.alpha - dt * 14.).max(0.105)
        } else {
            (f.alpha + dt * 4.).min(1.)
        };
        if !bridge.active || f.alpha >= 1. && !obscured {
            h.0 = f.original.clone();
            return false;
        }
        if materials.get(&f.ghost).is_some_and(|m| m.base_color.alpha() != f.alpha) {
            if let Some(mut m) = materials.get_mut(&f.ghost) {
                m.base_color.set_alpha(f.alpha);
            }
        }
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_props_between_the_subject_and_eye_fade() {
        let half = Vec3::new(1., 2., 0.05);
        assert!(intersects(Vec3::Z, -Vec3::Z, half));
        assert!(intersects(Vec3::ZERO, Vec3::Z, half));
        assert!(!intersects(Vec3::Z, Vec3::Z * 4., half));
        assert!(!intersects(Vec3::new(1.1, 0., 1.), Vec3::new(1.1, 0., -1.), half));
    }
}
