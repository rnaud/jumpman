use super::*;
impl Run {
    pub(super) fn scene(&self, f: &mut Fb, fx: &Fx, s: &mut Scene) {
        use std::f32::consts::{PI, TAU};
        let m = self.mountain;
        gradient(f, 0, 320, rgb(0x19448f), PAPER);
        s.sky(f, ["ccm", "clouds", "bits"][m], 0, 173, 160 + (self.x * 40. + self.z * 0.18) as i32);
        let snow = [rgb(0xddeeff), rgb(0xc5f6ff), rgb(0xcfc3ef)][m];
        let edge = [rgb(0x6794cd), rgb(0x237fb6), rgb(0x6253a6)][m];
        let trail = self.at(self.x, self.z);
        let eye = vec3(trail.x * 0.78, 4.65, 7.7);
        let aim = self.at(self.x * 0.58, self.z + 13.) - Vec3::Y * 1.25;
        s.world.view = Some((
            Transform::from_translation(eye).looking_at(aim, Vec3::Y),
            Projection::Perspective(PerspectiveProjection { fov: 1.02, near: 0.15, far: 192., ..default() }),
        ));
        let w = &mut s.world;
        let start = (self.z / 3.).floor() * 3. - 9.;
        for n in 0..47 {
            let z = start + n as f32 * 3.;
            let far = z + 3.;
            let mut strip = |l: f32, r: f32, h: f32, c| {
                let p = |x, z| self.at(x, z) + Vec3::Y * h;
                w.face([p(l, far), p(r, far), p(r, z), p(l, z)], c, "");
            };
            let tint = if (z / 3.) as i32 % 2 == 0 { snow } else { mix(snow, edge, 0.04) };
            strip(-4., -1., 0., edge);
            strip(1., 4., 0., edge);
            strip(-1., 1., 0., tint);
            for side in [-1., 1.] {
                strip(side * 0.95, side * 0.99, 0.015, if (z / 3.) as i32 % 2 == 0 { ROSE } else { PAPER });
                strip(side * 0.86, side * 0.95, 0.012, mix(edge, snow, 0.5));
            }
            if fork(z + 1.5) {
                strip(-0.2, 0.2, 0.02, edge);
                let p = self.at(0., z);
                w.block(p + Vec3::Y * 0.5, vec3(3.4, 1., 3.1), rgb(0x4260a0));
                w.block(p + Vec3::Y * 1.08, vec3(3.6, 0.22, 3.1), PAPER);
                if n % 2 == 0 {
                    w.sign(p + Vec3::Y, 3., 5.5, "pine");
                }
            }
        }
        for j in 0..21 {
            let n = (self.z / 6.) as i32 + j - 1;
            let z = n as f32 * 6.;
            for side in [-1., 1.] {
                let p = self.at(side * (1.23 + 0.14 * (n as f32).sin()), z);
                if n % 7 == 3 && side < 0. && s.monster(n as u32, Species::SirSlush, p, 1., fx.time) {
                    continue;
                }
                if n % 10 == 6 && side > 0. && s.monster(1000 + n as u32, Species::Octorok, p, 0.93, fx.time) {
                    continue;
                }
                if n % 3 == 0 && s.textures.contains_key("fir") {
                    s.world.sign(p, 5., 5., "fir");
                } else if s.textures.contains_key("pine") {
                    s.world.sign(p, 3.8, 7.2, "pine");
                } else {
                    s.world.block(p + Vec3::Y, vec3(1., 3., 1.), edge);
                }
                // Stepped ridges with sloped ice faces and an unbroken snow cap.
                let ridge = |z: f32| {
                    let h = 5.4 + 2.8 * (z * 0.135).sin() + 1.7 * (z * 0.33).cos();
                    let p = self.at(side * 1.58, z);
                    [
                        p - Vec3::Y * 2.,
                        p + vec3(side * 1.8, h * 0.64, 0.),
                        p + vec3(side * 3.2, h, 0.),
                        p + vec3(side * 6., h + 0.25, 0.),
                    ]
                };
                let a = ridge(z);
                let b = ridge(z + 6.);
                for k in 0..3 {
                    let c = if k == 2 { snow } else { mix(edge, INK, if k == 1 { 0.1 } else { 0.36 }) };
                    s.world.face([a[k], b[k], b[k + 1], a[k]], c, "");
                    s.world.face([a[k + 1], b[k + 1], a[k], a[k]], mix(c, PAPER, 0.1), "");
                }
            }
        }
        for feat in self.course.iter().filter(|v| (-6.0..122.).contains(&(v.z - self.z))) {
            let p = self.at(feat.x, feat.z);
            let w = &mut s.world;
            match feat.kind {
                Flag | Arch => {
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
                Pine => w.sign(p, 3.45, 6.3, "pine"),
                Log => {
                    let wide = if feat.x == 0. { 14.3 } else { 9.6 };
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
                            vec3(0.42, 0.25, a.distance(b) + 0.09),
                            Quat::from_rotation_arc(Vec3::NEG_Z, (b - a).normalize()),
                            GOLD,
                            "",
                        );
                        w.block(a, vec3(0.3, 0.85, 0.3), INK);
                    }
                }
            }
        }
        if finish(m) - self.z < 120. {
            for j in 0..18 {
                s.world.block(
                    self.at((j as f32 - 8.5) / 9., finish(m)) + Vec3::Y * 3.8,
                    vec3(1., 0.88, 0.4),
                    if j % 2 == 0 { PAPER } else { INK },
                );
            }
        }
        for (j, &z) in self.rivals.iter().enumerate() {
            if !(-1.0..100.).contains(&(z - self.z)) {
                continue;
            }
            let side = if j == 1 { 1. } else { -1. };
            let x = if fork(z) { 0.57 * side } else { side * 0.57 + 0.24 * (z * 0.12 + j as f32).sin() };
            let p = self.at(x, z);
            if p.distance(trail) < 1.5 {
                continue;
            }
            s.object([Prop::Penguin, Prop::Goomba, Prop::Boo][j], p + Vec3::Y, 1.9, PI);
            s.world.block(p + Vec3::Y * 0.16, vec3(2.1, 0.17, 0.58), [ROSE, GOLD, ICE][j]);
        }
        if let Some(&[x, z, air]) = self.ghost.get((self.time * 10.) as usize) {
            let p = self.at(x, z) + Vec3::Y * (0.12 + air * (1. - air) * 9.);
            if p.distance(trail) > 1.8 && (-1.0..100.).contains(&(z - self.z)) {
                s.object(Prop::Penguin, p + Vec3::Y, 1.6, PI);
                s.world.block(p, vec3(2., 0.22, 0.6), VIOLET);
            }
        }
        let lift = self.air * (1. - self.air) * 10. + if self.rail > 0. { 0.56 } else { 0. };
        let p = trail + Vec3::Y * (0.18 + lift);
        let yaw = self.v * 0.22 + if self.air > 0. { TAU * self.spin } else { 0. };
        let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(-self.v * 0.14);
        let deck = if self.stun > 0. { ROSE } else { [GOLD, ICE, VIOLET][self.board] };
        s.world.solid(p, vec3(2.45, 0.17, 0.68), rot, deck, "");
        for side in [-1., 1.] {
            s.world.solid(
                p + rot * vec3(side * 1.26, 0.09, 0.),
                vec3(0.38, 0.16, 0.63),
                rot * Quat::from_rotation_z(side * 0.36),
                INK,
                "",
            );
        }
        s.world.block(trail + Vec3::Y * 0.06, vec3(1.75, 0.024, 0.42), edge);
        s.actor(
            p + Vec3::Y * 0.075,
            if self.tuck > 0. { 1.34 } else { 1.96 },
            rot * Quat::from_rotation_y(2.6),
            if self.air > 0. { 1. - self.air } else { 0. },
        );
        let f = s.world.front();
        if self.lead < 28. {
            for j in 0..28 {
                f.disc(j as f32 * 25., 300. + self.lead * 1.6 + (fx.time * 9. + j as f32).sin() * 7., 23., rgb(0x9ac5f5));
            }
        }
        bar(f, PEAKS[m], fx.score, 0);
        label(f, 515, 10, &format!("{}M", (finish(m) - self.z).max(0.) as u32), 2, ICE);
        rect(f, 0, 32, (640. * self.z / finish(m)) as i32, 4, GOLD);
        if !self.started {
            for j in 0..3 {
                let r = mountain(j);
                panel(f, r, if j == m { GOLD } else { ICE });
                label(f, r.center().0, 74, PEAKS[j], 2, if j == m { GOLD } else { PAPER });
                label(
                    f,
                    r.center().0,
                    94,
                    &format!(
                        "{}M  {}",
                        finish(j),
                        if self.medals & (1 << j) != 0 { "CLEARED" } else { ["EASY", "MEDIUM", "HARD"][j] }
                    ),
                    1,
                    ICE,
                );
            }
            button(f, BOARD, &format!("< {} >", BOARDS[self.board]), deck);
            label(
                f,
                153,
                225,
                if self.until > 0. { self.banner } else { ["QUICK TURNS", "FASTER TUCK", "EXTRA HANG TIME"][self.board] },
                1,
                PAPER,
            );
            label(f, 320, 264, "HOLD A SIDE TO RACE", 2, GOLD);
            hint(f, "HOLD BOTH TO TUCK   /   RELEASE TO JUMP");
        } else {
            rect(f, 0, 281, 640, 39, with_alpha(INK, 202));
            label(f, 120, 293, &format!("{} / 4", self.rank()), 2, GOLD);
            label(f, 320, 293, &format!("SNOW  {}M", self.lead.max(0.) as i32), 2, if self.lead < 24. { ROSE } else { PAPER });
            label(f, 504, 293, &format!("{:.1} S", self.time), 2, ICE);
            let warning = self
                .course
                .iter()
                .any(|p| p.kind == Log && (0.0..34.).contains(&(p.z - self.z)) && (p.x == 0. || p.x * self.x > 0.));
            let prompt = if self.tuck > 0.08 {
                "RELEASE TO JUMP"
            } else if warning && self.air == 0. {
                "HOLD BOTH THEN RELEASE"
            } else if (53.0..103.).contains(&(self.z % 300.)) {
                if express(self.z, m) < 0. {
                    "LEFT SHORTCUT  /  RIGHT RAIL"
                } else {
                    "LEFT RAIL  /  RIGHT SHORTCUT"
                }
            } else if self.time < self.until {
                self.banner
            } else {
                ""
            };
            if !prompt.is_empty() {
                label(f, 320, 55, prompt, 2, GOLD);
            }
            if self.combo > 1 {
                label(f, 94, 54, &format!("X{}", self.combo), 2, ICE);
            }
        }
    }
}
