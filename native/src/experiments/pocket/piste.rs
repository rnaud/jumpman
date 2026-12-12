use super::*;
impl Run {
    fn gap(&self, z: f32) -> Option<Feature> {
        self.race.features.iter().find(|f| f.z <= z && z < f.z + f.gap()).copied()
    }
    pub(super) fn over_gap(&self, z: f32) -> bool {
        self.gap(z).is_some()
    }
    pub(super) fn piste(&self, s: &mut Scene, fx: &Fx, snow: Rgba, edge: Rgba) {
        let m = self.race.m;
        let here = self.race.riders[0].z;
        let start = (here / 3.).floor() * 3. - 12.;
        let mut z = start;
        // Split the mesh at the exact lips used by the simulation.
        while z < here + 132. {
            let mut far = ((z / 3.).floor() + 1.) * 3.;
            for f in self.race.features.iter().filter(|f| f.gap() > 0.) {
                for cut in [f.z, f.z + f.gap()] {
                    if z < cut && cut < far {
                        far = cut;
                    }
                }
            }
            let w = &mut s.world;
            let mut strip = |l: f32, r: f32, h: f32, c, key: &str| {
                let p = |x, z| self.at(x, z) + Vec3::Y * h;
                w.face([p(l, far), p(r, far), p(r, z), p(l, z)], c, key);
            };
            let a = (z + far) * 0.5;
            let alt = (z as i32 / 3) % 2 == 0;
            if m < 3 {
                let verge = if m == 1 { rgb(0xff560d) } else { edge };
                for side in [-1., 1.] {
                    strip(side, side * 4., if m == 1 { -0.46 } else { 0. }, verge, if m == 2 { "grass" } else { "" });
                }
            }
            if let Some(gap) = self.gap(a) {
                if gap.kind == Lava {
                    strip(-1., 1., -0.39, if alt { GOLD } else { rgb(0xff410c) }, "");
                }
            } else {
                let surface = if m == 0 && a % 300. > 194. { rgb(0x99eaff) } else { snow };
                let tint = if alt { surface } else { mix(surface, edge, 0.045) };
                if fork(a) {
                    let fast = express(a, m);
                    for side in [-1., 1.] {
                        strip(side * 0.19, side, 0., tint, "");
                        strip(side * 0.19, side * 0.22, 0.024, if side == fast { GOLD } else { ICE }, "");
                    }
                    if m == 1 {
                        strip(-0.19, 0.19, -1.3, rgb(0xff5c14), "");
                    }
                } else {
                    strip(-1., 1., 0., tint, "");
                }
                for side in [-1., 1.] {
                    strip(
                        side * 0.94,
                        side * 0.99,
                        0.018,
                        if alt {
                            if m == 0 {
                                ROSE
                            } else {
                                GOLD
                            }
                        } else {
                            PAPER
                        },
                        "",
                    );
                    strip(side * 0.86, side * 0.94, 0.012, mix(edge, snow, 0.48), "");
                }
                for side in [-1., 1.] {
                    let p = self.at(side, z);
                    let q = self.at(side, far);
                    w_side(&mut s.world, p, q, edge);
                    if fork(a) {
                        w_side(&mut s.world, self.at(side * 0.19, z), self.at(side * 0.19, far), edge);
                    }
                }
            }
            if fork(a) {
                let p = self.at(0., a);
                s.world.block(p + Vec3::Y * 0.41, vec3(3.3, 0.88, far - z + 0.15), edge);
                s.world.block(p + Vec3::Y * 0.92, vec3(3.43, 0.2, far - z + 0.15), snow);
                if alt && a > here + 3. {
                    if m <= 2 && m != 1 {
                        s.world.sign(p + Vec3::Y, 3., 5., if m == 0 { "pine" } else { "spruce" });
                    } else {
                        s.world.block(p + Vec3::Y * 1.5, vec3(0.5, 1., 0.5), GOLD);
                    }
                }
            }
            z = far;
        }
        let near = (here / 6.) as i32;
        for n in near..near + 22 {
            let z = n as f32 * 6.;
            for side in [-1., 1.] {
                let p = self.at(side * (1.29 + 0.12 * (n as f32).sin()), z);
                let w = &mut s.world;
                let k = z % 300.;
                match m {
                    0 => {
                        if (201.0..231.).contains(&k) {
                            w.solid(
                                p + Vec3::Y * 3.6,
                                vec3(2.4, 11., 6.2),
                                Quat::from_rotation_z(side * 0.24),
                                rgb(0x76cce8),
                                "",
                            );
                            w.block(p + Vec3::Y * 8., vec3(25., 1.2, 6.2), rgb(0x538cc1));
                            for j in 0..3 {
                                let h = 1.3 + (n as f32 + j as f32).sin();
                                w.solid(
                                    p + vec3(-side * (3. + j as f32 * 3.), 7.2 - h * 0.5, 0.),
                                    vec3(0.51, h, 0.52),
                                    Quat::from_rotation_z(0.12),
                                    ICE,
                                    "",
                                );
                            }
                        } else {
                            let key = if n % 3 == 0 && s.textures.contains_key("fir") { "fir" } else { "pine" };
                            w.sign(p, if key == "fir" { 5. } else { 3.95 }, 6., key);
                        }
                    }
                    1 => {
                        let h = 4. + 3. * (n as f32 * 2.5).sin();
                        w.solid(
                            p + Vec3::Y * (h * 0.5 - 0.3),
                            vec3(2.8, h, 3.),
                            Quat::from_rotation_z(side * 0.15),
                            rgb(0x633651),
                            "stone",
                        );
                        w.block(p + Vec3::Y * (h - 0.6), vec3(2.86, 0.13, 3.05), rgb(0xff5c14));
                        if n % 3 == 1 {
                            flame(s, p + Vec3::Y * h, fx.time, 3.2);
                        }
                    }
                    2 => {
                        if n % 9 < 2 {
                            let lip = p + Vec3::Y * 8.;
                            w.block(p + Vec3::Y * 3.9, vec3(1., 8., 5.9), rgb(0x35b9e9));
                            for j in 0..6 {
                                let u = (fx.time * 1.2 + j as f32 * 0.323).fract();
                                w.block(lip + vec3(-side * 0.62, -u * 8., j as f32 - 2.5), vec3(0.18, 1.3, 0.42), ICE);
                                w.block(p + vec3(-side * 0.75, 0.3 + u * 0.52, j as f32 - 2.5), Vec3::splat(1. - u * 0.5), PAPER);
                            }
                        } else {
                            w.sign(p, 6.4, 10.8, "spruce");
                            w.sign(p + vec3(side * 2.6, 0., 3.), 7.6, 14., "spruce");
                        }
                    }
                    3 => {
                        let h = if n % 3 == 0 { 5.2 } else { 1.7 };
                        w.solid(p + Vec3::Y * (h * 0.5 - 1.), vec3(1.6, h + 2., 1.6), Quat::IDENTITY, rgb(0x584378), "stone");
                        w.block(p + Vec3::Y * h, vec3(2., 0.3, 2.), VIOLET);
                        if n % 3 == 0 {
                            flame(s, p + Vec3::Y * h, fx.time, 2.4);
                        } else if n % 5 == 0 {
                            s.object(Prop::Boo, p + Vec3::Y * (h + 1.7 + fx.time.sin()), 1.75, 0.);
                        }
                    }
                    _ => {
                        let p = p + vec3(side * 4., (n as f32).cos() * 4. - 3., 0.);
                        if n % 3 == 0 {
                            for j in 0..4 {
                                let width = 8. - j as f32 * 1.9;
                                w.block(p - Vec3::Y * j as f32 * 1.4, vec3(width, 1.48, width), mix(edge, INK, 0.18 * j as f32));
                            }
                            w.solid(p + Vec3::Y * 0.78, vec3(8., 0.25, 8.), Quat::IDENTITY, PAPER, "grass");
                            w.sign(p + Vec3::Y, 5., 7., "spruce");
                        } else {
                            for j in -1..=1 {
                                w.block(p + vec3(j as f32 * 2., -(j as f32).abs(), 0.), Vec3::splat(3.4), PAPER);
                            }
                        }
                    }
                }
                if m <= 2 {
                    let ridge = |z: f32| {
                        let p = self.at(side * 1.63, z);
                        let h = 6. + 3. * (z * 0.13).sin() + 1.6 * (z * 0.37).cos();
                        [
                            p - Vec3::Y * 2.,
                            p + vec3(side * 1.9, h * 0.61, 0.),
                            p + vec3(side * 3.7, h, 0.),
                            p + vec3(side * 7., h + 0.2, 0.),
                        ]
                    };
                    let a = ridge(z);
                    let b = ridge(z + 6.);
                    for j in 0..3 {
                        let c = if j == 2 { snow } else { mix(edge, INK, if j == 0 { 0.34 } else { 0.1 }) };
                        s.world.face([a[j], b[j], b[j + 1], a[j]], c, "");
                        s.world.face([a[j + 1], b[j + 1], a[j], a[j]], mix(c, PAPER, 0.12), "");
                    }
                }
                if n % 9 == 2 && side < 0. {
                    s.monster(
                        n as u32,
                        [Species::SirSlush, Species::Bigbutt, Species::Grublin, Species::Bat, Species::Snippet][m],
                        self.at(-1.08, z),
                        1.12,
                        fx.time,
                    );
                }
                if n % 10 == 6 && side > 0. {
                    s.monster(
                        1000 + n as u32,
                        [Species::Octorok, Species::Tektite, Species::MadScrub, Species::Skulltula, Species::Guay][m],
                        self.at(1.08, z),
                        1.02,
                        fx.time,
                    );
                }
            }
        }
    }
    pub(super) fn obstacles(&self, s: &mut Scene, fx: &Fx) {
        let m = self.race.m;
        let t = self.race.time;
        let here = self.race.riders[0].z;
        for &feat in self.race.features.iter().filter(|f| (-10.0..119.).contains(&(f.z - here))) {
            // Do not let a passed gate or tree sit between the chase lens and rider.
            if feat.z < here - 0.28 && matches!(feat.kind, Pine | Gate | Arch | Ghost | Vent) {
                continue;
            }
            let p = self.at(feat.center(t), feat.z);
            let w = &mut s.world;
            match feat.kind {
                Lift | Bridge | Void | Lava => {
                    let size = feat.gap();
                    let far = self.at(0., feat.z + size);
                    w.block(far - Vec3::Y * 0.74, vec3(18., 1.48, 0.1), INK);
                    for k in -4..=4 {
                        w.block(
                            p + vec3(k as f32 * 1.84 - feat.center(t) * 9., 0.03, 0.),
                            vec3(1.68, 0.06, 0.58),
                            if k % 2 == 0 { GOLD } else { INK },
                        );
                    }
                    if feat.kind == Bridge {
                        for n in 0..8 {
                            let d = feat.z + 0.75 * n as f32;
                            let collapse = ((here - d) / 6.).clamp(0., 1.);
                            w.solid(
                                self.at(0., d) + Vec3::Y * (0.05 - collapse * collapse * 6.),
                                vec3(10., 0.25, 0.69),
                                Quat::from_rotation_z(collapse * 1.35),
                                PAPER,
                                "crate",
                            );
                        }
                    } else if feat.kind == Lift {
                        let pos = self.at(feat.center(t), feat.z + size * 0.5);
                        if feat.active(t) {
                            w.solid(
                                pos,
                                vec3(5.8, 0.26, size),
                                Quat::from_rotation_x(-grade(feat.z, m)),
                                if feat.active(t + 0.6) { ICE } else { ROSE },
                                "checks",
                            );
                        } else {
                            w.block(pos - Vec3::Y * 1.4, vec3(5.8, 0.06, 0.14), VIOLET);
                        }
                    } else if feat.kind == Lava {
                        for j in [-1., 1.] {
                            flame(s, p + vec3(7.5 * j, -0.1, -2.), fx.time, 2.9);
                        }
                    }
                }
                Vent => {
                    w.block(p, vec3(4.4, 0.2, 1.7), if feat.active(t + 0.65) { GOLD } else { ROSE });
                    if feat.active(t) {
                        flame(s, p, fx.time, 4.2);
                    }
                }
                Ghost => {
                    w.block(p + Vec3::Y * 0.08, vec3(3.6, 0.06, 0.55), ROSE);
                    s.object(Prop::Boo, p + Vec3::Y * 1.2, 3.1, 0.);
                }

                Gate | Arch => {
                    let arch = feat.kind == Arch;
                    let c = if arch { GOLD } else { ROSE };
                    let width = if arch { 2.3 } else { 2.1 };
                    for side in [-1., 1.] {
                        let pole = p + Vec3::X * side * width;
                        w.block(pole + Vec3::Y * 1.4, vec3(0.14, 2.8, 0.14), INK);
                        w.block(pole + vec3(-side * 0.43, 2.24, 0.), vec3(0.94, 0.77, 0.12), c);
                    }
                    if arch {
                        w.block(p + Vec3::Y * 2.95, vec3(5., 0.58, 0.42), GOLD);
                        s.object(Prop::Star, p + Vec3::Y * 3.9, 1.7, fx.time * 1.8);
                    }
                }
                Pine => w.sign(p, 3.45, 6.3, if m == 2 { "spruce" } else { "pine" }),
                Log => {
                    let wide = if feat.x == 0. { 14.3 } else { 8.3 };
                    w.solid(p + Vec3::Y * 0.38, vec3(wide, 0.86, 1.), Quat::IDENTITY, PAPER, "crate");
                    for k in -4..=4 {
                        w.block(p + vec3(k as f32 * wide * 0.106, 0.83, 0.), vec3(0.55, 0.1, 1.15), GOLD);
                    }
                }
                Ramp => {
                    w.solid(p + vec3(0., 0.45, 1.), vec3(5., 0.22, 4.6), Quat::from_rotation_x(0.26), rgb(0x2872db), "");
                    for j in [0., 1.] {
                        for side in [-1., 1.] {
                            w.solid(
                                p + vec3(side * 0.55, 0.72 - j * 0.26, 0.8 + j),
                                vec3(1.4, 0.13, 0.34),
                                Quat::from_rotation_x(0.26) * Quat::from_rotation_y(-side * 0.52),
                                PAPER,
                                "",
                            );
                        }
                    }
                }
                Rail => {
                    for j in 0..6 {
                        let a = self.at(feat.x, feat.z + 3. * j as f32);
                        let b = self.at(feat.x, feat.z + 3. * (j + 1) as f32);
                        w.solid(
                            (a + b) * 0.5 + Vec3::Y * 0.43,
                            vec3(if m == 2 { 0.8 } else { 0.42 }, 0.36, a.distance(b) + 0.09),
                            Quat::from_rotation_arc(Vec3::NEG_Z, (b - a).normalize()),
                            if m == 2 { rgb(0xe2964d) } else { GOLD },
                            if m == 2 { "crate" } else { "" },
                        );
                        w.block(a, vec3(0.3, 0.85, 0.3), INK);
                    }
                }
            }
        }
        if LENGTH[m] - here < 120. {
            for j in 0..18 {
                s.world.block(
                    self.at((j as f32 - 8.5) / 9., LENGTH[m]) + Vec3::Y * 3.8,
                    vec3(1., 0.88, 0.4),
                    if j % 2 == 0 { PAPER } else { INK },
                );
            }
        }
    }
}
fn w_side(w: &mut crate::experiments::pocket::world::World, p: Vec3, q: Vec3, c: Rgba) {
    let h = Vec3::Y * 2.;
    w.face([p, q, q - h, p - h], c, "");
}
fn flame(s: &mut Scene, p: Vec3, t: f32, h: f32) {
    let dx = Vec3::X * h * 0.51;
    let dy = Vec3::Y * h;
    s.world.face(
        [p - dx + dy, p + dx + dy, p + dx, p - dx],
        rgb(0xff7628),
        ["flame0", "flame1", "flame2", "flame3"][(t * 9.) as usize % 4],
    );
}
