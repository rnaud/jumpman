//! District silhouettes and the temporary street fair. Static details are
//! folded into the city's normal batches. The event meshes are reused all run.
use super::*;
use cc::StreetEvent;
const MINT: [f32; 3] = [0.08, 0.99, 0.87];
const CORAL: [f32; 3] = [1., 0.18, 0.22];
const SUN: [f32; 3] = [1., 0.75, 0.12];
const INDIGO: [f32; 3] = [0.21, 0.17, 0.48];
const WHEEL: V3 = [-3800., 1530., 12600.];

// Two-sided strip on a vertical plane, for lightweight spokes, beams and arches.
fn stroke(g: &mut Geo, a: V3, b: V3, w: f64, c: [f32; 3]) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let f = w * 0.5 / dx.hypot(dy).max(1.);
    let pt = |p: V3, k: f64| [p[0] - k * dy * f, p[1] + k * dx * f, p[2]];
    g.sheet(
        Mat::Mark,
        &[pt(a, -1.), pt(a, 1.), pt(b, 1.), pt(b, -1.)],
        [0., 0., 1.],
        c,
    );
}

pub(super) fn skyline(g: &mut Geo, city: &City) {
    // Old Town's fountain: eight faceted streams that arc into the pool.
    for l in &city.landmarks {
        let [x, z] = l.at;
        let y = city.terrain.at(x, z);
        match l.kind {
            Kind::Fountain => {
                for i in 0..8 {
                    let (u, v) = (TAU * i as f64 / 8.).sin_cos();
                    for k in 0..9 {
                        let f = k as f64 / 9.;
                        let p = |t: f64, s: f64| {
                            [
                                x + u * (100. + 290. * t) + s * 14. * v,
                                y + 580. + 570. * t - 990. * t * t,
                                z + v * (100. + 290. * t) - s * 14. * u,
                            ]
                        };
                        let end = f + 1. / 9.;
                        g.sheet(
                            Mat::Mark,
                            &[p(f, -1.), p(f, 1.), p(end, 1.), p(end, -1.)],
                            [u, 0., v],
                            if k % 3 == 0 { WHITE } else { MINT },
                        );
                    }
                }
            }
            Kind::Market => {
                // A pair of orange lateen sails above the glass arcade.
                for (dz, sign) in [(-430., 1.), (430., -1.)] {
                    g.cuboid(
                        Mat::Wood,
                        [x - 25., y + 795., z + dz - 25.],
                        [x + 25., y + 2110., z + dz + 25.],
                        WHITE,
                    );
                    for (side, w, h, c) in [(sign, 660., 2040., CORAL), (-sign, 390., 1660., SUN)] {
                        g.sheet(
                            Mat::Canvas,
                            &[
                                [x + side * 37., y + 990., z + dz],
                                [x + side * w, y + 1060., z + dz],
                                [x + side * 37., y + h, z + dz],
                            ],
                            [0., 0., 1.],
                            c,
                        );
                    }
                }
            }
            Kind::Observatory => {
                // Hilltop planetarium with a golden orbit and a small moon.
                g.prism(
                    Mat::Paint,
                    None,
                    &circle(l.at, 30., 8),
                    y + 1570.,
                    y + 2170.,
                    1.,
                    INDIGO,
                );
                g.prism(
                    Mat::Paint,
                    None,
                    &circle(l.at, 320., 14),
                    y + 2090.,
                    y + 2390.,
                    0.45,
                    [0.44, 0.54, 1.],
                );
                g.cone(
                    Mat::Paint,
                    &circle(l.at, 145., 14),
                    y + 2390.,
                    [x, y + 2430., z],
                    MINT,
                );
                g.prism(
                    Mat::Paint,
                    None,
                    &circle(l.at, 130., 14),
                    y + 1780.,
                    y + 2090.,
                    320. / 130.,
                    INDIGO,
                );
                for i in 0..28 {
                    let center = |j: f64| {
                        let (s, c) = (j * TAU / 28.).sin_cos();
                        [x + c * 690., y + 2080. + c * 240. + s * 60., z + s * 450.]
                    };
                    let (a, b) = (center(i as f64), center(i as f64 + 1.));
                    g.bar(
                        Mat::Glow,
                        [a[0], a[2]],
                        [b[0], b[2]],
                        52.,
                        a[1].min(b[1]) - 22.,
                        a[1].max(b[1]) + 22.,
                        SUN,
                    );
                }
                g.prism(
                    Mat::Glow,
                    Some(Mat::Glow),
                    &circle([x + 680., z], 90., 8),
                    y + 2230.,
                    y + 2410.,
                    0.8,
                    WHITE,
                );
            }
            _ => {}
        }
    }
    // Downtown: stepped crown on its tallest tower. The crown isn't a new obstacle.
    if let Some(b) = city
        .buildings
        .iter()
        .filter(|b| b.district == District::Downtown)
        .max_by(|a, b| a.top.total_cmp(&b.top))
    {
        let r = b.obb.hu.min(b.obb.hv) * 0.84;
        for i in 0..4 {
            let bottom = b.top + i as f64 * 275.;
            let ring = circle(b.obb.c, r * (1. - i as f64 * 0.21), 8);
            g.prism(
                Mat::Glass,
                None,
                &ring,
                bottom,
                bottom + 220.,
                1.,
                [0.4, 0.75, 1.],
            );
            g.prism(
                Mat::Mark,
                Some(Mat::Paint),
                &ring,
                bottom + 220.,
                bottom + 275.,
                1.,
                MINT,
            );
        }
        let [x, z] = b.obb.c;
        g.cone(
            Mat::Paint,
            &circle([x, z], 88., 6),
            b.top + 1100.,
            [x, b.top + 1940., z],
            SUN,
        );
    }
    // Cliffside cable pylons above the eastern waterline with bright gondolas.
    for z in [-9300., -5100., -900.] {
        g.prism(
            Mat::Concrete,
            None,
            &circle([13600., z], 235., 8),
            -240.,
            2400.,
            0.45,
            WHITE,
        );
        g.cuboid(
            Mat::Paint,
            [13340., 2400., z - 90.],
            [13860., 2530., z + 90.],
            CORAL,
        );
    }
    for i in 0..2 {
        for k in 0..12 {
            let at = |s: f64| {
                [
                    13600.,
                    2500. - 1200. * s * (1. - s),
                    -9300. + i as f64 * 4200. + 4200. * s,
                ]
            };
            let a = at(k as f64 / 12.);
            let b = at((k + 1) as f64 / 12.);
            for x in [13420., 13780.] {
                g.sheet(
                    Mat::Paint,
                    &[
                        [x, a[1], a[2]],
                        [x, b[1], b[2]],
                        [x, b[1] + 24., b[2]],
                        [x, a[1] + 24., a[2]],
                    ],
                    [1., 0., 0.],
                    INDIGO,
                );
            }
            if k == 4 || k == 9 {
                let [x, y, z] = [if k == 4 { 13420. } else { 13780. }, a[1], a[2]];
                g.cuboid(
                    Mat::Paint,
                    [x - 20., y - 150., z - 20.],
                    [x + 20., y, z + 20.],
                    INDIGO,
                );
                for (lo, hi, c) in [
                    (-495., -360., CORAL),
                    (-360., -190., INDIGO),
                    (-190., -145., SUN),
                ] {
                    g.cuboid(
                        Mat::Paint,
                        [x - 156., y + lo, z - 200.],
                        [x + 156., y + hi, z + 200.],
                        c,
                    );
                }
            }
        }
    }
    // Beach: boardwalk wheel stands offshore, leaving the shoreline drivable.
    let [x, y, z] = WHEEL;
    for dz in [-205., 205.] {
        for side in [-1., 1.] {
            stroke(
                g,
                [x + side * 820., -130., z + dz],
                [x, y, z + dz],
                108.,
                CORAL,
            );
        }
    }
    g.cuboid(
        Mat::Paint,
        [x - 85., y - 85., z - 245.],
        [x + 85., y + 85., z + 245.],
        SUN,
    );
}

fn wheel() -> Mesh {
    let mut g = Geo::new();
    let at = |i: usize, r: f64, z: f64| {
        let (s, c) = (TAU * i as f64 / 24.).sin_cos();
        [r * c, r * s, z]
    };
    for i in 0..24 {
        for (r, z, c) in [(1180., 0., CORAL), (1080., -8., WHITE)] {
            stroke(&mut g, at(i, r, z), at(i + 1, r, z), 58., c);
        }
        if i % 2 == 0 {
            stroke(&mut g, [0., 0., 15.], at(i, 1160., 15.), 33., SUN);
            let [x, y, _] = at(i, 1180., 0.);
            let c = [SUN, MINT, CORAL][i / 2 % 3];
            g.prism(
                Mat::Mark,
                Some(Mat::Mark),
                &circle([x, 0.], 128., 8),
                y - 97.,
                y + 97.,
                1.,
                c,
            );
        }
    }
    merge(g).mesh()
}

pub(super) struct Fair {
    wheel: Entity,
    cones: Entity,
    floats: Vec<Entity>,
    gate: Entity,
}
impl Fair {
    pub(super) fn spawn(host: &mut Host, city: &City, traffic: &cc::Traffic) -> Self {
        let paint = host.unlit(Color::WHITE);
        let mut mesh = |m: Mesh| {
            let geo = host.meshes.add(m);
            host.spawn((
                Mesh3d(geo),
                MeshMaterial3d(paint.clone()),
                Transform::default(),
                Visibility::Hidden,
                bevy::light::NotShadowCaster,
            ))
        };
        let wheel = mesh(wheel());
        let mut g = Geo::new();
        for [x, z] in cc::SLALOM {
            for side in [-230., 230.] {
                let p = [x + side, z];
                let y = city.road_y(p[0], p[1]) + 11.;
                g.prism(
                    Mat::Paint,
                    Some(Mat::Paint),
                    &circle(p, 81., 4),
                    y,
                    y + 16.,
                    1.,
                    INDIGO,
                );
                for (lo, hi, r0, r1, c) in [
                    (16., 82., 58., 36., CORAL),
                    (82., 118., 36., 24., WHITE),
                    (118., 170., 24., 7., CORAL),
                ] {
                    g.prism(
                        Mat::Paint,
                        Some(Mat::Paint),
                        &circle(p, r0, 8),
                        y + lo,
                        y + hi,
                        r1 / r0,
                        c,
                    );
                }
            }
        }
        let cones = mesh(merge(g).mesh());
        let mut g = Geo::new();
        for (z, c) in [(-190., CORAL), (0., SUN), (190., MINT)] {
            g.prism(
                Mat::Paint,
                None,
                &circle([0., z], 7., 6),
                250.,
                365.,
                1.,
                WHITE,
            );
            g.prism(
                Mat::Paint,
                None,
                &circle([0., z], 30., 8),
                355.,
                443.,
                3.,
                c,
            );
            g.prism(
                Mat::Paint,
                None,
                &circle([0., z], 90., 8),
                443.,
                515.,
                0.6,
                c,
            );
            g.cone(Mat::Paint, &circle([0., z], 54., 8), 515., [0., 540., z], c);
        }
        for side in [-1., 1.] {
            let x = side * 106.;
            for i in 0..9 {
                let z = -306. + i as f64 * 68.;
                g.sheet(
                    Mat::Paint,
                    &[[x, 248., z], [x, 248., z + 67.], [x, 178., z + 34.]],
                    [side, 0., 0.],
                    [MINT, CORAL, SUN][i % 3],
                );
            }
        }
        let m = merge(g).mesh();
        let floats = traffic
            .cars
            .iter()
            .filter(|c| c.bus())
            .map(|_| mesh(m.clone()))
            .collect();
        let mut g = Geo::new();
        let [x, z] = cc::LINK;
        let y = city.road_y(x, z) + 14.;
        for i in 0..24 {
            let at = |j: usize| {
                let (s, c) = (TAU * j as f64 / 24.).sin_cos();
                [x, y + 300. + 320. * c, z + s * 320.]
            };
            let a = at(i);
            let b = at(i + 1);
            g.sheet(
                Mat::Mark,
                &[
                    [x - 28., a[1], a[2]],
                    [x + 28., a[1], a[2]],
                    [x + 28., b[1], b[2]],
                    [x - 28., b[1], b[2]],
                ],
                [0., a[1] - y - 300., a[2] - z],
                if i % 3 == 0 { WHITE } else { MINT },
            );
        }
        for i in 0..3 {
            let x = x - 170. + 170. * i as f64;
            for side in [-1., 1.] {
                g.bar(
                    Mat::Mark,
                    [x - 70., z + 140. * side],
                    [x + 35., z],
                    48.,
                    y,
                    y + 7.,
                    MINT,
                );
            }
        }
        let gate = mesh(merge(g).mesh());
        Self {
            wheel,
            cones,
            floats,
            gate,
        }
    }

    pub(super) fn sync(
        &self,
        host: &mut Host,
        t: f32,
        traffic: &cc::Traffic,
        event: Option<StreetEvent>,
    ) {
        let show = |on| {
            if on {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            }
        };
        host.commands.entity(self.wheel).insert((
            Transform::from_translation(to_bevy(WHEEL))
                .with_rotation(Quat::from_rotation_z(t * 0.135)),
            Visibility::Inherited,
        ));
        host.commands
            .entity(self.cones)
            .insert(show(event == Some(StreetEvent::Works)));
        host.commands
            .entity(self.gate)
            .insert(show(event == Some(StreetEvent::Express)));
        for (e, c) in self
            .floats
            .iter()
            .zip(traffic.cars.iter().filter(|c| c.bus()))
        {
            let p = c.render_pose(host.alpha);
            let tf = Transform::from_translation(to_bevy(p.pos) + Vec3::Y * 8. * SCALE)
                .with_rotation(
                    Quat::from_rotation_y(p.yaw as f32) * Quat::from_rotation_x(-p.pitch as f32),
                );
            host.commands
                .entity(*e)
                .insert((tf, show(event == Some(StreetEvent::Parade))));
        }
    }
}
