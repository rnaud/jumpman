//! The release guide is drawn on the same arc the player travels.
use super::*;

fn cable(f: &mut Fb, a: Vec2, b: Vec2, c: Rgba) {
    for d in -2i32..=2 {
        let dx = d as f32;
        f.line((a.x + dx, a.y), (b.x + dx, b.y), if d.abs() == 2 { INK } else { c });
    }
}
fn island(f: &mut Fb, s: &mut Scene, x: f32, y: f32, tint: Rgba) {
    for i in -3i32..=3 {
        let dx = x + i as f32 * 16.;
        let h = 68. - i.abs() as f32 * 14.;
        f.poly(&[(dx - 10., y), (dx + 10., y), (dx - 7., y + h)], mix(INK, tint, 0.28 + i as f32 * 0.05));
        s.draw(f, "stone", R::new(dx as i32 - 8, y as i32, 16, 12));
        rect(f, dx as i32 - 8, y as i32 - 6, 16, 8, tint);
        s.draw(f, "grass", R::new(dx as i32 - 8, y as i32 - 6, 16, 8));
    }
}
fn arc(f: &mut Fb, p: Vec2, r: f32, window: (f32, f32), spring: bool) {
    for j in 0..91 {
        let a = j as f32 * 0.02 - 0.88;
        let spot = p + vec2(a.sin(), a.cos()) * r;
        if (window.0..=window.1).contains(&a) {
            let color = if spring && a > 0.54 { VIOLET } else { GOLD };
            f.disc(spot.x, spot.y, 6., color);
            f.disc(spot.x, spot.y, 2., PAPER);
        } else if j % 4 == 0 {
            f.disc(spot.x, spot.y, 1.6, PAPER);
        }
    }
}
fn anchor(f: &mut Fb, s: &mut Scene, p: Vec2, lit: bool, spring: bool, t: f32) {
    let c = if spring {
        VIOLET
    } else if lit {
        GOLD
    } else {
        ICE
    };
    let (x, y) = (p.x as i32, p.y as i32);
    if p.y < 100. {
        for dx in [-22, 22] {
            cable(f, p + vec2(dx as f32, -58.), p, mix(c, INK, 0.55));
        }
    }
    if lit {
        f.ring(p.x, p.y, 24. + (t * 6.).sin() * 3., 2., PAPER);
    }
    f.disc(p.x, p.y, 19., INK);
    f.ring(p.x, p.y, 17., 4., c);
    if spring {
        if !s.draw(f, "thunder-bolt", R::new(x - 14, y - 14, 28, 28)) {
            jewel(f, x, y, 12, c);
        }
    } else if !s.prop(Prop::Coin, p.x, p.y, 21., t.sin() * 0.89) {
        jewel(f, x, y, 11, c);
    }
}
impl Skyhook {
    fn sky(&self, f: &mut Fb, s: &mut Scene, cam: f32, t: f32) {
        let j = self.course.site;
        let tint = rgb([0x53eec6, 0xf99651, 0x907cd3, 0xff5548][j]);
        if !s.sky(f, ["clouds", "ssl", "bits", "bitfs"][j], 0, 320, (cam * 0.09) as i32) {
            gradient(f, 0, 320, mix(tint, INK, 0.65), tint);
        }
        gradient(f, 0, 320, with_alpha(INK, 75), with_alpha(tint, 86));
        for k in 0..7 {
            let x = (k as f32 * 152. - cam * 0.28).rem_euclid(1064.) - 96.;
            let y = 172. + (k * 83 % 112) as f32;
            let c = with_alpha(mix(INK, tint, 0.41), 110);
            f.poly(&[(x - 65., y), (x + 65., y), (x - 20., y + 133.)], c);
            for a in -1..=1 {
                let h = 30 + (a + 1 + k) * 49 % 80;
                let dx = x as i32 + a * 24;
                rect(f, dx - 7, y as i32 - h, 14, h, c);
                rect(f, dx - 10, y as i32 - h - 4, 20, 4, c);
            }
        }
        for k in 0..4 {
            let x = (k as f32 * 288. - cam * 0.64 + 7.).rem_euclid(1152.) - 80.;
            let y = 286. + (k as f32 * 1.9 + t * 0.7).sin() * 9.;
            island(f, s, x, y, tint);
            if self.active {
                if k % 2 == 0 && j == 0 {
                    s.prop(Prop::Palm, x - 24., y - 41., 72., 0.);
                }
                if k % 2 == 1 {
                    s.prop(Prop::Platform, x, y + 6., 91., 0.);
                }
                if j > 0 && k % 2 == 0 {
                    s.prop([Prop::Palm, Prop::Thwomp, Prop::Star, Prop::Bomb][j], x - 26., y - 24., 38., t.sin());
                }
                let species = if k % 2 == 0 { Species::Grublin } else { Species::Octorok };
                if !s.foe(300 + k, species, x + 18., y - 10., 12., t) {
                    s.prop(Prop::Goomba, x + 18., y - 23., 29., 0.);
                }
            }
        }
        for k in 0..28 {
            let x = (k as f32 * 117. - cam * 0.65 - t * 14.).rem_euclid(694.) as i32 - 27;
            let y = 47 + k * 37 % 219;
            f.hline(x, y, 8 + k % 21, with_alpha(PAPER, if self.course.wind(cam + 172.) != 0. { 200 } else { 74 }));
        }
        gradient(f, 287, 33, with_alpha(INK, 0), with_alpha(INK, 209));
    }
    fn lobby(&self, f: &mut Fb, s: &mut Scene, fx: &Fx) {
        let site = self.course.site;
        let t = fx.time;
        let best = match self.event {
            0 => {
                if self.book.wins & (1 << site) != 0 {
                    "RACE WON".to_owned()
                } else {
                    "BEAT THREE RIVALS".to_owned()
                }
            }
            1 => {
                if self.book.time[site] > 0. {
                    format!("GHOST   {:.2} S", self.book.time[site])
                } else {
                    "SET YOUR GHOST TIME".to_owned()
                }
            }
            _ => format!("BEST {}   TARGET {}", self.book.style[site], TARGET[site]),
        };
        header(f, NAMES[site], &format!("{} HOOKS   /   {}", LENGTH[site], best), GOLD);
        let top = vec2(206., 110.);
        let a = -0.57 + 0.26 * (t * 2.).sin();
        let p = top + vec2(a.sin(), a.cos()) * 81.;
        arc(f, top, 81., self.player.window(), false);
        cable(f, top, p, ICE);
        anchor(f, s, top, true, false, t);
        if !s.rider(p, 49., 1.1, a, 0.85) {
            hero(f, p.x as i32, p.y as i32, 3, GOLD);
        }
        label(f, 433, 116, "HOLD TO SWING", 2, PAPER);
        label(f, 433, 144, "RELEASE ON GOLD", 2, GOLD);
        label(f, 433, 179, TALENT[talent(fx.hero)], 2, ICE);
        for (i, name) in EVENTS.iter().enumerate() {
            let r = option(i);
            button(f, r, name, if self.event == i { GOLD } else { PAPER });
            if i == self.event {
                jewel(f, r.x + 24, r.y + 23, 8, GOLD);
            }
        }
        hint(
            f,
            match self.event {
                0 => "HOLD TO START   /   FINISH FIRST",
                1 => "HOLD TO START   /   BEAT YOUR BEST TIME",
                _ => "HOLD TO START   /   CHAIN PERFECT SWINGS",
            },
        );
    }
    fn rivals(&self, f: &mut Fb, s: &mut Scene, cam: f32, t: f32) {
        if self.event == 0 {
            for (i, b) in self.bots.iter().enumerate() {
                let p = b.p - vec2(cam, 26. + i as f32 * 25.);
                if !(-16.0..655.).contains(&p.x) || p.y < 49. || t < 0.5 + i as f32 * 0.55 {
                    continue;
                }
                let c = [ROSE, VIOLET, ICE][i];
                if b.rope.is_some() {
                    let a = self.course.anchors[b.next].motion(t).0;
                    f.line((a.x - cam, a.y), (p.x, p.y), with_alpha(INK, 158));
                }
                f.disc(p.x, p.y, 12., INK);
                f.ring(p.x, p.y, 12., 2., c);
                if !s.draw(f, ["red-shell", "boo", "blue-shell"][i], R::new(p.x as i32 - 10, p.y as i32 - 10, 20, 20)) {
                    jewel(f, p.x as i32, p.y as i32, 8, c);
                }
            }
        } else if self.event == 1 {
            let track = &self.book.ghost[self.course.site];
            let i = self.frames.saturating_sub(1) / 12;
            if let Some(a) = track.get(i) {
                let b = track.get(i + 1).unwrap_or(a);
                let pos = |q: &[i16; 2]| vec2(q[0] as f32 - cam, q[1] as f32);
                let p = pos(a).lerp(pos(b), (self.frames.saturating_sub(1) % 12) as f32 / 12.);
                f.ring(p.x, p.y, 17., 2., ICE);
                if !s.draw(f, "boo", R::new(p.x as i32 - 12, p.y as i32 - 12, 24, 24)) {
                    hero(f, p.x as i32, p.y as i32, 2, ICE);
                }
            }
        }
    }
    pub(super) fn draw(&self, f: &mut Fb, fx: &Fx, s: &mut Scene) {
        let rider = &self.player;
        let t = self.time();
        let cam = rider.p.x - 172.;
        let offset = vec2(cam, 0.);
        let p = rider.p - offset;
        self.sky(f, s, cam, fx.time);
        if !self.active {
            self.lobby(f, s, fx);
            return;
        }
        let c = &self.course;
        for (j, a) in c.anchors.iter().enumerate() {
            let top = a.motion(t).0 - offset;
            if !(-115.0..682.).contains(&top.x) {
                continue;
            }
            if j >= rider.next {
                anchor(f, s, top, j == rider.next, c.spring(j), t);
                if c.spring(j) {
                    label(f, top.x as i32, top.y as i32 + 29, "SKIP", 2, VIOLET);
                }
            }
            if let Some(q) = c.hazard(j, t) {
                let q = q - offset;
                f.ring(q.x, q.y, 20., 2., ROSE);
                let species = if j % 2 == 0 { Species::Bat } else { Species::Guay };
                if !s.foe(j as u32, species, q.x, q.y + 11., 12., t) && !s.prop(Prop::Boo, q.x, q.y, 29., 0.) {
                    imp(f, q.x as i32, q.y as i32, 2, ROSE);
                }
            }
        }
        let goal = (c.finish - cam) as i32;
        if goal < 670 {
            rect(f, goal - 9, 40, 18, 248, PAPER);
            for j in 0..28 {
                rect(f, goal - 9 + j % 2 * 9, 40 + j * 9, 9, 9, INK);
            }
            s.prop(Prop::Star, goal as f32, 77., 46., t * 2.);
        }
        self.rivals(f, s, cam, t);
        for (i, q) in self.trail.iter().enumerate() {
            let q = *q - offset;
            f.disc(q.x, q.y, 1. + i as f32 * 0.36, with_alpha(if rider.combo > 0 { GOLD } else { ICE }, 163));
        }
        let (lo, hi) = rider.window();
        let mut roll = (-rider.v.y * 0.0016).clamp(-0.8, 0.8);
        let mut advice = if self.held { "HOOK READY" } else { "HOLD TO CATCH" };
        if let Some(r) = rider.rope {
            let a = c.anchors[rider.next].motion(t).0 - offset;
            roll = r.angle;
            let spring = c.spring(rider.next);
            arc(f, a, r.len, (lo, hi), spring);
            let perfect = rider.in_window(r);
            advice = if perfect {
                "RELEASE!"
            } else if spring {
                "VIOLET TO SKIP"
            } else {
                "RELEASE ON GOLD"
            };
            cable(f, a, p, if perfect { GOLD } else { PAPER });
            if perfect {
                f.ring(p.x, p.y, 25., 3., GOLD);
            }
            let mut preview = rider.clone();
            preview.release(c);
            for _ in 1..8 {
                for _ in 0..7 {
                    preview.fly(c);
                }
                let q = preview.p - offset;
                f.disc(q.x, q.y, 2., if perfect { GOLD } else { ICE });
            }
        }
        if !s.rider(p, 47., 1.2, roll, 0.9) {
            hero(f, p.x as i32, p.y as i32, 3, ICE);
        }
        let f = s.world.front();
        rect(f, 0, 0, 640, 38, with_alpha(INK, 224));
        let state = match self.event {
            0 => format!("RANK {}/4", self.place()),
            1 => format!("{:.1} S", t),
            _ => format!("{}/{}", rider.points, TARGET[c.site]),
        };
        label(f, 95, 10, &state, 2, GOLD);
        label(f, 307, 10, &format!("{} / {}", rider.next, c.anchors.len()), 2, PAPER);
        label(f, 436, 10, &format!("X{}", rider.combo), 2, ICE);
        hearts(f, 3 - rider.fall_count as i32);
        rect(f, 0, 35, (640. * rider.p.x / c.finish) as i32, 3, GOLD);
        if t < self.until {
            label(f, 340, 146, self.notice, 2, GOLD);
        }
        if c.wind(rider.p.x) != 0. {
            label(f, 495, 285, "HEADWIND", 2, ICE);
        }
        hint(f, advice);
    }
}
