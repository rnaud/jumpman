//! Underwater landmarks scroll at a slower rate than the playable reef.
use super::*;

fn wreck(f: &mut Fb, x: i32, y: i32, c: Rgba) {
    let (a, b) = (x as f32, y as f32);
    f.poly(&[(a - 106., b - 26.), (a + 106., b - 42.), (a + 59., b), (a - 74., b + 13.)], c);
    for k in [-46, 27] {
        let h = if k < 0 { 112 } else { 152 };
        for d in 0..5 {
            f.line(((x + k + d) as f32, b - 20.), ((x + k + d - 15) as f32, (y - h) as f32), c);
        }
        rect(f, x + k - 48, y - h + 24, 74, 4, c);
        f.poly(
            &[
                ((x + k - 14) as f32, (y - h) as f32),
                ((x + k + 23) as f32, (y - h + 4) as f32),
                ((x + k - 13) as f32, (y - h + 13) as f32),
            ],
            c,
        );
        for j in [-38, 21] {
            f.line(((x + k + j) as f32, b - 30.), ((x + k - 12) as f32, (y - h + 10) as f32), c);
        }
    }
    for j in -3..=3 {
        f.disc(a + j as f32 * 20., b - 15. - j as f32 * 1.5, 4., with_alpha(ICE, 64));
    }
}
fn coral(f: &mut Fb, x: i32, y: i32, c: Rgba) {
    for j in -3i32..=3 {
        let h = 27 - j.abs() * 5;
        for k in 0..h {
            let dx = j as f32 * (k as f32 * 0.14 + (k as f32 * 0.24).sin());
            f.disc(x as f32 + dx, (y - k) as f32, 2.1, c);
        }
        f.disc((x + j * 3) as f32, (y - h) as f32, 2., PAPER);
    }
}
impl Dive {
    fn water(&self, f: &mut Fb, s: &mut Scene, cam: f32) {
        let t = self.time;
        let hue = [0x007d87, 0x145974, 0x427bd7, 0x622e87][self.site];
        let fog = mix(rgb(hue), INK, self.pos.y / self.bottom() * 0.55);
        if !s.sky(f, ["water", "wdw", "ccm", "bbh"][self.site], 0, 320, (cam * 0.1) as i32) {
            gradient(f, 0, 320, ICE, INK);
        }
        gradient(f, 0, 320, with_alpha(fog, 170), with_alpha(mix(fog, INK, 0.55), 244));
        for j in 0..6 {
            let x = j as f32 * 143. + 16. * (t * 0.5 + j as f32).sin();
            f.poly(&[(x, 0.), (x + 28., 0.), (x - 60., 320.), (x - 153., 320.)], with_alpha(ICE, 22));
        }
        for j in 0..2 {
            let y = (j as f32 * 340. + 238. - cam * 0.46).rem_euclid(680.) as i32;
            wreck(f, if j == 0 { 132 } else { 506 }, y, with_alpha(INK, 85));
        }
        for j in 0..68 {
            let x = (j * 151 % 640) as f32 + 6. * (t + j as f32).sin();
            let y = (j as f32 * 127. - cam * 0.77 - t * (13. + (j % 7) as f32)).rem_euclid(320.);
            f.ring(x, y, 1.6 + (j % 4) as f32, 1., with_alpha(ICE, 85));
            f.px(x as i32 - 1, y as i32 - 1, PAPER);
        }
        for j in 0..4 {
            let x = (t * 32. + j as f32 * 37. + 52.).rem_euclid(712.) - 36.;
            let y = (j as f32 * 13. + 182. - cam * 0.6).rem_euclid(348.) - 14.;
            if y > 53. && (self.live || (110.0..189.).contains(&y)) {
                s.prop(Prop::Fish, x, y, 23., 1.57);
            }
        }
        let y = (SURFACE - cam) as i32;
        if y > 0 {
            rect(f, 0, 0, 640, y, with_alpha(ICE, 68));
            for j in 0..160 {
                let d = ((j as f32 * 0.32 + t * 3.).sin() * 3.) as i32;
                rect(f, j * 4, y + d, 4, 3, ICE);
            }
            if self.live && y > 65 {
                label(f, 320, y - 22, if self.cargo > 0 { "SURFACE TO BANK" } else { "SURFACE" }, 2, PAPER);
            }
        }
    }
    fn terrain(&self, f: &mut Fb, s: &mut Scene, cam: f32) {
        for (i, h) in self.shelves.iter().enumerate() {
            let y = (h.y - cam) as i32;
            let current = self.current(h.y + 134.);
            if current.abs() > 2. && (-190..235).contains(&y) {
                for j in 0..30 {
                    let x = (j as f32 * 77. + self.time * current.signum() * 82.).rem_euclid(640.);
                    let dy = (y + 89 + j * 17 % 90) as f32;
                    let dx = current.signum() * 8.;
                    for k in [-4., 4.] {
                        f.line((x - dx, dy + k), (x, dy), with_alpha(ICE, 142));
                    }
                }
            }
            if !(-18..385).contains(&y) {
                continue;
            }
            for (a, b) in h.edges() {
                let (a, b) = (a as i32, b as i32);
                let tint = [0x199573, 0xc27b3f, 0x7ecafe, 0xac58bd][self.site];
                if b - a > 55 {
                    let x = if a == 0 { a + 37 } else { b - 32 };
                    coral(f, x, y - 9, if i % 2 == 0 { ROSE } else { VIOLET });
                    let sway = ((self.time * 2. + x as f32).sin() * 3.) as i32;
                    for (j, key) in ["root", "leaf", "tip"].iter().enumerate() {
                        s.draw(f, key, R::new(x + 6 + sway * j as i32, y - 25 - j as i32 * 17, 21, 18));
                    }
                }
                rect(f, a, y - 10, b - a, 24, INK);
                for x in (a..b).step_by(26) {
                    let w = (b - x).min(26);
                    let drop = (x * 7 + i as i32 * 93) % 17;
                    f.poly(
                        &[
                            (x as f32, (y + 10) as f32),
                            ((x + w) as f32, (y + 10) as f32),
                            ((x + w / 2) as f32, (y + 16 + drop) as f32),
                        ],
                        mix(INK, rgb(tint), 0.33),
                    );
                    s.draw(f, if self.site == 1 { "crate" } else { "stone" }, R::new(x, y - 8, w, 19));
                    rect(f, x, y - 8, w - 1, 19, with_alpha(rgb(tint), 143));
                    rect(f, x, y - 10, w, 4, rgb(tint));
                    f.hline(x, y - 10, w - 1, PAPER);
                }
                if b - a > 108 && y > 77 && self.live {
                    let x = ((a + b) / 2) as f32;
                    let kind = if a == 0 { Species::Snippet } else { Species::Octorok };
                    if !s.foe((i * 640 + a as usize) as u32, kind, x, (y - 10) as f32, 11., self.time) {
                        s.prop(Prop::Fish, x, (y - 29) as f32, 27., -1.4);
                    }
                }
            }
        }
        let base = (self.bottom() - cam) as i32;
        if base < 460 {
            gradient(f, base + 41, 82, rgb(0x907247), INK);
            for x in (0..640).step_by(44) {
                s.draw(f, "tile", R::new(x, base + 38, 44, 16));
            }
            for x in [20, 153] {
                rect(f, x, base - 91, 17, 129, INK);
            }
            rect(f, 20, base - 98, 150, 12, INK);
            if self.keys < 2 {
                for x in (32..160).step_by(16) {
                    rect(f, x, base - 91, 5, 129, mix(INK, GOLD, 0.55));
                }
            }
            label(f, 96, base - 81, if self.keys < 2 { "2 KEYS" } else { "VAULT" }, 2, GOLD);
            if !self.idol {
                label(f, 320, base - 55, "IDOL", 2, GOLD);
            }
        }
    }
    fn items(&self, f: &mut Fb, s: &mut Scene, cam: f32) {
        for item in self.loot.iter().filter(|i| !i.taken) {
            let x = item.p.x;
            let y = item.p.y - cam + (self.time * 3. + x).sin() * 2.;
            if !(54.0..347.).contains(&y) {
                continue;
            }
            let c = match item.kind {
                Loot::Air => ICE,
                Loot::Boost => VIOLET,
                _ => GOLD,
            };
            let (prop, size) = match item.kind {
                Loot::Coin => (Prop::Coin, 15.),
                Loot::Star => (Prop::Star, 46.),
                Loot::Key => (Prop::Key, 37.),
                Loot::Chest => {
                    s.prop(Prop::Lid, x, y, 36., 0.25);
                    (Prop::Chest, 36.)
                }
                Loot::Relic => {
                    jewel(f, x as i32, y as i32, 22, VIOLET);
                    continue;
                }
                Loot::Air | Loot::Boost => {
                    f.disc(x, y, 21., with_alpha(INK, 140));
                    f.ring(x, y, 21., 2., c);
                    if item.kind == Loot::Air {
                        label(f, x as i32, y as i32 - 7, "O2", 2, ICE);
                    } else if !s.draw(f, "mushroom", R::new(x as i32 - 13, y as i32 - 13, 26, 26)) {
                        jewel(f, x as i32, y as i32, 12, c);
                    }
                    continue;
                }
            };
            f.disc(x, y, size * 0.68, with_alpha(c, 55));
            if !s.prop(prop, x, y, size, if item.kind == Loot::Chest { 0.25 } else { 0.52 * self.time.sin() }) {
                jewel(f, x as i32, y as i32, (size * 0.45) as i32, c);
            }
            if size > 20. {
                star(f, x as i32 + 18, y as i32 - 14, 4, c);
            }
        }
        for p in &self.mines {
            let y = p.y - cam;
            if !(57.0..344.).contains(&y) {
                continue;
            }
            f.ring(p.x, y, 19. + 2. * (self.time * 5.).sin(), 2., ROSE);
            if !s.prop(Prop::Mine, p.x, y, 24., self.time) {
                imp(f, p.x as i32, y as i32, 2, ROSE);
            }
        }
        for (j, e) in self.patrols.iter().enumerate() {
            let p = e.at(self.time) - vec2(0., cam);
            if !(59.0..345.).contains(&p.y) {
                continue;
            }
            f.ring(p.x, p.y, 22., 2., ROSE);
            let kind = if j % 2 == 0 { Species::Octorok } else { Species::Snippet };
            if !s.foe(8000 + j as u32, kind, p.x, p.y + 14., 14., self.time) && !s.prop(Prop::Boo, p.x, p.y, 30., 0.) {
                imp(f, p.x as i32, p.y as i32, 2, ROSE);
            }
        }
    }
    fn lobby(&self, f: &mut Fb, fx: &Fx, s: &mut Scene) {
        let here = 1 << self.site;
        header(
            f,
            NAMES[self.site],
            &format!("BEST {}   BANK {}   {}M", self.book.best[self.site], self.book.pearls, (self.bottom() / 10.) as i32),
            ICE,
        );
        s.prop(Prop::Chest, 475., 164., 62., 0.25);
        s.prop(Prop::Lid, 475., 164., 62., 0.25);
        s.prop(Prop::Star, 475., 115., 32., self.time);
        s.prop(Prop::Ring, 320., 150., 85., 0.);
        label(f, 161, 119, "DIVER PERK", 2, ICE);
        label(f, 161, 144, PERKS[talent(fx.hero)], 2, PAPER);
        label(
            f,
            320,
            194,
            match (self.book.idols & here != 0, self.book.vaults & here != 0) {
                (true, true) => "IDOL AND VAULT COMPLETE",
                (true, false) => "IDOL SAVED   /   FIND TWO KEYS",
                (false, true) => "VAULT OPEN   /   RECOVER IDOL",
                _ => "BRING THE IDOL BACK TO THE SURFACE",
            },
            2,
            GOLD,
        );
        for j in 0..3 {
            let r = option(j);
            let c = [ICE, GOLD, VIOLET][j];
            panel(f, r, c);
            let x = r.center().0;
            let level = self.book.gear[j];
            label(f, x, 232, &format!("{}  LV{}", GEAR[j], level), 2, c);
            let price = if level == 3 { "MAX".to_owned() } else { format!("{} PEARLS", self.cost(j)) };
            label(f, x, 252, &price, 2, PAPER);
        }
        hint(f, if self.until > self.time { self.notice } else { "DRAG HERE TO DIVE   /   TAP GEAR TO BUY" });
    }
    pub(super) fn draw(&self, f: &mut Fb, fx: &Fx, s: &mut Scene) {
        let cam = self.camera();
        self.water(f, s, cam);
        let p = self.pos - vec2(0., cam);
        if self.live {
            self.terrain(f, s, cam);
            self.items(f, s, cam);
            if self.idol {
                let x = if self.target > 0. { self.target } else { self.pos.x };
                let y = if self.target > 0. {
                    let r = 41 + self.site as i32 * 4;
                    rect(f, x as i32 - r, 38, r * 2, 282, with_alpha(ROSE, 83));
                    label(f, x.clamp(85., 555.) as i32, 59, "DODGE", 2, ROSE);
                    p.y + 160. * self.attack
                } else {
                    p.y + self.distance
                };
                if y < 377. && !s.foe(9000, Species::Octorok, x, y + 42., 46., self.time) {
                    s.prop(Prop::Boo, x, y, 91., self.time.sin());
                }
            }
            rect(f, 0, 0, 640, 40, with_alpha(INK, 225));
            let c = if self.air < 15. { ROSE } else { ICE };
            let fill = (104. * self.air / self.capacity).max(0.) as i32;
            label(f, 64, 13, &format!("O2 {:02}", self.air.ceil() as i32), 2, c);
            rect(f, 105, 13, 104, 13, INK);
            rect(f, 105, 13, fill, 13, c);
            label(f, 265, 13, &format!("{}M", (self.pos.y / 10.) as i32), 2, PAPER);
            label(f, 370, 13, &format!("LOOT {}", self.cargo), 2, GOLD);
            label(f, 481, 13, &format!("KEY {}/2", self.keys), 2, ICE);
            if !s.draw(f, "blue-shell", R::new(535, 5, 28, 28)) {
                jewel(f, 549, 18, 10, VIOLET);
            }
            label(f, 577, 13, &self.shield.to_string(), 2, PAPER);
            // Depth gauge tracks the idol and the pursuing guardian even offscreen.
            let depth = |y: f32| 66. + (y / self.bottom()).clamp(0., 1.) * 204.;
            rect(f, 25, 66, 5, 204, with_alpha(INK, 161));
            for h in &self.shelves {
                f.hline(22, depth(h.y) as i32, 11, ICE);
            }
            if self.idol {
                jewel(f, 27, depth(self.pos.y + self.distance) as i32, 6, ROSE);
            } else {
                star(f, 27, 270, 8, GOLD);
            }
            f.disc(27., depth(self.pos.y), 5., PAPER);
            let msg = if self.time < self.until {
                self.notice
            } else if self.air < 12. {
                "LOW AIR   /   SWIM UP"
            } else if self.idol {
                "SWIM UP TO ESCAPE"
            } else if self.boost > 0. {
                "JET STREAM"
            } else if self.deepest < 146. {
                "DRAG DOWN TO SWIM"
            } else {
                ""
            };
            if !msg.is_empty() {
                hint(s.world.front(), msg);
            }
        } else {
            self.lobby(f, fx, s);
        }
        let r = if self.live { 46. } else { 54. };
        if self.grace > 0. || self.boost > 0. {
            f.ring(p.x, p.y, 26., 2., if self.grace > 0. { ICE } else { VIOLET });
        }
        for j in 1..6 {
            let a = (self.time * 1.3 + j as f32 * 0.2).fract();
            f.ring(p.x + 14. + 6. * (a * 10.).sin(), p.y - 6. - a * 42., 2. + a, 1., PAPER);
        }
        if !s.rider(p, r, self.tilt * 1.2, -self.tilt * 0.94 - self.look * 0.012, 0.54 + 0.36 * (self.time * 5.).sin()) {
            hero(f, p.x as i32, p.y as i32, 3, ICE);
        }
    }
}
