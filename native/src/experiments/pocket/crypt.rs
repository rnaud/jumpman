use super::*;
fn element(c: u8) -> (&'static str, Rgba) {
    match c {
        b'r' => ("FIRE", ROSE),
        b'b' => ("ICE", ICE),
        b'v' => ("STORM", VIOLET),
        _ => ("", PAPER),
    }
}
fn medal(f: &mut Fb, x: i32, y: i32, bits: u8) {
    for j in 0..3 {
        let cx = x + 18 * (j - 1);
        let color = if bits & (1 << j) != 0 { GOLD } else { rgb(0x615d77) };
        star(f, cx, y, 6, color);
    }
}

impl Dungeon {
    pub(super) fn draw(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        let zone = self.floor / 3;
        let lava = [rgb(0xff9048), ICE, VIOLET, ROSE][zone];
        if !scene.sky(f, ["bitfs", "ccm", "bbh", "bidw"][zone], 0, 320, 170 * self.floor as i32) {
            gradient(f, 0, 270, INK, mix(INK, lava, 0.52));
            gradient(f, 270, 50, lava, INK);
        }
        rect(f, 0, 32, 640, 288, with_alpha(INK, 95));
        // Keep atmospheric motion in the margins, away from the trace.
        for j in 0..42 {
            let x = j * 17;
            let h = 44 + (j * 43) % 36;
            f.poly(&[(x as f32 - 14., 30.), (x as f32, h as f32), (x as f32 + 14., 30.)], with_alpha(INK, 130));
            let drift = (j * 47 + (fx.time * if zone == 1 { -15. } else { 17. }) as i32).rem_euclid(232);
            star(f, x, 270 - drift, 1 + j % 2, with_alpha(lava, 162));
        }
        rect(f, 0, 285, 640, 35, with_alpha(INK, 210));
        if self.map {
            self.atlas(f);
            return;
        }
        let room = &ROOMS[self.floor];
        let preview = if !self.dash && self.path.len() > 1 { Some(self.forecast(fx.hero)) } else { None };
        let after = preview.as_ref().map_or(self, |(p, _)| p);
        if self.boss > 0 {
            let species = [Species::Bigbutt, Species::SirSlush, Species::Wolfos, Species::Octorok][zone];
            let (name, color) = element(self.weakness());
            f.disc(570., 78., 29., INK);
            f.ring(570., 78., 27., 2., color);
            if !scene.foe(51, species, 570., 97., 17., fx.time) {
                scene.prop([Prop::Thwomp, Prop::Penguin, Prop::Boo, Prop::Bomb][zone], 570., 78., 42., 0.);
            }
            label(f, 570, 105, &format!("{} X{}", name, if zone == 3 { 3 } else { 2 }), 1, color);
            rect(f, 530, 116, 80, 5, INK);
            rect(f, 530, 116, 80 * self.boss / room.boss, 5, ROSE);
            rect(f, 530, 116, 80 * after.boss / room.boss, 5, color);
        } else {
            for j in 0..6 {
                f.ring(570., (34 + j * 6) as f32, 4., 1.5, rgb(0x797498));
            }
            f.disc(570., 83., 22. + (fx.time * 4.).sin() * 2., with_alpha(GOLD, 42));
            if !scene.prop(Prop::Star, 570., 83., 33., (fx.time * 1.8).sin()) {
                jewel(f, 570, 83, 13, GOLD);
            }
            label(
                f,
                570,
                110,
                if after.relic {
                    "STAR TAKEN"
                } else if self.risk {
                    "STAR REQUIRED"
                } else {
                    "BONUS STAR"
                },
                1,
                GOLD,
            );
        }
        bar(f, &format!("{}  {}/{}", room.name, self.stage + 1, self.event.length()), fx.score, self.hp);
        label(f, 303, 13, EVENTS[self.event as usize], 1, lava);
        panel(f, R::new(124, 35, 392, 248), lava);
        for x in [124, 515] {
            for y in [39, 279] {
                jewel(f, x, y, 5, lava);
            }
        }
        for (j, &c) in self.tiles.iter().enumerate() {
            let (x, y) = xy(j);
            let selected = self.path.contains(&j);
            let tint = if selected {
                ICE
            } else if j % 2 == j / 8 % 2 {
                mix(rgb(0x535674), lava, 0.15)
            } else {
                mix(rgb(0x33365a), lava, 0.12)
            };
            let r = R::new(x - 23, y - 23, 46, 46);
            f.rect(r, mix(INK, tint, 0.64));
            if scene.draw(f, "stone", r) {
                f.rect(r, with_alpha(mix(INK, tint, 0.55), 206));
            }
            f.hline(x - 22, y - 22, 44, tint);
            if self.marked(j) && c != b'#' {
                f.frame(r, ROSE);
                f.frame(r.inflate(-1), ROSE);
                label(f, x + 15, y - 18, "!", 1, ROSE);
            }
            if selected {
                f.frame(r, ICE)
            }
            if let Some(k) = TYPES.iter().position(|&t| t == c) {
                let col = HUES[k];
                f.rect(r.inflate(-2), with_alpha(col, if selected { 155 } else { 83 }));
                f.hline(x - 18, y + 18, 36, col);
                f.hline(x - 17, y + 19, 34, col);
                let species = [
                    [Species::Grublin, Species::Octorok, Species::Snippet],
                    [Species::Grublin, Species::SirSlush, Species::Octorok],
                    [Species::Grublin, Species::Octorok, Species::Bat],
                    [Species::Bigbutt, Species::Octorok, Species::Snippet],
                ][zone][k];
                let xf = x as f32;
                let yf = y as f32 + 1.4 * (fx.time * 3. + j as f32).sin();
                if !scene.foe(j as u32, species, xf, yf + 15., [11., 12., 11.][k], fx.time)
                    && !scene.prop([Prop::Goomba, Prop::Penguin, Prop::Boo][k], xf, yf, 32., 0.28 * (fx.time * 2. + xf).sin())
                {
                    imp(f, x, y, 3, col);
                }
                // Redundant silhouettes for players who cannot separate the hues.
                match k {
                    0 => f.poly(
                        &[
                            ((x - 19) as f32, (y - 10) as f32),
                            ((x - 15) as f32, (y - 19) as f32),
                            ((x - 11) as f32, (y - 10) as f32),
                        ],
                        col,
                    ),
                    1 => f.ring((x - 15) as f32, (y - 14) as f32, 4., 2., col),
                    _ => jewel(f, x - 15, y - 14, 5, col),
                }
                if preview.is_some() && !TYPES.contains(&after.tiles[j]) {
                    f.frame(r.inflate(-2), GOLD);
                } else if near(j, after.pos) && !selected {
                    label(f, x + 15, y - 18, "!", 2, ROSE);
                }
            }
            match c {
                b'*' => {
                    f.disc(x as f32, y as f32, 19., mix(GOLD, INK, 0.4));
                    f.ring(x as f32, y as f32, 19., 1.6, GOLD);
                    if !scene.prop(Prop::Star, x as f32, y as f32, 32., 0.69 * (fx.time * 2.).sin()) {
                        star(f, x, y, 15, GOLD);
                    }
                    star(f, x + 14, y - 12, 3 + (fx.time * 7.) as i32 % 4, PAPER);
                }
                b'P' | b'|' => {
                    let green = rgb(0x83ff96);
                    f.rect(r.inflate(-4), INK);
                    if c == b'P' {
                        f.ring(x as f32, y as f32, 15., 2.5, green);
                        jewel(f, x, y, 10, green);
                    } else {
                        for i in -2..=2 {
                            rect(f, x + 7 * i - 1, y - 16, 3, 32, green);
                        }
                        jewel(f, x, y, 8, GOLD);
                    }
                }
                b'%' => {
                    scene.draw(f, "crate", r.inflate(-2));
                    f.rect(r.inflate(-3), with_alpha(INK, 90));
                    for &(a, b, u, v) in &[(-4, -21, 6, -8), (6, -8, -7, 6), (-7, 6, 1, 21), (6, -8, 21, 3)] {
                        for d in -2..=2 {
                            f.line(
                                ((x + a + d) as f32, (y + b) as f32),
                                ((x + u + d) as f32, (y + v) as f32),
                                if d.abs() == 2 { INK } else { GOLD },
                            );
                        }
                    }
                }
                b'O' => {
                    f.disc(x as f32, y as f32, 21., INK);
                    for i in 0..3 {
                        let a = (fx.time * 12. + i as f32 * 6.) % 18.;
                        f.ring(x as f32, y as f32, 20. - a, 2.5, [VIOLET, ICE, PAPER][i]);
                    }
                    label(f, x, y - 4, "WARP", 1, PAPER);
                }
                b'^' => {
                    let live = self.steps % 2 == 0;
                    let col = if live { ROSE } else { ICE };
                    f.rect(r.inflate(-3), mix(INK, col, 0.28));
                    if !scene.draw(f, "thunder-bolt", R::new(x - 13, y - 18, 26, 26)) {
                        star(f, x, y - 5, 10, col);
                    }
                    label(f, x, y + 10, if live { "LIVE" } else { "SAFE" }, 1, col);
                }
                b'G' => {
                    scene.draw(f, "crate", R::new(x - 16, y - 10, 32, 23));
                    rect(f, x - 16, y - 3, 32, 4, INK);
                    jewel(f, x, y - 3, 7, GOLD);
                    label(f, x + 12, y + 8, "+4", 1, GOLD);
                }
                b'k' => {
                    f.disc(x as f32, y as f32, 20., with_alpha(GOLD, 104));
                    if scene.draw(f, "boss_key", R::new(x - 18, y - 18, 36, 36))
                        || scene.prop(Prop::Key, x as f32, y as f32 - 6., 38., 0.42)
                    {
                        continue;
                    }
                    f.ring(x as f32 - 6., y as f32 - 6., 8., 4., GOLD);
                    for i in 0..15 {
                        rect(f, x + i - 2, y + i - 2, 5, 5, GOLD)
                    }
                    rect(f, x + 5, y + 12, 8, 5, GOLD);
                    star(f, x - 10, y - 12, 4, PAPER);
                }
                b'#' => {
                    f.rect(r, INK);
                    for k in 0..3 {
                        let top = y - 21 + k * 15;
                        let col = mix(INK, lava, 0.15 + 0.025 * ((k + x + y) % 3) as f32);
                        rect(f, x - 21, top, 42, 12, col);
                        f.hline(x - 20, top, 40, mix(col, lava, 0.24));
                        rect(f, x + if k == 1 { 9 } else { -10 }, top, 2, 12, INK);
                    }
                    if j % 3 == 1 {
                        rect(f, x - 6, y + 3, 12, 10, INK);
                        rect(f, x - 9, y, 18, 4, lava);
                        if !scene.draw(
                            f,
                            ["flame0", "flame1", "flame2", "flame3"][(fx.time * 10.) as usize % 4],
                            R::new(x - 11, y - 21, 22, 24),
                        ) {
                            jewel(f, x, y - 8, 7, lava);
                        }
                    }
                }
                b'!' => {
                    if scene.draw(f, "bomb", R::new(x - 17, y - 17, 34, 34))
                        || scene.prop(Prop::Bomb, x as f32, y as f32, 34., 0.)
                    {
                        star(f, x + 10, y - 14, 6, GOLD);
                        continue;
                    }
                    f.disc(x as f32, y as f32 + 3., 14., INK);
                    f.ring(x as f32, y as f32 + 3., 14., 2., ROSE);
                    star(f, x + 9, y - 14, 7, GOLD);
                    label(f, x, y - 4, "!", 2, PAPER)
                }
                b'D' => {
                    let tint = if after.exit_open() { ICE } else { GOLD };
                    f.disc(x as f32, y as f32 - 5., 16., tint);
                    rect(f, x - 16, y - 7, 32, 24, tint);
                    rect(f, x - 12, y - 6, 24, 23, INK);
                    label(f, x, y - 3, if after.exit_open() { "GO" } else { "X" }, 2, tint)
                }
                _ => (),
            }
        }
        let trace_color = if preview.is_some()
            && (after.hurt || (after.turns <= 0 && self.path.last().is_some_and(|&j| self.tiles[j] != b'D')))
        {
            ROSE
        } else {
            ICE
        };
        let mut prev = self.pos;
        for &j in &self.path {
            let (x, y) = xy(prev);
            let (a, b) = xy(j);
            for d in -2..=2 {
                f.line(((x + d) as f32, y as f32), ((a + d) as f32, b as f32), PAPER);
                f.line((x as f32, (y + d) as f32), (a as f32, (b + d) as f32), PAPER)
            }
            f.disc(a as f32, b as f32, 5., trace_color);
            prev = j;
        }
        if preview.is_some() {
            let (a, b) = xy(after.pos);
            f.ring(a as f32, b as f32, 21., 3., trace_color);
            label(f, a, b - 20, if after.hurt { "-1" } else { "END" }, 1, trace_color);
        }
        let (a, b) = xy(self.pos);
        let (x, y) = xy(if self.dash { self.path[0] } else { self.pos });
        let t = if self.dash { (self.timer / 0.09).clamp(0., 1.) } else { 0. };
        let px = x as f32 + (a - x) as f32 * t;
        let py = y as f32 + (b - y) as f32 * t - 29. * t * (1. - t);
        f.ring(px, py, 21., 2.5, GOLD);
        if !scene.player(px, py + 18., 39., 0.36 + (x - a) as f32 * 0.014 * t, (a - x) as f32 * 0.005 * t, t * (1. - t) * 2.4) {
            hero(f, px as i32, py as i32, 3, GOLD);
        }
        button(f, MAP, if self.started { "MAP" } else { "RUNS" }, GOLD);
        label(f, 69, 104, &format!("{} / {} PAR", self.steps, room.par), 1, ICE);
        for (x, num, name) in [(70, after.turns, "MOVES"), (570, after.keys() as i32, "KEYS")] {
            let tint = if name == "MOVES" && num <= 2 { ROSE } else { GOLD };
            panel(f, R::new(x - 45, 126, 90, 69), tint);
            label(f, x, 137, name, 2, PAPER);
            label(f, x, 159, &num.to_string(), 3, tint);
        }
        if self.boss > 0 {
            label(f, 570, 206, &format!("{} HP", after.boss), 2, ROSE);
        } else if after.combo > 1 {
            label(f, 570, 206, &format!("{}X", after.combo), 2, ICE);
        } else {
            medal(f, 570, 213, self.ledger.medals[self.floor]);
        }
        let (ability, _) = skill(fx.hero);
        panel(f, SKILL, if self.charge >= 4 || self.empowered { GOLD } else { ICE });
        label(f, 70, 214, ability, 2, PAPER);
        label(
            f,
            70,
            239,
            &if self.empowered {
                "ACTIVE".to_string()
            } else if self.charge >= 4 {
                "TAP TO USE".into()
            } else {
                format!("{} / 4", after.charge)
            },
            1,
            GOLD,
        );
        label(f, 570, 230, &format!("{} GOLD", after.gold), 1, GOLD);
        label(f, 570, 245, &format!("{} WARDS", after.shield), 1, ICE);
        let (name, c) = element(self.previous);
        label(f, 570, 261, name, 1, c);
        rect(f, 27, 254, 86, 4, INK);
        rect(f, 27, 254, 86 * after.charge as i32 / 4, 4, GOLD);
        if self.choice {
            scene.clear();
            rect(f, 0, 33, 640, 287, with_alpha(INK, 220));
            label(f, 320, 44, &format!("CAMP   /   {} GOLD", self.gold), 3, GOLD);
            medal(f, 320, 81, self.ledger.medals[self.floor]);
            label(f, 182, 77, room.name, 1, PAPER);
            let next = self.event.room(self.stage + 1, self.seed);
            label(f, 456, 77, &format!("NEXT  {}", ROOMS[next].name), 1, ICE);
            let draft = self.draft();
            for j in 0..3 {
                let r = pick(j);
                let x = r.center().0;
                let (name, desc, key) = if j == 0 {
                    ("REST", "HEAL 3 HEARTS", "mushroom")
                } else {
                    ITEMS.get(draft[j - 1]).copied().unwrap_or(("TREASURE", "1200 POINTS", "star"))
                };
                let color = if j == 2 && self.gold < 6 { rgb(0x9486a8) } else { [ROSE, ICE, GOLD][j] };
                panel(f, r, color);
                if !scene.draw(f, key, R::new(x - 19, 114, 38, 38)) {
                    if j == 0 {
                        label(f, x, 122, "+", 3, ROSE);
                    } else {
                        jewel(f, x, 132, 14, color);
                    }
                }
                label(f, x, 161, name, 2, color);
                label(f, x, 184, desc, 1, PAPER);
                label(f, x, 208, ["FREE", "FREE", "6 GOLD   +1 HP"][j], 1, color);
            }
            button(
                f,
                RISK,
                if self.event == Event::Daily {
                    "DAILY   /   STAR REQUIRED"
                } else if self.risk {
                    "RISK ON   /   STAR REQUIRED"
                } else {
                    "NORMAL   /   TAP FOR RISK"
                },
                if self.risk { GOLD } else { ICE },
            );
            hint(
                f,
                if fx.time < self.until && self.message.starts_with("NEED") {
                    self.message
                } else if self.risk {
                    "-2 MOVES   /   WIN 6 GOLD + 1 WARD"
                } else {
                    "PICK A CARD   /   GEAR LASTS ALL RUN"
                },
            );
        } else if fx.time < self.until {
            hint(f, self.message)
        } else if let Some((_, points)) = &preview {
            let status = if after.hp <= 0 {
                "FATAL"
            } else if after.turns <= 0 && self.tiles[prev] != b'D' {
                "NO MOVES"
            } else if after.hurt {
                "-1 HEART"
            } else if after.shield < self.shield {
                "WARD"
            } else if self.tiles[prev] == b'D' {
                "CLEAR"
            } else if after.pos != prev {
                "WARP"
            } else {
                "SAFE"
            };
            let extra = if self.boss > 0 {
                format!("{} BOSS DMG", self.boss - after.boss)
            } else if after.shield > self.shield {
                "+1 WARD".to_string()
            } else if after.turns >= self.turns {
                "+1 MOVE".to_string()
            } else {
                format!("+{} GOLD", after.gold - self.gold)
            };
            label(f, 320, 291, &format!("{}X   +{}   /   {}   /   {}", after.combo, points, extra, status), 2, trace_color);
        } else if self.dash {
            label(f, 320, 291, &format!("{}X   /   DASH", self.combo), 2, GOLD);
        } else {
            hint(
                f,
                if self.exit_open() {
                    "DOOR OPEN   /   TRACE TO GO"
                } else if self.risk && !self.relic && self.steps == 0 {
                    "TAKE THE STAR AND ALL KEYS TO ESCAPE"
                } else if self.boss > 0 {
                    "MATCH THE BOSS COLOR   /   AVOID RED RIMS"
                } else if self.tiles.contains(&b'P') {
                    "CROSS THE GREEN RUNES TO OPEN THE BARS"
                } else if self.tiles.contains(&b'^') {
                    "LIVE BOLTS HURT   /   SWITCH EACH MOVE"
                } else if self.tiles.contains(&b'O') {
                    "END ON A WELL TO WARP TO ITS PAIR"
                } else if self.tiles.contains(&b'%') {
                    "TRACE BOMBS TO BREAK CRACKED WALLS"
                } else if self.risk && !self.relic {
                    "FIND THE STAR BEFORE THE DOOR"
                } else if self.charge >= 4 && !self.empowered {
                    "SKILL READY   /   TAP TO USE"
                } else {
                    "DRAG FROM HERO   /   MATCH ONE COLOR"
                },
            );
        }
    }
    fn atlas(&self, f: &mut Fb) {
        rect(f, 0, 0, 640, 320, with_alpha(INK, 212));
        let stars = self.ledger.stars();
        for (j, name) in EVENTS.iter().enumerate() {
            let r = tab(j);
            let c = if j == self.event as usize {
                GOLD
            } else if self.started {
                rgb(0x918fa9)
            } else {
                ICE
            };
            panel(f, r, c);
            label(f, r.center().0, r.y + 7, name, 2, c);
            let best = if j == 2 && self.ledger.daily != today() { 0 } else { self.ledger.records[j] };
            label(f, r.center().0, r.y + 30, &format!("{}   /   {}", ["12 FLOORS", "4 BOSSES", "4 STARS"][j], best), 1, PAPER);
        }
        for (j, r) in ROOMS.iter().enumerate() {
            let x = 112 + 139 * (j / 3) as i32;
            let y = 93 + 42 * (j % 3) as i32;
            let tint = [GOLD, ICE, VIOLET, ROSE][j / 3];
            if j % 3 == 0 {
                label(f, x, 70, ["FORGE", "GLACIER", "HOLLOW", "TEMPEST"][j / 3], 2, tint);
            }
            let active = j == self.floor;
            panel(f, R::new(x - 66, y, 132, 37), if active { PAPER } else { mix(tint, INK, 0.34) });
            label(f, x, y + 5, r.name, 1, if active { GOLD } else { PAPER });
            medal(f, x, y + 24, self.ledger.medals[j]);
        }
        label(f, 320, 224, &format!("{stars}/36   /   CLEAR + STAR + PAR"), 2, GOLD);
        button(f, BACK, "BACK", PAPER);
        label(
            f,
            375,
            254,
            if stars < 6 {
                "6 STARS   /   START WITH A WARD"
            } else if stars < 12 {
                "12 STARS   /   START CHARGED"
            } else if stars < 24 {
                "24 STARS   /   START WITH 6 GOLD"
            } else {
                "ALL DESCENT BONUSES EARNED"
            },
            1,
            ICE,
        );
        if self.started {
            let mut x = 149;
            for (j, item) in ITEMS.iter().enumerate().filter(|(j, _)| self.has(*j)) {
                let col = if j % 2 == 0 { ICE } else { GOLD };
                label(f, x, 280, item.0, 1, col);
                x += 47;
            }
            label(f, 375, 300, "FINISH YOUR RUN TO SWITCH EVENTS", 1, PAPER);
        } else {
            label(f, 375, 280, "TAP A RUN ABOVE TO START", 2, PAPER);
        }
    }
}
