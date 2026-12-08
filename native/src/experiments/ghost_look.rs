//! A see-through look for ghost bodies (Summit Race's best-run ghost): once a crowd body's scene has spawned and been
//! tinted, every material under it is swapped for a translucent copy that casts no shadow.
use super::crowd::NeedsTint;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::HashMap;

/// Put on a body's root: its materials become translucent with this opacity.
#[derive(Component, Clone, Copy)]
pub struct Ghostly(pub f32);

/// Done (the body's materials are already swapped).
#[derive(Component)]
pub struct Ghosted;

/// The translucent copy of a material.
pub fn ghost_material(base: &StandardMaterial, alpha: f32) -> StandardMaterial {
    let mut m = base.clone();
    m.base_color = m.base_color.with_alpha(alpha);
    m.alpha_mode = AlphaMode::Blend;
    m.emissive = LinearRgba::rgb(0.08, 0.12, 0.2);
    m
}

#[allow(clippy::type_complexity)]
pub fn ghostify(
    mut commands: Commands,
    roots: Query<(Entity, &Ghostly), (Without<NeedsTint>, Without<Ghosted>)>,
    children: Query<&Children>,
    mut parts: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: Local<HashMap<(AssetId<StandardMaterial>, u32), Handle<StandardMaterial>>>,
) {
    for (root, ghost) in &roots {
        let mut found = false;
        for child in children.iter_descendants(root) {
            let Ok(mut handle) = parts.get_mut(child) else { continue };
            found = true;
            let key = (handle.0.id(), (ghost.0 * 1000.0) as u32);
            let copy = match cache.get(&key) {
                Some(h) => h.clone(),
                None => {
                    let m = ghost_material(&materials.get(&handle.0).cloned().unwrap_or_default(), ghost.0);
                    let h = materials.add(m);
                    cache.insert(key, h.clone());
                    h
                }
            };
            handle.0 = copy;
            commands.entity(child).insert(NotShadowCaster);
        }
        if found {
            commands.entity(root).insert(Ghosted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_is_see_through_and_keeps_the_colour() {
        let base = StandardMaterial { base_color: Color::srgb(1.0, 0.0, 0.0), ..default() };
        let g = ghost_material(&base, 0.4);
        assert_eq!(g.alpha_mode, AlphaMode::Blend);
        assert!((g.base_color.alpha() - 0.4).abs() < 1e-6);
        assert_eq!(g.base_color.to_srgba().red, 1.0);
    }
}
