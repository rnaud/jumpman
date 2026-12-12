//! Details batched into the normal city meshes. Moving pieces share a mesh per kind.
use super::*;

const CYAN: [f32; 3] = [0.08, 0.98, 0.95];
const PINK: [f32; 3] = [1., 0.16, 0.56];
const GOLD: [f32; 3] = [1., 0.72, 0.14];
const BLUE: [f32; 3] = [0.08, 0.18, 0.48];

pub(super) const CAFE_TABLES: [[f64; 2]; 4] = [
    [-10100., 360.],
    [-8950., 1270.],
    [-6550., 9900.],
    [-5930., 9900.],
];

pub(super) fn bus_stops(traffic: &cc::Traffic) -> impl Iterator<Item = [f64; 2]> + '_ {
    traffic.cars.iter().filter_map(|car| {
        let s = car.stop?;
        let lane = &traffic.lanes[car.lane];
        let [x, z] = lane.at(s);
        let [u, v] = lane.at(s + 10.);
        Some([x - (v - z) * 33., z + (u - x) * 33.])
    })
}

pub(super) fn build(g: &mut Geo, city: &City, traffic: &cc::Traffic) -> Vec<V3> {
    let ceiling = cc::CEILING;
    let r = cc::GARAGE;
    g.cuboid(
        Mat::Concrete,
        [r.x0, ceiling, r.z0],
        [r.x1, ceiling + 60., r.z1],
        WHITE,
    );
    for r in cc::pillars() {
        g.prism(Mat::Concrete, None, &r.ring(), 0., ceiling, 1., WHITE);
        for y in [75., 155.] {
            g.cuboid(
                Mat::Mark,
                [r.x0 - 2., y, r.z0 - 2.],
                [r.x1 + 2., y + 30., r.z1 + 2.],
                GOLD,
            );
        }
    }
    for z in [-680., -300., 80., 460., 840.] {
        g.cuboid(
            Mat::Glow,
            [1030., ceiling - 12., z],
            [1330., ceiling, z + 22.],
            WHITE,
        );
        for x in [940., 1320.] {
            pave(
                g,
                city,
                Mat::Mark,
                &rect_ring(x, z, x + 110., z + 14.),
                12.,
                GOLD,
            );
        }
    }
    for z in [r.z0, r.z1] {
        g.cuboid(
            Mat::Paint,
            [1040., ceiling - 145., z - 12.],
            [1290., ceiling + 28., z + 12.],
            BLUE,
        );
        for (a, b, c, d) in [
            (0., 0., 22., 120.),
            (22., 100., 88., 120.),
            (68., 55., 88., 100.),
            (22., 40., 88., 60.),
        ] {
            // Face each entrance separately so the P reads from either approach.
            for side in [-1., 1.] {
                let (left, right) = if side < 0. {
                    (88. - c, 88. - a)
                } else {
                    (a, c)
                };
                let face = z + side * 14.;
                g.cuboid(
                    Mat::Mark,
                    [1120. + left, ceiling - 120. + b, face - 2.],
                    [1120. + right, ceiling - 120. + d, face + 2.],
                    WHITE,
                );
            }
        }
    }
    for (i, cut) in cc::SHORTCUTS.iter().enumerate() {
        let [x, z] = cut.start;
        let [u, v] = cut.end;
        let w = cut.half_width;
        if i != 4 && i != 2 {
            let mat = match i {
                1 => Mat::Cobble,
                3 => Mat::Wood,
                _ => Mat::Concrete,
            };
            ribbon(g, city, mat, &[cut.start, cut.end], 0., w * 2., 10., WHITE);
        }
        // The same turquoise gates as on the map. Set the roof exit on top of its warehouse.
        for (j, [a, b]) in [cut.start, cut.end].into_iter().enumerate() {
            let dir = if j == 0 { 1. } else { -1. };
            let len = (u - x).hypot(v - z);
            let (dx, dz) = ((u - x) / len * dir, (v - z) / len * dir);
            let point = |d: f64, s: f64| [a + dx * d + dz * s, b + dz * d - dx * s];
            for sign in [-1., 1.] {
                let [l, h] = point(0., sign * w);
                let p = city.terrain.at(l, h) + if i == 4 && j == 1 { 300. } else { 0. };
                g.cuboid(
                    Mat::Paint,
                    [l - 12., p, h - 12.],
                    [l + 12., p + 135., h + 12.],
                    BLUE,
                );
                g.cuboid(
                    Mat::Mark,
                    [l - 14., p + 95., h - 14.],
                    [l + 14., p + 195., h + 14.],
                    CYAN,
                );
                for d in [0., 100.] {
                    if i == 2 && j == 0 && d > 0. {
                        continue;
                    }
                    let q = [
                        point(d - 90., sign * 110.),
                        point(d - 52., sign * 110.),
                        point(d + 12., 0.),
                        point(d - 26., 0.),
                    ];
                    let lift = if i == 4 && j == 1 { 312. } else { 20. };
                    pave(g, city, Mat::Mark, &q, lift, CYAN);
                }
            }
        }
    }
    // Paper lanterns over the alley, and a string of coloured sails over the boardwalk.
    for (i, z) in [(1, 900.), (3, 10380.)] {
        let cut = &cc::SHORTCUTS[i];
        for n in 0..5 {
            let x = cut.start[0] + (cut.end[0] - cut.start[0]) * n as f64 / 4.;
            let y = city.terrain.at(x, z);
            let w = cut.half_width + 42.;
            for h in [z - w, z + w] {
                g.cuboid(
                    Mat::Wood,
                    [x - 11., y - 90., h - 11.],
                    [x + 11., y + 540., h + 11.],
                    WHITE,
                );
            }
            g.bar(
                Mat::Paint,
                [x, z - w],
                [x, z + w],
                10.,
                y + 510.,
                y + 520.,
                BLUE,
            );
            for k in -2..=2 {
                let p = z + k as f64 * 85.;
                let c = [PINK, GOLD, CYAN, WHITE][(k + 2 + n) as usize % 4];
                if i == 1 {
                    g.prism(
                        Mat::Mark,
                        Some(Mat::Paint),
                        &circle([x, p], 29., 8),
                        y + 422.,
                        y + 510.,
                        1.,
                        c,
                    );
                } else {
                    g.sheet(
                        Mat::Mark,
                        &[
                            [x, y + 510., p - 38.],
                            [x, y + 510., p + 38.],
                            [x, y + 385., p],
                        ],
                        [1., 0., 0.],
                        c,
                    );
                }
            }
        }
    }
    for [x, z] in cc::CROSSINGS {
        for k in -4..=4 {
            let a = x + k as f64 * 90.;
            pave(
                g,
                city,
                Mat::Mark,
                &rect_ring(a - 24., z - 115., a + 24., z + 115.),
                18.,
                WHITE,
            );
        }
    }
    for [x, z] in bus_stops(traffic) {
        let y = city.terrain.at(x, z);
        g.cuboid(
            Mat::Paint,
            [x - 11., y, z - 11.],
            [x + 11., y + 320., z + 11.],
            BLUE,
        );
        g.cuboid(
            Mat::Paint,
            [x - 82., y + 225., z - 24.],
            [x + 82., y + 348., z + 24.],
            BLUE,
        );
        g.cuboid(
            Mat::Mark,
            [x - 56., y + 260., z - 27.],
            [x + 56., y + 322., z + 27.],
            GOLD,
        );
        for a in [-36., 0., 36.] {
            g.cuboid(
                Mat::Mark,
                [x + a - 12., y + 287., z - 29.],
                [x + a + 12., y + 309., z + 29.],
                BLUE,
            );
        }
    }
    let mut signs = vec![];
    for (k, b) in city.buildings.iter().enumerate() {
        let o = b.obb;
        let a = o.v();
        let [x, z] = [o.c[0] + a[0] * (o.hv + 110.), o.c[1] + a[1] * (o.hv + 110.)];
        let floor = city.terrain.at(x, z);
        let ring = o.ring();
        if b.district == District::Downtown {
            let c = if k % 2 == 0 { PINK } else { CYAN };
            for i in 0..4 {
                let (p, q) = (ring[i], ring[(i + 1) % 4]);
                for y in [b.top - 115., b.top - 57.] {
                    g.bar(Mat::Mark, p, q, 30., y, y + 17., c);
                }
                // Shop windows and a lit fascia. Leave the drive-through open.
                if b.base > floor + 100. {
                    continue;
                }
                let f = |t: f64| [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])];
                g.bar(
                    Mat::Mark,
                    f(0.08),
                    f(0.92),
                    36.,
                    floor + 269.,
                    floor + 294.,
                    c,
                );
                for j in 0..3 {
                    // Edge 2 is the shop entrance. Keep its door and any existing display panes clear.
                    if i == 2 && (j == 1 || b.awning.is_some()) {
                        continue;
                    }
                    let t = 0.1 + j as f64 * 0.28;
                    g.bar(
                        Mat::Pane,
                        f(t),
                        f(t + 0.235),
                        24.,
                        floor + 62.,
                        floor + 222.,
                        [0.35, 0.56, 0.72],
                    );
                    g.bar(
                        Mat::Mark,
                        f(t + 0.025),
                        f(t + 0.17),
                        28.,
                        floor + 182.,
                        floor + 205.,
                        [0.99, 0.74, 0.43],
                    );
                }
            }
        }
        if (b.district == District::Downtown || b.district == District::OldTown && k % 4 == 0)
            && b.base < floor
            && b.top > floor + 530.
        {
            // Hang the moving badge beside the fascia, clear of its lettering.
            let (x, z) = (x + o.u[0] * (o.hu - 66.), z + o.u[1] * (o.hu - 66.));
            signs.push([x, floor + 408., z]);
            g.bar(
                Mat::Paint,
                [x, z],
                [x - a[0] * 115., z - a[1] * 115.],
                14.,
                floor + 473.,
                floor + 490.,
                BLUE,
            );
        }
    }
    for (r, y) in &city.stalls {
        signs.push([r.x1 + 86., y + 54., (r.z0 + r.z1) / 2.]);
    }
    // Café tables, low stools and striped parasols in the two pedestrian courts.
    for (i, [x, z]) in CAFE_TABLES.into_iter().enumerate() {
        let y = city.terrain.at(x, z);
        let c = [PINK, GOLD, CYAN, [1., 0.24, 0.09]][i];
        g.prism(
            Mat::Paint,
            Some(Mat::Paint),
            &circle([x, z], 93., 12),
            y + 90.,
            y + 108.,
            1.,
            WHITE,
        );
        g.cuboid(
            Mat::Wood,
            [x - 11., y - 15., z - 11.],
            [x + 11., y + 345., z + 11.],
            WHITE,
        );
        for h in [-145., 145.] {
            let base = city.terrain.at(x + h, z);
            g.prism(
                Mat::Wood,
                Some(Mat::Paint),
                &circle([x + h, z], 37., 8),
                base - 10.,
                base + 60.,
                1.,
                c,
            );
        }
        let rim = circle([x, z], 205., 10);
        for k in 0..10 {
            let (a, b) = (rim[k], rim[(k + 1) % 10]);
            g.sheet(
                Mat::Paint,
                &[
                    [a[0], y + 285., a[1]],
                    [b[0], y + 285., b[1]],
                    [x, y + 365., z],
                ],
                [0., 1., 0.],
                if k % 2 == 0 { WHITE } else { c },
            );
        }
    }
    signs
}

pub(super) struct Moving {
    signs: Vec<(Entity, Vec3)>,
    foam: [Entity; 2],
    cargo: Vec<(Entity, Vec3)>,
}
impl Moving {
    pub fn new(host: &mut Host, positions: Vec<V3>, city: &City) -> Self {
        let unlit = host.unlit(Color::WHITE);
        let mut s = Geo::new();
        s.cuboid(Mat::Mark, [-62., -60., -15.], [62., 60., 15.], BLUE);
        for k in 0..8 {
            let a = k as f64 * TAU / 8.;
            let (x, y) = (a.cos() * 43., a.sin() * 43.);
            s.cuboid(
                Mat::Mark,
                [x - 9., y - 9., -17.],
                [x + 9., y + 9., 17.],
                if k % 2 == 0 { GOLD } else { PINK },
            );
        }
        s.cuboid(Mat::Mark, [-18., -18., -18.], [18., 18., 18.], CYAN);
        let mesh = host.meshes.add(merge(s).mesh());
        let signs = positions
            .into_iter()
            .map(|p| {
                let v = to_bevy(p);
                (
                    host.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(unlit.clone()),
                        Transform::from_translation(v),
                        bevy::light::NotShadowCaster,
                    )),
                    v,
                )
            })
            .collect();
        let foam = std::array::from_fn(|i| {
            let mut g = Geo::new();
            for k in 0..100 {
                let x = -9300. + k as f64 * 139. + i as f64 * 55.;
                let z = cc::coast_z(x) + hash(x, 55.) * 600. + i as f64 * 280.;
                let y = cc::SEA_LEVEL + 8. + i as f64 * 6.;
                let w = 45. + hash(z, x) * 140.;
                g.face(
                    Mat::Mark,
                    &[
                        [x - w, y, z],
                        [x, y, z - 17.],
                        [x + w, y, z],
                        [x, y, z + 17.],
                    ],
                    [0., 1., 0.],
                    if i == 0 {
                        [0.78, 1., 1.]
                    } else {
                        [0.32, 0.85, 0.97]
                    },
                );
            }
            let mesh = host.meshes.add(merge(g).mesh());
            host.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(unlit.clone()),
                Transform::default(),
                bevy::light::NotShadowCaster,
            ))
        });
        let mut cargo = Vec::new();
        let mut g = Geo::new();
        g.cuboid(
            Mat::Paint,
            [-220., -180., -140.],
            [220., 0., 140.],
            [0.86, 0.25, 0.08],
        );
        for x in [-180., -120., -60., 0., 60., 120., 180.] {
            g.cuboid(
                Mat::Paint,
                [x - 5., -175., -146.],
                [x + 5., -5., 146.],
                [0.53, 0.11, 0.07],
            );
        }
        let mesh = host.meshes.add(merge(g).mesh());
        let paint = host.lit(Color::WHITE);
        for c in &city.cranes {
            let m = c.obb.c;
            let v = to_bevy([
                m[0] + 2200. * c.reach[0],
                c.y + 840.,
                m[1] + 2200. * c.reach[1],
            ]);
            cargo.push((
                host.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(paint.clone()),
                    Transform::from_translation(v),
                )),
                v,
            ));
        }
        Self { signs, foam, cargo }
    }
    pub fn update(&self, host: &mut Host, t: f32) {
        for (i, &(e, p)) in self.signs.iter().enumerate() {
            host.commands.entity(e).insert(
                Transform::from_translation(p)
                    .with_rotation(Quat::from_rotation_y(t * 1.6 + i as f32)),
            );
        }
        for (i, e) in self.foam.iter().enumerate() {
            let a = t * 0.85 + i as f32 * 2.5;
            host.commands.entity(*e).insert(Transform::from_xyz(
                65. * a.sin() * SCALE,
                0.,
                135. * a.cos() * SCALE,
            ));
        }
        for (i, &(e, p)) in self.cargo.iter().enumerate() {
            let swing = 0.07 * (t * 1.3 + i as f32).sin();
            host.commands
                .entity(e)
                .insert(Transform::from_translation(p).with_rotation(Quat::from_rotation_z(swing)));
        }
    }
}
