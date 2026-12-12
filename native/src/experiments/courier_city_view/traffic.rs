//! Traffic models. Local +Z points forward, +X is the axle, and the origin is on the road.
use super::{cc, merge, to_bevy, Geo, Host, Mat, SCALE};
use bevy::prelude::*;
use std::f64::consts::TAU;

const RADIUS: f64 = 40.0;
const TRACK_HALF: f64 = 97.0;
type Paint = [f32; 3];
const TRIM: Paint = [0.10, 0.12, 0.16];
const CHROME: Paint = [0.78, 0.83, 0.88];
const GLASS: Paint = [0.18, 0.32, 0.43];
const COLORS: [Paint; 8] = [
    [0.95, 0.18, 0.12],
    [0.18, 0.48, 0.95],
    [1.0, 0.76, 0.08],
    [0.17, 0.68, 0.42],
    [0.98, 0.97, 0.91],
    [1.0, 0.45, 0.08],
    [0.59, 0.28, 0.86],
    [0.10, 0.80, 0.87],
];

/// Horizontal cross-section with clipped corners. The cabin tapers independently at each end.
fn section(width: f64, y: f64, rear: f64, nose: f64, bevel: f64) -> [[f64; 3]; 8] {
    let w = width - bevel;
    [
        [-w, y, rear],
        [w, y, rear],
        [width, y, rear + bevel],
        [width, y, nose - bevel],
        [w, y, nose],
        [-w, y, nose],
        [-width, y, nose - bevel],
        [-width, y, rear + bevel],
    ]
}

fn band(g: &mut Geo, lo: &[[f64; 3]; 8], hi: &[[f64; 3]; 8], face: Paint, corner: Paint) {
    for i in 0..8 {
        let j = (i + 1) % 8;
        let normal = [lo[j][2] - lo[i][2], 0.0, lo[i][0] - lo[j][0]];
        g.face(
            Mat::Paint,
            &[lo[i], lo[j], hi[j], hi[i]],
            normal,
            if i % 2 == 0 { face } else { corner },
        );
    }
}

fn bus() -> Mesh {
    let mut g = Geo::new();
    let paint = [0.99, 0.55, 0.07];
    let base = section(103., 35., -320., 320., 22.);
    let belt = section(110., 121., -330., 330., 18.);
    let windows = section(105., 223., -322., 322., 18.);
    let roof = section(98., 250., -315., 315., 19.);
    band(&mut g, &base, &belt, paint, paint);
    band(&mut g, &belt, &windows, GLASS, TRIM);
    band(&mut g, &windows, &roof, CHROME, CHROME);
    g.face(Mat::Paint, &roof, [0., 1., 0.], CHROME);
    g.cuboid(Mat::Paint, [-74., 250., -146.], [74., 268., 35.], TRIM);
    g.cuboid(Mat::Paint, [-86., 214., 321.], [86., 239., 327.], TRIM);
    for side in [-1., 1.] {
        let x = 107. * side;
        for z in [-215., -100., 15., 130., 245.] {
            g.cuboid(
                Mat::Paint,
                [x - 5., 118., z - 6.],
                [x + 5., 225., z + 6.],
                TRIM,
            );
        }
        g.cuboid(
            Mat::Paint,
            [x - 6., 90., -301.],
            [x + 6., 108., 301.],
            CHROME,
        );
        let h = 71. * side;
        g.cuboid(
            Mat::Paint,
            [h - 15., 62., 321.],
            [h + 15., 78., 332.],
            [1., 1., 0.76],
        );
        g.cuboid(
            Mat::Paint,
            [h - 15., 62., -332.],
            [h + 15., 78., -321.],
            [0.7, 0.02, 0.01],
        );
    }
    for z in [172., 229.] {
        g.cuboid(
            Mat::Paint,
            [-115., 42., z - 28.],
            [-100., 218., z + 28.],
            TRIM,
        );
        g.cuboid(
            Mat::Paint,
            [-117., 75., z - 20.],
            [-115., 206., z + 20.],
            GLASS,
        );
    }
    merge(g).mesh()
}

fn body(k: usize, color: Paint) -> Mesh {
    let mut g = Geo::new();
    // Sedan, short hatch, low coupe and panel van. Keep the footprint close to the bump radius.
    let (rear, nose, roof_rear, roof_nose, height) = match k % 4 {
        0 => (-154.0, 103.0, -92.0, 40.0, 160.0),
        1 => (-198.0, 124.0, -168.0, 62.0, 177.0),
        2 => (-181.0, 92.0, -74.0, 20.0, 143.0),
        _ => (-209.0, 163.0, -201.0, 119.0, 220.0),
    };
    let van = k % 4 == 3;
    let roof = if k % 4 == 1 {
        [0.96, 0.94, 0.85]
    } else {
        color
    };
    let sill = section(99.0, 34.0, -206.0, 207.0, 19.0);
    let bumper = section(105.0, 53.0, -220.0, 220.0, 18.0);
    let belt = section(108.0, 92.0, -217.0, 217.0, 22.0);
    let hood = section(100.0, 104.0, -211.0, 205.0, 18.0);
    band(&mut g, &sill, &bumper, TRIM, TRIM);
    band(&mut g, &bumper, &belt, color, color);
    band(&mut g, &belt, &hood, color, color);
    g.face(Mat::Paint, &hood, [0.0, 1.0, 0.0], color);
    let base = section(96.0, 104.0, rear, nose, 16.0);
    let top = section(83.0, height, roof_rear, roof_nose, 12.0);
    band(&mut g, &base, &top, GLASS, color);
    let cap = section(76.0, height + 9.0, roof_rear + 6.0, roof_nose - 6.0, 11.0);
    band(&mut g, &top, &cap, roof, roof);
    g.face(Mat::Paint, &cap, [0.0, 1.0, 0.0], roof);
    for side in [-1.0, 1.0] {
        // Window pillars, sliding cargo panels, mirrors and door handles.
        let panel = |y, x, z| [side * x, y, z];
        let (a, b) = if van {
            (rear + 15.0, roof_rear + 11.0)
        } else {
            (-36.0, -39.0)
        };
        let divider = if van { 25.0 } else { -25.0 };
        g.face(
            Mat::Paint,
            &[
                panel(104.0, 97.0, a),
                panel(104.0, 97.0, divider),
                panel(height, 84.0, divider),
                panel(height, 84.0, b),
            ],
            [side, 0.0, 0.0],
            if van { color } else { TRIM },
        );
        let mut detail = |x: f64, y: f64, z: f64, dx: f64, dy: f64, dz: f64, c| {
            g.cuboid(
                Mat::Paint,
                [side * x - dx, y - dy, z - dz],
                [side * x + dx, y + dy, z + dz],
                c,
            );
        };
        detail(106.0, 115.0, nose - 34.0, 15.0, 7.0, 10.0, color);
        detail(108.0, 86.0, -5.0, 2.0, 3.0, 12.0, CHROME);
        detail(104.0, 42.0, 0.0, 3.0, 6.0, 84.0, TRIM);
        detail(62.0, 79.0, 218.0, 23.0, 10.0, 3.0, [1.0, 0.98, 0.78]);
        detail(66.0, 79.0, -218.0, 20.0, 11.0, 3.0, [0.76, 0.06, 0.04]);
        detail(84.0, 79.0, -221.0, 4.0, 9.0, 2.0, [1.0, 0.55, 0.07]);
    }
    g.cuboid(Mat::Paint, [-37.0, 60.0, 218.0], [37.0, 84.0, 222.0], TRIM);
    g.cuboid(
        Mat::Paint,
        [-29.0, 70.0, 222.0],
        [29.0, 74.0, 224.0],
        CHROME,
    );
    g.cuboid(
        Mat::Paint,
        [-24.0, 58.0, -222.0],
        [24.0, 75.0, -218.0],
        [1.0, 0.93, 0.68],
    );
    g.cuboid(
        Mat::Paint,
        [-87.0, 45.0, -223.0],
        [87.0, 53.0, -216.0],
        TRIM,
    );
    merge(g).mesh()
}

/// Both wheel faces share one mesh. Five distinct spokes make roll visible at street level.
fn wheel() -> Mesh {
    let mut g = Geo::new();
    let tire = [0.085, 0.09, 0.115];
    let hub = [0.27, 0.32, 0.38];
    let point = |x: f64, r: f64, a: f64| [x, r * a.cos(), r * a.sin()];
    for i in 0..20 {
        let (a, b) = (TAU * i as f64 / 20.0, TAU * (i + 1) as f64 / 20.0);
        let tread = [0.0, a.cos(), a.sin()];
        g.face(
            Mat::Paint,
            &[
                point(-15.0, RADIUS, a),
                point(15.0, RADIUS, a),
                point(15.0, RADIUS, b),
                point(-15.0, RADIUS, b),
            ],
            tread,
            tire,
        );
        for side in [-1.0, 1.0] {
            let out = [side, 0.0, 0.0];
            let rim = |x, r, angle| point(side * x, r, angle);
            for (x, r, xx, rr, c) in [
                (15.0, RADIUS, 19.0, 36.0, tire),
                (19.0, 36.0, 19.0, 25.0, tire),
                (19.0, 25.0, 20.0, 22.0, CHROME),
            ] {
                g.face(
                    Mat::Paint,
                    &[rim(x, r, a), rim(x, r, b), rim(xx, rr, b), rim(xx, rr, a)],
                    out,
                    c,
                );
            }
            g.face(
                Mat::Paint,
                &[rim(20.0, 0.0, a), rim(20.0, 22.0, a), rim(20.0, 22.0, b)],
                out,
                hub,
            );
            if i % 4 == 0 {
                g.face(
                    Mat::Paint,
                    &[rim(21.0, 0.0, a), rim(21.0, 23.0, a), rim(21.0, 23.0, b)],
                    out,
                    CHROME,
                );
            }
        }
    }
    merge(g).mesh()
}

fn wheel_transform(i: usize, pose: cc::CarPose) -> Transform {
    let front = i >= 2;
    let side = if i % 2 == 0 { -1.0 } else { 1.0 };
    let z = if front {
        cc::HALF_WHEELBASE
    } else {
        -cc::HALF_WHEELBASE
    };
    let steer = if front { pose.steer } else { 0.0 };
    let rotation = Quat::from_rotation_y(steer as f32)
        * Quat::from_rotation_x((pose.travel / RADIUS).rem_euclid(TAU) as f32);
    Transform::from_translation(to_bevy([side * TRACK_HALF, RADIUS, z])).with_rotation(rotation)
}

pub(super) struct Vehicle {
    root: Entity,
    wheels: [Entity; 4],
    brakes: Entity,
}

impl Vehicle {
    pub(super) fn fleet(
        host: &mut Host,
        traffic: &cc::Traffic,
        paint: &Handle<StandardMaterial>,
    ) -> Vec<Self> {
        let bodies: Vec<_> = COLORS
            .iter()
            .enumerate()
            .map(|(i, &color)| host.meshes.add(body(i, color)))
            .collect();
        let shuttle = host.meshes.add(bus());
        let tire = host.meshes.add(wheel());
        let mut g = Geo::new();
        for x in [-62.0, 62.0] {
            g.cuboid(
                Mat::Paint,
                [x - 15.0, 71.0, -224.0],
                [x + 15.0, 87.0, -220.0],
                [1.0, 0.04, 0.01],
            );
        }
        let lights = host.meshes.add(merge(g).mesh());
        let bright = host.unlit(Color::WHITE);
        traffic
            .cars
            .iter()
            .map(|car| {
                let root = host.spawn((
                    Mesh3d(if car.bus() {
                        shuttle.clone()
                    } else {
                        bodies[car.color % bodies.len()].clone()
                    }),
                    MeshMaterial3d(paint.clone()),
                    Transform::default(),
                ));
                let wheels = std::array::from_fn(|_| {
                    host.spawn((
                        Mesh3d(tire.clone()),
                        MeshMaterial3d(paint.clone()),
                        Transform::default(),
                    ))
                });
                let brakes = host.spawn((
                    Mesh3d(lights.clone()),
                    MeshMaterial3d(bright.clone()),
                    Transform::from_xyz(0., 0., if car.bus() { -113. * SCALE } else { 0. }),
                    Visibility::Hidden,
                    bevy::light::NotShadowCaster,
                ));
                host.commands
                    .entity(root)
                    .add_children(&wheels)
                    .add_child(brakes);
                Self {
                    root,
                    wheels,
                    brakes,
                }
            })
            .collect()
    }

    pub(super) fn sync(&self, host: &mut Host, car: &cc::Car) {
        let pose = car.render_pose(host.alpha);
        let rotation =
            Quat::from_rotation_y(pose.yaw as f32) * Quat::from_rotation_x(-pose.pitch as f32);
        let mut pos = to_bevy(pose.pos);
        pos.y += 8.0 * SCALE; // Match the asphalt surface over collision.
        host.commands
            .entity(self.root)
            .insert(Transform::from_translation(pos).with_rotation(rotation));
        for (i, &e) in self.wheels.iter().enumerate() {
            let mut tf = wheel_transform(i, pose);
            if car.bus() {
                tf.translation.z *= 1.57;
            }
            host.commands.entity(e).insert(tf);
        }
        host.commands.entity(self.brakes).insert(if car.braking {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tires_roll_forward_by_distance_and_only_the_front_pair_steers() {
        let mut pose = cc::CarPose {
            pos: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            steer: 0.0,
            travel: 0.0,
        };
        let start = wheel_transform(0, pose);
        assert!((start.translation.y - RADIUS as f32 * SCALE).abs() < 1e-6);
        pose.travel = RADIUS * TAU / 4.0;
        for i in 0..4 {
            let wheel = wheel_transform(i, pose);
            assert!((wheel.rotation * Vec3::Y - Vec3::Z).length() < 1e-5);
        }
        pose.steer = 0.5;
        let axis = |i| wheel_transform(i, pose).rotation * Vec3::X;
        assert!((axis(0) - Vec3::X).length() < 1e-5);
        assert!((axis(1) - Vec3::X).length() < 1e-5);
        assert!(axis(2).z < -0.45 && axis(3).z < -0.45);
    }
}
