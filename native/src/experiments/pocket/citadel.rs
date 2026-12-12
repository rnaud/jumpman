use super::*;
impl Breaker {
    pub(super) fn draw(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        let c = if self.bonus { GOLD } else { [GOLD, ICE, ROSE, VIOLET][self.world()] };
        let sky = if self.bonus { "wdw" } else { ["bits", "clouds", "bitfs", "wdw"][self.world()] };
        if !scene.sky(f, sky, 0, 320, (fx.time * 7.) as i32) {
            keep(f, c, fx.time);
        }
        rect(f, 0, 273, 640, 47, with_alpha(INK, 180));
        rect(f, 96, 33, 448, 240, with_alpha(INK, 175));
        for x in [90, 544] {
            rect(f, x, 33, 6, 240, mix(INK, c, 0.5));
            f.vline(x + 3, 33, 240, PAPER);
            for y in [52, 118, 184, 255] {
                jewel(f, x + 3, y, 7, c);
            }
        }
        if self.warps() {
            for x in [93, 547] {
                rect(f, x - 5, 155, 11, 60, VIOLET);
                for n in 0..5 {
                    rect(f, x - 3, 155 + (n * 12 + (fx.time * 35.) as i32) % 58, 7, 3, PAPER);
                }
                for y in [155, 215] {
                    jewel(f, x, y, 6, VIOLET);
                }
            }
        }
        if self.bumpers() {
            for x in [198, 442] {
                f.disc(x as f32, 194., 18., INK);
                f.disc(x as f32, 194., 16., ICE);
                f.disc(x as f32, 194., 13., mix(INK, ICE, 0.34));
                if !scene.draw(f, "blue-shell", R::new(x - 12, 182, 24, 24)) {
                    jewel(f, x, 194, 10, ICE);
                }
            }
        }
        for (index, b) in self.blocks.iter().enumerate() {
            let (x, y) = (b.x as i32, b.y as i32);
            let tint = if b.flash > 0. {
                PAPER
            } else {
                match b.kind {
                    0 => c,
                    1 if b.hp == 2 => ICE,
                    1 => rgb(0x7684ab),
                    2 => GOLD,
                    _ => ROSE,
                }
            };
            let r = R::new(x - b.w as i32 / 2, y - b.h as i32 / 2, b.w as i32, b.h as i32);
            if b.kind == 3 {
                // Frame the guardian with a moving health arc and armored flanks.
                let edge = if b.flash > 0. { PAPER } else { ROSE };
                for side in [-1, 1] {
                    for k in 0..6 {
                        let w = 23 - k * 3;
                        rect(
                            f,
                            x + side * (25 + k * 3) - w / 2,
                            y - 16 + k * 5,
                            w,
                            5,
                            if k % 2 == 0 { edge } else { mix(edge, GOLD, 0.65) },
                        );
                    }
                    jewel(f, x + side * 46, y - 13, 7, GOLD);
                }
                f.disc(b.x, b.y, 26., edge);
                f.disc(b.x, b.y, 24., INK);
                f.disc(b.x, b.y, 20., mix(edge, INK, 0.57));
                rect(f, x - 46, y + 20, 92, 5, INK);
                rect(f, x - 45, y + 21, 90 * b.hp / self.max_hp(), 3, GOLD);
            } else if matches!(b.kind, 0 | 2 | 5) {
                // Keep the silhouettes exposed. A narrow plinth marks the contact width.
                let y0 = y + r.h / 2 - 3;
                rect(f, r.x, y0, r.w, 4, INK);
                rect(f, r.x + 1, y0, r.w - 2, 2, tint);
                for dx in [-1, 1] {
                    rect(f, x + dx * (r.w / 2 - 1), y0 - 4, 2, 5, tint);
                }
                if b.kind == 0 {
                    f.disc(b.x, b.y - 2., 12., with_alpha(mix(c, PAPER, 0.34), 146));
                    f.disc(b.x, b.y - 2., 10., with_alpha(mix(c, PAPER, 0.64), 130));
                } else {
                    f.disc(b.x, b.y, 13., mix(tint, INK, 0.34));
                    f.disc(b.x, b.y, 11., INK);
                }
            } else {
                panel(f, r, tint);
                f.rect(r.inflate(-3), mix(tint, INK, 0.48));
            }
            match b.kind {
                0 => {
                    let model = match (b.home as i32 / 48 + y / 28 + self.wave as i32) % 3 {
                        0 => scene.foe(
                            index as u32,
                            if self.world() == 1 { Species::Snippet } else { Species::Grublin },
                            b.x,
                            b.y + 9.,
                            8.8,
                            fx.time,
                        ),
                        1 => scene.foe(index as u32, Species::Octorok, b.x, b.y + 9., 10.6, fx.time),
                        _ => false,
                    };
                    if !model && !scene.prop(Prop::Goomba, b.x, b.y, 25., 0.2 * (fx.time * 3. + b.x).sin()) {
                        imp(f, x, y, 2, tint);
                    }
                }
                1 => {
                    scene.draw(f, "stone", r.inflate(-3));
                    scene.prop(Prop::Thwomp, b.x, b.y, 23., 0.);
                    for i in [-14, 14] {
                        f.disc((x + i) as f32, y as f32, 2., tint)
                    }
                    if b.hp == 1 {
                        f.line(((x - 5) as f32, (y + 8) as f32), ((x + 5) as f32, (y - 8) as f32), INK)
                    }
                }
                2 => {
                    if !scene.prop(Prop::Star, b.x, b.y, 22., 0.6 * (fx.time * 3.).sin()) {
                        star(f, x, y, 10, GOLD)
                    }
                }
                5 => {
                    if !scene.prop(Prop::Bomb, b.x, b.y, 22., 0.24) {
                        label(f, x, y - 7, "!", 2, ROSE);
                    }
                    star(f, x + 5, y - 11, 3 + (fx.time * 9.) as i32 % 3, GOLD);
                }
                4 => {
                    scene.draw(f, "crate", r.inflate(-2));
                    if b.hp == 1 {
                        for j in -2..=2 {
                            f.line(((x + j * 9) as f32, (y - 6) as f32), ((x + j * 9 + 6) as f32, (y + 6) as f32), INK);
                        }
                    }
                }
                _ => {
                    let species = match self.wave {
                        3 => Species::Bigbutt,
                        6 => Species::Wolfos,
                        9 => Species::SirSlush,
                        _ => Species::Octorok,
                    };
                    if !scene.foe(index as u32, species, b.x, b.y + 16., if self.wave == 12 { 19. } else { 16. }, fx.time)
                        && !scene.prop(Prop::Boo, b.x, b.y, 43., 0.)
                    {
                        imp(f, x, y, 4, ROSE);
                    }

                    label(f, 590, 176, &format!("{} HP", b.hp), 1, GOLD)
                }
            }
        }
        if self.shield > 0 {
            rect(f, 97, 269, 446, 3, ICE);
        }
        if self.target > 0. {
            for (start, _, end) in self.attack() {
                for j in 0..17 {
                    let t = j as f32 / 17.;
                    f.disc(start + (end - start) * t, 100. + 153. * t, 2., ROSE);
                }
                rect(f, end as i32 - 10, 245, 20, 8, ROSE);
                label(f, end as i32, 228, "!", 2, GOLD);
            }
        }
        for d in &self.drops {
            let (x, y) = (d.x as i32, d.y as i32);
            let c = if d.bad { ROSE } else { GOLD };
            f.disc(d.x, d.y, 10., c);
            if !scene.draw(f, if d.bad { "red-shell" } else { "star" }, R::new(x - 8, y - 8, 16, 16)) {
                label(f, x, y - 6, if d.bad { "!" } else { "+" }, 2, INK);
            }
        }
        for b in &self.balls {
            for j in (0..6).rev() {
                let t = j as f32 * 3.;
                f.disc(b.x - b.vx * t, b.y - b.vy * t, 5. - t * 0.24, with_alpha(GOLD, 255 - j * 38))
            }
            f.disc(b.x, b.y, 3.7, PAPER);
        }
        let x = self.paddle as i32;
        let w = self.width() as i32;
        panel(f, R::new(x - w, 258, 2 * w, 10), ICE);
        rect(f, x - w + 3, 259, w * 2 - 6, 3, PAPER);
        if !scene.player(self.paddle - 24., 258., 39., 0.48, 0., 0.) {
            hero(f, x, 274, 2, GOLD);
        }
        scene.draw(f, "tile", R::new(x - w + 3, 262, 2 * w - 6, 5));
        if self.ready {
            if !scene.draw(f, "star", R::new(x - 9, 240, 18, 18)) {
                star(f, x, 249, 7, GOLD);
            }
            let dy = -(1. - self.aim * self.aim).sqrt();
            for j in 1..=27 {
                let t = j as f32 * 8.;
                let (px, py) = (self.paddle + t * self.aim, PAD - 6. + t * dy);
                if self.blocks.iter().any(|b| (b.x - px).abs() < b.w / 2. + 5. && (b.y - py).abs() < b.h / 2. + 5.)
                    || self.bumpers() && [198., 442.].into_iter().any(|x| (px - x).hypot(py - 194.) < 22.)
                {
                    star(f, px as i32, py as i32, 5, GOLD);
                    break;
                }
                f.disc(px, py, 2., if j % 3 == (fx.time * 9.) as i32 % 3 { GOLD } else { PAPER });
            }
            if !self.started {
                for j in 0..3 {
                    let r = tab(j);
                    let active = self.event == EVENTS[j];
                    let color = if active { GOLD } else { PAPER };
                    panel(f, r, color);
                    label(f, r.center().0, r.y + 9, MODES[j], 2, color);
                    label(f, r.center().0, r.y + 32, &format!("{:06}", self.records[j]), 1, ICE);
                    if active {
                        rect(f, r.x, r.y, 4, r.h, GOLD);
                    }
                }
            }
            if self.anchor.is_none() {
                let msg = if self.bonus {
                    "FREE SERVE"
                } else if !self.started {
                    ["12 WAVES", "4 BOSSES", "90 SECONDS"][self.event as usize]
                } else if self.wave % 3 == 0 {
                    ["DODGE", "CROSS", "FAN", "GAPS"][self.world()]
                } else {
                    "TAP TO FIRE"
                };
                label(f, if self.aim >= 0. { 224 } else { 416 }, 218, msg, 2, GOLD);
            }
            hint(
                f,
                if self.bonus {
                    if self.event == Event::Blitz {
                        "ONE SERVE   /   CLEAR FOR 10 SECONDS"
                    } else {
                        "ONE SERVE   /   CLEAR FOR A HEART"
                    }
                } else if !self.started {
                    "DRAG TO AIM   /   RELEASE TO SERVE"
                } else if matches!(self.wave, 2 | 5 | 8 | 11) {
                    "BREAK THE STAR AT 3X FOR A VAULT"
                } else if self.warps() && self.bumpers() {
                    "WARP RAILS AND BUMPERS"
                } else if self.warps() {
                    "VIOLET RAILS WARP TO THE OTHER SIDE"
                } else if self.bumpers() {
                    "BANK OFF THE BLUE BUMPERS"
                } else {
                    "BREAK BOMBS TO BLAST A CLUSTER"
                },
            );
        } else if self.bonus {
            label(f, 320, 291, &format!("VAULT   /   {} SECONDS", (12. - self.elapsed).ceil() as i32), 2, GOLD);
        } else if self.combo > 1 {
            label(f, 320, 291, &format!("{}X COMBO", self.combo), 2, GOLD)
        } else if self.vault {
            label(f, 320, 291, "SECRET DOOR OPEN", 2, GOLD)
        }
        if !self.ready && !self.bonus {
            let status = if self.charge >= CHARGE {
                "SWIPE UP FOR YOUR SKILL"
            } else if self.focus > 0. {
                "SLOW TIME"
            } else if self.wings > 0. {
                "WIDE PADDLE"
            } else if self.tilt > 0. {
                "SHRUNK"
            } else if self.rush > 0. {
                "DOUBLE HIT"
            } else {
                self.synergy()
            };
            if self.combo <= 1 && !self.vault {
                label(f, 320, 291, if status.is_empty() { "DRAG TO STEER   /   CATCH GOLD" } else { status }, 2, ICE);
            }
        }
        if let Some(b) = self.blocks.iter().find(|b| b.kind == 3) {
            label(f, 590, 114, "PHASE", 1, PAPER);
            label(f, 590, 130, &self.phase.to_string(), 3, ROSE);
            rect(f, 564, 162, 52, 6, INK);
            rect(f, 564, 162, 52 * b.hp / self.max_hp(), 6, ROSE);
        }
        bar(
            f,
            &format!("{}  {}/12", WAVES[self.wave - 1].0, self.wave),
            fx.score,
            if self.event == Event::Blitz { 0 } else { self.lives },
        );
        if self.event == Event::Blitz {
            label(f, 519, 10, &format!("{} SEC", self.clock.ceil() as u32), 2, if self.clock < 15. { ROSE } else { ICE });
        }
        let (name, desc) = talent(fx.hero);
        let full = self.charge >= CHARGE;
        let color = if full { GOLD } else { ICE };
        panel(f, CAST, color);
        label(f, 590, 201, name, 2, color);
        rect(f, 560, 223, 60, 6, INK);
        rect(f, 560, 223, 60 * self.charge as i32 / CHARGE as i32, 6, color);
        label(f, 590, 239, if full { "SWIPE UP" } else { "SKILL" }, 1, color);
        if self.ready && !self.started {
            rect(f, 554, 64, 74, 42, with_alpha(INK, 190));
            label(f, 590, 68, "SKILL", 1, ICE);
            let (a, b) = desc.split_once(' ').unwrap_or((desc, ""));
            label(f, 590, 82, a, 1, PAPER);
            label(f, 590, 94, b, 1, PAPER);
        }
        for (j, &n) in self.powers.iter().enumerate() {
            if n > 0 && !scene.draw(f, ICONS[j], R::new(38, 67 + j as i32 * 24, 24, 24)) {
                jewel(f, 50, 79 + j as i32 * 24, 9, POWERS[j].2)
            }
        }
        if self.choosing {
            scene.clear();
            rect(f, 0, 33, 640, 287, with_alpha(INK, 207));
            label(f, 320, 69, "PICK A POWER", 3, GOLD);
            for (j, id) in self.choices().into_iter().enumerate() {
                let (name, info, color) = POWERS[id];
                let r = card(j);
                let x = r.center().0;
                panel(f, r, color);
                if !scene.draw(f, ICONS[id], R::new(x - 22, 120, 44, 44)) {
                    jewel(f, x, 144, 17, color);
                }
                label(f, x, 173, name, 2, color);
                label(f, x, 201, info, 1, PAPER);
            }
            for (j, id) in self.choices().into_iter().enumerate() {
                let pair = [2, 5, 0, 6, 4, 1, 3, 7][id];
                let desc = if id == pair {
                    String::new()
                } else if self.powers[pair] > 0 {
                    format!(
                        "EVOLVE  {}",
                        ["FIRESTORM", "PHANTOM FORK", "FIRESTORM", "ICE WALL", "", "PHANTOM FORK", "ICE WALL", ""][id]
                    )
                } else {
                    format!("PAIR WITH {}", POWERS[pair].0)
                };
                label(f, card(j).center().0, 242, &desc, 1, ICE);
            }
            hint(f, "PAIR POWERS TO EVOLVE   /   TAP ONE");
        }
    }
}
