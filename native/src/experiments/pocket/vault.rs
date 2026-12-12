use super::*;

// A turn advances all riders, recordings and sentries on the same clock.
fn at(p: Pos) -> Vec3 {
    vec3((p.0 - 4) as f32, 0., (p.1 - 2) as f32 * 1.2)
}
impl Vault {
    pub(super) fn draw(&self, f: &mut Fb, fx: &Fx, s: &mut Scene) {
        let t = self.route.len() - 1;
        let glow = COLORS[self.level % 3];
        gradient(f, 0, 320, INK, mix(INK, glow, 0.5));
        s.sky(f, ["bbh", "wdw", "bits"][self.level % 3], 0, 320, 120 * self.level as i32);
        rect(f, 0, 0, 640, 320, with_alpha(INK, 98));
        if self.map {
            label(f, 320, 20, "THE NINE VAULTS", 3, GOLD);
            for j in 0..9 {
                let r = door(j);
                let unlocked = self.unlocked(j);
                let color = if self.medals & (1 << j) != 0 {
                    GOLD
                } else if self.cleared & (1 << j) != 0 {
                    ICE
                } else if unlocked {
                    PAPER
                } else {
                    rgb(0x817e9a)
                };
                panel(f, r, color);
                label(f, r.center().0, r.y + 11, NAMES[j], 2, color);
                let desc = if !unlocked {
                    ["", "NEED 1", "NEED 2", "NEED 2", "NEED 3 + 4", "NEED 3 + 4", "NEED 1", "NEED 7", "NEED 5 + 6 + 8"][j]
                } else if self.medals & (1 << j) != 0 {
                    "GOLD"
                } else if self.cleared & (1 << j) != 0 {
                    "CLEARED"
                } else {
                    "ENTER"
                };
                label(f, r.center().0, r.y + 33, &format!("{}   /   {}", j + 1, desc), 1, color);
            }
            hint(f, "TAP A VAULT   /   BEAT PAR FOR GOLD");
            return;
        }
        s.world.view = Some((
            Transform::from_xyz(0., 14., 10.).looking_at(Vec3::new(0., 0.17, 0.), Vec3::Y),
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::Fixed { width: 640. / 46., height: 320. / 46. },
                ..OrthographicProjection::default_3d()
            }),
        ));
        let u = ((fx.time - self.last_step) * 6.8).clamp(0., 1.);
        let move_to = |path: &[Pos]| {
            let b = t.min(path.len() - 1);
            let a = t.saturating_sub(1).min(path.len() - 1);
            at(path[a]).lerp(at(path[b]), u)
        };
        let stone = mix(rgb(0x4d548c), glow, 0.28);
        for i in 0..45 {
            let p = (i % 9, i / 9);
            let c = cell(self.level, p);
            let a = at(p);
            let w = &mut s.world;
            if c == b'#' {
                if [(0, 1), (1, 0), (-1, 0), (0, -1)].iter().any(|&(x, y)| cell(self.level, (p.0 + x, p.1 + y)) != b'#') {
                    let h = if p.1 == 0 { 0.67 } else { 0.13 };
                    w.solid(a + Vec3::Y * (h - 0.57), vec3(0.99, 1.14, 1.19), Quat::IDENTITY, rgb(0x424267), "stone");
                    w.solid(a + Vec3::Y * h, vec3(0.96, 0.06, 1.16), Quat::IDENTITY, rgb(0x735782), "stone");
                    if i % 4 == 0 && cell(self.level, (p.0, p.1 - 1)) == b'#' {
                        w.block(a + Vec3::Y * (h + 0.16), vec3(0.26, 0.27, 0.26), INK);
                        w.block(a + Vec3::Y * (h + 0.3), vec3(0.44, 0.09, 0.44), GOLD);
                        let q = a + Vec3::Y * (h + 0.32);
                        let x = Vec3::X * 0.35;
                        let y = vec3(0., 0.75, -0.64);
                        w.face(
                            [q - x + y, q + x + y, q + x, q - x],
                            rgb(0xff9e29),
                            ["flame0", "flame1", "flame2", "flame3"][(fx.time * 10.) as usize % 4],
                        );
                    }
                }
                continue;
            }
            if c == b'~' {
                w.block(a - Vec3::Y * 0.41, vec3(1., 0.07, 0.16), GOLD);
                continue;
            }
            w.block(a - Vec3::Y * 0.68, vec3(0.985, 1.28, 1.18), mix(INK, stone, 0.57));
            w.block(a - Vec3::Y * 0.045, vec3(0.98, 0.09, 1.18), if i % 2 == 0 { stone } else { mix(stone, PAPER, 0.15) });
            w.solid(a + Vec3::Y * 0.012, vec3(0.88, 0.024, 1.08), Quat::IDENTITY, mix(stone, PAPER, 0.82), "stone");
            if c == b'S' {
                w.solid(a + Vec3::Y * 0.04, vec3(0.78, 0.024, 0.8), Quat::IDENTITY, PAPER, "tile");
            }
            for side in [-1., 1.] {
                let sx = side * 0.4;
                w.block(a + vec3(sx, 0.04, 0.48), vec3(0.064, 0.026, 0.064), glow);
                w.block(a + vec3(sx, 0.04, -0.48), vec3(0.064, 0.026, 0.064), glow);
            }
            let (x, y) = xy(p);
            match c {
                b'A'..=b'C' | b'a'..=b'c' => {
                    let j = (c.to_ascii_uppercase() - b'A') as usize;
                    let col = COLORS[j];
                    let open = self.open(j, t);
                    w.block(a + Vec3::Y * 0.06, vec3(0.89, 0.08, 1.02), col);
                    if c.is_ascii_lowercase() && !open {
                        for n in -2..=2 {
                            w.block(a + vec3(n as f32 * 0.19, 0.49, 0.), vec3(0.095, 0.92, 0.19), col);
                        }
                        w.block(a + Vec3::Y * 0.94, vec3(0.99, 0.12, 0.22), INK);
                    } else {
                        w.block(a + Vec3::Y * 0.11, vec3(0.71, 0.04, 0.81), INK);
                    }
                    if p != self.here() {
                        let text = if !open && !self.echoes[j].is_empty() {
                            (self.echoes[j].len() - 1 - t).to_string()
                        } else {
                            (c.to_ascii_uppercase() as char).to_string()
                        };
                        let dy = if c.is_ascii_lowercase() && !open { 10 } else { 0 };
                        rect(w.front(), x - 10, y - 6 - dy, 20, 19, INK);
                        label(w.front(), x, y - 4 - dy, &text, 2, col);
                    }
                }
                b'$' => {
                    w.block(a + Vec3::Y * 0.07, vec3(0.74, 0.1, 0.74), GOLD);
                    if !self.clear {
                        s.object(Prop::Star, a + Vec3::Y * (0.63 + 0.08 * (fx.time * 3.).sin()), 0.94, fx.time * 1.7);
                    }
                }
                b'+' if !self.treasure => jewel(w.front(), x, y, 11, GOLD),
                _ => {}
            }
        }
        if let Some(dest) = self.ferry(t) {
            let p = at(self.ferry(t.saturating_sub(1)).unwrap()).lerp(at(dest), u);
            s.world.block(p - Vec3::Y * 0.11, vec3(0.98, 0.24, 1.12), GOLD);
            s.world.solid(p + Vec3::Y * 0.03, vec3(0.82, 0.04, 0.92), Quat::IDENTITY, PAPER, "crate");
            let (x, y) = xy(self.ferry(t + 1).unwrap());
            label(s.world.front(), x, y + 13, "NEXT", 1, GOLD);
        }
        for (j, path) in self.echoes.iter().enumerate() {
            if path.is_empty() {
                continue;
            }
            for &p in path.iter().take(t) {
                s.world.block(at(p) + vec3(j as f32 * 0.14 - 0.14, 0.11, 0.), Vec3::splat(0.087), COLORS[j]);
            }
            let p = move_to(path) + vec3(-0.18, 0.47, 0.);
            s.object(Prop::Boo, p, 0.64, 0.35);
            s.world.block(p - Vec3::Y * 0.27, vec3(0.6, 0.05, 0.47), COLORS[j]);
        }
        if let Some(p) = self.guard(t) {
            let a = at(self.guard(t.saturating_sub(1)).unwrap()).lerp(at(p), u);
            let (x, y) = xy(self.guard(t + 1).unwrap());
            label(s.world.front(), x, y - 6, "!", 2, ROSE);
            if !s.monster(1, if self.level % 2 == 0 { Species::Grublin } else { Species::Octorok }, a, 0.26, fx.time) {
                s.object(Prop::Goomba, a + Vec3::Y * 0.42, 0.88, 0.);
            }
        }
        let p = move_to(&self.route);
        let prev = self.route[t.saturating_sub(1)];
        let dir = (self.here().0 - prev.0) as f32;
        s.actor(p + Vec3::Y * (0.12 + 0.94 * u * (1. - u)), 1.03, Quat::from_rotation_y(dir * 0.8), if u < 1. { u } else { 0. });
        s.world.block(p + Vec3::Y * 0.105, vec3(0.56, 0.04, 0.51), ROSE);
        // A sentinel watches from the floating ledge outside the playable grid.
        let ledge = vec3(5.52, 0., -2.1);
        s.world.block(ledge - Vec3::Y * 0.27, vec3(1.32, 0.46, 1.24), stone);
        if !s.monster(3, Species::Grublin, ledge, 0.28, fx.time) {
            s.object(Prop::Goomba, ledge + Vec3::Y * 0.48, 0.91, 0.);
        }
        let plate = (b'A'..=b'C').contains(&cell(self.level, self.here()));
        let f = s.world.front();
        bar(f, &format!("{}  {}/9", NAMES[self.level], self.level + 1), fx.score, 0);
        label(f, 513, 12, &format!("{} / {} PAR", self.moves, PAR[self.level] + 6 * self.treasure as usize), 1, ICE);
        for (r, name, c) in [
            (MAP, "MAP", ICE),
            (RESET, "RESET", PAPER),
            (UNDO, "UNDO", PAPER),
            (RECORD, "RECORD", if plate { GOLD } else { ICE }),
            (WAIT, "WAIT", PAPER),
        ] {
            button(f, r, name, c);
        }
        hint(
            f,
            if self.clear {
                "STAR TAKEN   /   TAP FOR THE MAP"
            } else if plate {
                "TAP RECORD TO LEAVE AN ECHO"
            } else if fx.time < self.until {
                self.notice
            } else if self.ferry(t).is_some() {
                "WAIT TO RIDE   /   STEP ONTO NEXT"
            } else if self.echoes[0].is_empty() {
                "SWIPE TO A PLATE   /   RECORD YOUR ROUTE"
            } else {
                "OPEN MATCHING GATES   /   REACH THE STAR"
            },
        );
    }
}
