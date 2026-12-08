//! Star Swarm: the hero's cyan outline (`fx::outline`), so the player stays easy to find in a crowd of foes and effects.
//! Every mesh under the hero's root (Mario or the picked character) gets an outline hull as a child, skinned like it; the
//! hulls go when the mode is left.
use crate::characters::CharacterRoot;
use crate::fx::outline::OutlineMat;
use crate::render::mario_view::MarioRoot;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;

/// An outline hull (a child of the mesh it outlines).
#[derive(Component)]
pub struct HeroHull;

/// The hero's outline colour and width (px).
const CYAN: Color = Color::srgb(0.35, 0.95, 1.0);
const WIDTH_PX: f32 = 3.0;

#[allow(clippy::type_complexity)]
pub fn outline(
    mut commands: Commands,
    mut mats: ResMut<Assets<OutlineMat>>,
    mut mat: Local<Option<Handle<OutlineMat>>>,
    roots: Query<Entity, Or<(With<MarioRoot>, With<CharacterRoot>)>>,
    children: Query<&Children>,
    meshes: Query<(&Mesh3d, Option<&SkinnedMesh>), (With<MeshMaterial3d<StandardMaterial>>, Without<HeroHull>)>,
    hulls: Query<&ChildOf, With<HeroHull>>,
) {
    let m = mat.get_or_insert_with(|| mats.add(OutlineMat::new(CYAN, WIDTH_PX))).clone();
    for root in &roots {
        for e in children.iter_descendants(root) {
            let Ok((mesh, skin)) = meshes.get(e) else { continue };
            // Already outlined: one of its children is a hull.
            if children.get(e).is_ok_and(|c| c.iter().any(|k| hulls.contains(k))) {
                continue;
            }
            let mut hull = commands.spawn((HeroHull, Mesh3d(mesh.0.clone()), MeshMaterial3d(m.clone()), Transform::default(), Visibility::Inherited, bevy::light::NotShadowCaster, ChildOf(e)));
            if let Some(s) = skin {
                hull.insert(s.clone());
            }
        }
    }
}

/// Take the hulls away once the mode is left (the hero's model stays for the other modes).
pub fn clear(mut commands: Commands, hulls: Query<Entity, With<HeroHull>>) {
    for e in &hulls {
        commands.entity(e).despawn();
    }
}
