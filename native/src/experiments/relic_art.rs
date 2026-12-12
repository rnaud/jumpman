//! One mesh per pickup, with matching orthographic portraits in the pack.
use super::pickup_model::Model;
use super::relic_loot::{Slot, RARITIES};
use bevy::math::{vec2, vec3};
use bevy::prelude::*;
const GOLD: u32 = 0xffb02a;
const LIGHT: u32 = 0xffed98;
const INK: u32 = 0x252047;
const ICE: u32 = 0xcbf4ff;
const WHITE: u32 = 0xffffff;
const RED: u32 = 0xf52e58;

pub fn gear(slot: Slot, tier: usize) -> Model {
    let [r, g, b] = RARITIES[tier].color();
    let dye = u32::from_be_bytes([0, r, g, b]);
    let mut m = Model::default();
    match slot {
        Slot::Weapon => {
            m.block(INK, vec3(0., -28., 0.), vec3(12., 31., 12.), 0.);
            m.oval(GOLD, vec3(0., -44., 0.), vec3(9., 7., 9.), 0.);
            m.lens(
                ICE,
                Vec3::ZERO,
                &[
                    vec2(0., 53.),
                    vec2(-13., 27.),
                    vec2(-10., -14.),
                    vec2(10., -14.),
                    vec2(13., 27.),
                ],
                8.,
            );
            m.block(dye, vec3(0., 10., 0.), vec3(6., 44., 17.), 0.);
            m.block(GOLD, vec3(0., -13., 0.), vec3(61., 10., 16.), 0.);
            for s in [-1., 1.] {
                m.block(
                    LIGHT,
                    vec3(30. * s, -9., 0.),
                    vec3(12., 17., 13.),
                    -s * 0.47,
                );
                m.oval(INK, vec3(0., -13., 10. * s), vec3(13., 13., 6.), 0.);
                m.star(dye, vec3(0., -13., 16. * s), 11., 5, 3.);
            }
        }
        Slot::Armor => {
            m.lathe(
                INK,
                &[
                    (-38., 0.),
                    (-37., 28.),
                    (-5., 32.),
                    (24., 37.),
                    (35., 18.),
                    (35., 0.),
                ],
            );
            m.lathe(dye, &[(-30., 29.), (-18., 33.), (14., 39.), (26., 33.)]);
            m.lathe(GOLD, &[(-38., 29.), (-30., 31.), (-28., 29.)]);
            m.lathe(LIGHT, &[(25., 36.), (34., 24.), (34., 17.)]);
            for s in [-1., 1.] {
                m.oval(GOLD, vec3(36. * s, 17., 0.), vec3(17., 14., 24.), -0.4 * s);
                m.star(LIGHT, vec3(0., 1., 37. * s), 18., 4, 6.);
            }
        }
        Slot::Boots => {
            for s in [-1., 1.] {
                let x = s * 22.;
                m.block(INK, vec3(x, -30., 11.), vec3(36., 11., 58.), 0.);
                m.block(dye, vec3(x, 1., -5.), vec3(30., 57., 29.), 0.);
                m.oval(dye, vec3(x, -17., 17.), vec3(18., 16., 26.), 0.);
                m.block(GOLD, vec3(x, 25., -5.), vec3(36., 14., 36.), 0.);
                m.block(INK, vec3(x, 2., -5.), vec3(33., 8., 32.), 0.);
                m.block(LIGHT, vec3(x, 3., 12.), vec3(15., 13., 6.), 0.);
            }
        }
        Slot::Charm => {
            for i in 0..14 {
                let (x, y) = (i as f32 * std::f32::consts::TAU / 14.).sin_cos();
                m.oval(GOLD, vec3(x * 29., y * 26. + 19., 0.), Vec3::splat(6.), 0.);
            }
            m.star(GOLD, vec3(0., -13., 5.), 39., 5, 12.);
            m.oval(dye, vec3(0., -12., 6.), vec3(15., 17., 17.), 0.);
            m.oval(WHITE, vec3(-5., -6., 20.), Vec3::splat(4.), 0.);
        }
    }
    m
}
pub fn bottle() -> Model {
    let mut m = Model::default();
    m.oval(RED, vec3(0., -12., 0.), vec3(32., 30., 32.), 0.);
    m.lathe(
        ICE,
        &[(9., 24.), (20., 14.), (25., 18.), (30., 17.), (30., 0.)],
    );
    m.lathe(0xb97138, &[(30., 11.), (42., 14.), (42., 0.)]);
    m.oval(WHITE, vec3(-18., 3., 18.), vec3(5., 8., 5.), -0.55);
    for s in [-1., 1.] {
        m.cross(vec3(0., -12., s * 32.), 14.);
    }
    m
}

pub fn urn(sun: bool) -> Model {
    let mut m = Model::default();
    let paint = if sun { 0xdc5623 } else { 0x3259ce };
    m.lathe(
        paint,
        &[
            (0., 40.),
            (28., 57.),
            (72., 62.),
            (98., 40.),
            (109., 32.),
            (127., 41.),
        ],
    );
    for (h, r) in [(0., 47.), (23., 58.), (90., 51.), (118., 43.)] {
        m.lathe(
            if sun { GOLD } else { ICE },
            &[(h, r), (h + 9., r + 2.), (h + 9., r - 9.)],
        );
    }
    m.lathe(INK, &[(124., 0.), (124., 40.)]);
    for s in [-1., 1.] {
        let p = vec3(0., 58., s * 61.);
        if sun {
            m.star(LIGHT, p, 31., 8, 4.);
            m.oval(GOLD, p, vec3(17., 17., 9.), 0.);
        } else {
            m.oval(ICE, p, vec3(22., 24., 6.), 0.);
            m.oval(paint, p + vec3(10., 6., s * 4.), vec3(18., 18., 6.), 0.);
        }
    }
    m
}

pub fn plate() -> Model {
    let mut m = Model::default();
    m.lathe(INK, &[(1., 138.), (9., 125.), (9., 0.)]);
    m.lathe(RED, &[(9., 124.), (11., 124.), (11., 106.)]);
    for i in 0..3 {
        let a = i as f32 * std::f32::consts::TAU / 3.;
        m.box_rotated(
            LIGHT,
            vec3(50. * a.sin(), 12., 50. * a.cos()),
            vec3(82., 5., 11.),
            Quat::from_rotation_y(a),
        );
    }
    m.oval(RED, vec3(0., 12., 0.), vec3(16., 7., 16.), 0.);
    m
}

pub fn halo() -> Model {
    let mut m = Model::default();
    for i in 0..6 {
        let a = i as f32 * std::f32::consts::TAU / 6.;
        m.star(
            if i % 2 == 0 { LIGHT } else { GOLD },
            vec3(a.sin() * 79., i as f32 * 16., a.cos() * 79.),
            13.,
            4,
            5.,
        );
    }
    m
}

pub fn warning() -> Model {
    let mut m = Model::default();
    m.block(RED, vec3(0., 15., 0.), vec3(29., 58., 25.), 0.);
    m.oval(LIGHT, vec3(0., -32., 0.), Vec3::splat(15.), 0.);
    m.block(WHITE, vec3(-4., 19., 12.), vec3(9., 43., 4.), 0.);
    m
}

#[test]
fn portraits_are_distinct_and_models_clear_the_ground() {
    let mut seen = std::collections::HashSet::new();
    for i in 0..5 {
        for slot in [Slot::Weapon, Slot::Armor, Slot::Boots, Slot::Charm] {
            let m = gear(slot, i);
            assert!(m.bounds().0.y >= -55.);
            assert!(seen.insert(m.pixels()));
        }
    }
}

/// A floating crystal with eyes on the facets. The largest pupil points along the committed shot.
pub fn prism() -> Model {
    let mut m = Model::default();
    m.lathe(
        INK,
        &[
            (-159., 0.),
            (-97., 113.),
            (0., 151.),
            (86., 127.),
            (145., 58.),
            (166., 0.),
        ],
    );
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.;
        let q = Quat::from_rotation_y(a);
        let col = if i % 2 == 0 { 0x7049fa } else { 0xb349fe };
        m.box_rotated(
            col,
            q * vec3(0., 40., 123.),
            vec3(99., 99., 28.),
            q * Quat::from_rotation_z(0.785),
        );
        m.box_rotated(
            0x31e6fc,
            q * vec3(0., -74., 119.),
            vec3(58., 58., 18.),
            q * Quat::from_rotation_z(0.785),
        );
        m.oval(LIGHT, q * vec3(0., 99., 96.), Vec3::splat(14.), 0.);
    }
    m.lathe(GOLD, &[(94., 117.), (110., 110.), (113., 80.)]);
    m.lathe(0x3cefff, &[(107., 77.), (168., 65.), (215., 0.)]);
    m.oval(GOLD, vec3(0., 12., 133.), vec3(115., 105., 45.), 0.);
    m.oval(WHITE, vec3(0., 17., 149.), vec3(106., 96., 55.), 0.);
    m.oval(0x18c8da, vec3(0., 27., 190.), vec3(65., 71., 36.), 0.);
    m.oval(INK, vec3(0., 30., 215.), vec3(31., 59., 20.), 0.);
    m.oval(WHITE, vec3(-14., 60., 231.), Vec3::splat(14.), 0.);
    m
}
