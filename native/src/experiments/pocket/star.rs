use super::{
    art::*,
    scene::{Prop, Scene},
    Fx, Input, Play,
};
use crate::experiments::foes::Species;

const POWERS: [(&str, &str, Rgba); 8] = [
    ("EMBER", "BLAST NEIGHBORS", rgb(0xff9243)),
    ("FORK", "SPLIT THE SHOT", ICE),
    ("STORM", "ZAP A SECOND FOE", VIOLET),
    ("FROST", "SLOW FALL + WIDE", rgb(0x8fcaff)),
    ("REPAIR", "RESTORE 2 LIVES", ROSE),
    ("GHOST", "PIERCE EVERY 3RD HIT", ICE),
    ("ANCHOR", "SAVE A MISS PER WAVE", GOLD),
    ("MOLTEN", "BURN ARMORED BLOCKS", ROSE),
];
const ICONS: [&str; 8] =
    ["red-shell", "triple-green-shell", "thunder-bolt", "blue-shell", "mushroom", "boo", "star", "red-shell"];
const LEFT: f32 = 96.;
const RIGHT: f32 = 544.;
const PAD: f32 = 258.;
#[derive(Clone, Copy)]
struct Ball {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}
#[derive(Clone, Copy)]
struct Drop {
    x: f32,
    y: f32,
    bad: bool,
}
struct Block {
    home: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hp: i32,
    kind: u8,
    flash: f32,
}
pub(super) struct Breaker {
    blocks: Vec<Block>,
    balls: Vec<Ball>,
    wave: usize,
    powers: [i32; 8],
    seed: u64,
    drops: Vec<Drop>,
    next_attack: f32,
    target: f32,
    shield: i32,
    rush: f32,
    hit_count: u32,
    phase: u8,
    tilt: f32,
    lives: i32,
    paddle: f32,
    anchor: Option<(f32, f32)>,
    ready: bool,
    choosing: bool,
    combo: u32,
    elapsed: f32,
    vault: bool,
    bonus: bool,
}
fn card(j: usize) -> R {
    R::new(64 + 174 * j as i32, 116, 164, 110)
}
impl Breaker {
    pub fn new() -> Self {
        let mut g = Self {
            blocks: vec![],
            balls: vec![],
            wave: 1,
            powers: [0; 8],
            seed: super::run_seed(),
            drops: vec![],
            next_attack: 3.,
            target: 0.,
            shield: 0,
            rush: 0.,
            hit_count: 0,
            phase: 1,
            tilt: 0.,
            lives: 4,
            paddle: 320.,
            anchor: None,
            ready: true,
            choosing: false,
            combo: 0,
            elapsed: 0.,
            vault: false,
            bonus: false,
        };
        g.build();
        g
    }
    fn build(&mut self) {
        self.blocks.clear();
        self.elapsed = 0.;
        self.rush = 0.;
        self.phase = 1;
        self.next_attack = 3.;
        self.target = 0.;
        self.shield = self.powers[6];
        self.hit_count = 0;
        let boss = self.wave % 3 == 0;
        let mut rng = crate::experiments::swarm_core::Rng::new(self.seed.wrapping_add(self.wave as u64));
        if boss {
            self.blocks.push(Block { x: 320., home: 320., y: 71., w: 108., h: 48., hp: self.max_hp(), kind: 3, flash: 0. });
        }
        for row in 0..if boss { 2 } else { 3 + (self.wave >= 4) as usize } {
            for col in 0usize..9 {
                if match self.wave {
                    1 => row == 2 && col % 2 == 0,
                    2 => row == 1 && col % 2 != 0,
                    3 | 6 | 9 => row == 1 && col > 1 && col < 7,
                    4 => row == col % 4,
                    7 => row == col.abs_diff(4) % 4,
                    8 => row > 0 && rng.chance(0.21),
                    _ => (row + col) % 4 == 0 && !(row == 0 && col == 4),
                } {
                    continue;
                }
                let kind = if row == 0 && col == 4 && !boss {
                    2
                } else if (row + col + self.wave) % 4 == 0 || boss || (self.wave > 3 && rng.chance(0.17)) {
                    1
                } else {
                    0
                };
                self.blocks.push(Block {
                    home: 320. + (col as f32 - 4.) * 48.,
                    x: 320. + (col as f32 - 4.) * 48.,
                    y: if boss { 114. } else { 64. } + row as f32 * 28.,
                    w: 44.,
                    h: 23.,
                    hp: if kind == 1 { 2 } else { 1 },
                    kind,
                    flash: 0.,
                });
            }
        }
        // Fracture the wings to create bank shots through the side passages.
        for side in [-1., 1.] {
            let x = 320. + side * if self.wave % 2 == 0 { 117. } else { 162. };
            self.blocks.push(Block { x, home: x, y: 174., w: if boss { 44. } else { 62. }, h: 15., hp: 2, kind: 4, flash: 0. });
        }
        self.serve()
    }
    fn max_hp(&self) -> i32 {
        match self.wave {
            3 => 7,
            6 => 12,
            _ => 17,
        }
    }
    fn serve(&mut self) {
        self.ready = true;
        self.balls.clear();
        self.drops.clear();
        self.target = 0.;
        self.next_attack = self.elapsed + 3.;
        self.paddle = 320.;
        self.combo = 0;
        self.anchor = None;
    }
    fn launch(&mut self) {
        self.ready = false;
        for j in 0..=self.powers[1].min(3) {
            let dx = [0.36, -0.52, 0.72, -0.18][j as usize];
            self.balls.push(Ball { x: self.paddle, y: PAD - 6., vx: dx, vy: -(1f32 - dx * dx).sqrt() });
        }
    }
    fn width(&self) -> f32 {
        42. + self.powers[3] as f32 * 8. - if self.tilt > 0. { 15. } else { 0. }
    }
    fn choices(&self) -> [usize; 3] {
        let mut rng = crate::experiments::swarm_core::Rng::new(self.seed.wrapping_add(self.wave as u64));
        let caps = [3, 3, 3, 3, 0, 2, 2, 1];
        let mut pool: Vec<_> = (0..8).filter(|&j| self.powers[j] < caps[j]).collect();
        let mut out = [4; 3];
        for (n, slot) in out.iter_mut().enumerate() {
            if n == 2 && self.lives <= 2 {
                break;
            }
            let i = if n == 0 && self.wave == 1 { 0 } else { rng.below(pool.len() as u32) as usize };
            *slot = pool.swap_remove(i);
        }
        out
    }
    fn synergy(&self) -> &'static str {
        let p = self.powers;
        if p[0] > 0 && p[2] > 0 {
            "FIRESTORM"
        } else if p[1] > 0 && p[5] > 0 {
            "PHANTOM FORK"
        } else if p[3] > 0 && p[6] > 0 {
            "ICE WALL"
        } else {
            ""
        }
    }
    fn barrage(&mut self, dt: f32, fx: &mut Fx) {
        self.rush = (self.rush - dt).max(0.);
        if let Some(b) = self.blocks.iter().find(|b| b.kind == 3) {
            let new_phase = 1 + ((self.max_hp() - b.hp) * 3 / self.max_hp()).min(2) as u8;
            if new_phase != self.phase {
                self.phase = new_phase;
                fx.burst(b.x as i32, b.y as i32, ROSE);
            }
            if self.target == 0. && self.next_attack - self.elapsed < 0.95 {
                self.target = self.paddle;
                fx.cue = Some("bonk");
            }
            if self.elapsed >= self.next_attack {
                let spread = if self.wave >= 6 && self.phase > 1 { 1 } else { 0 };
                for i in -spread..=spread {
                    let x = self.target + i as f32 * 93.;
                    if (LEFT..RIGHT).contains(&x) {
                        self.drops.push(Drop { x, y: 100., bad: true });
                    }
                }
                self.next_attack = self.elapsed + 4.5 - self.phase as f32 * 0.6;
                self.target = 0.;
            }
        } else {
            self.target = 0.;
        }
        let mut caught = false;
        let mut struck = false;
        let reach = self.width() + 5.;
        for d in &mut self.drops {
            d.y += dt * if d.bad { 113. + 15. * self.phase as f32 } else { 89. };
            if d.y >= PAD - 5. && (self.paddle - d.x).abs() <= reach {
                if d.bad {
                    struck = true
                } else {
                    caught = true
                }
            }
        }
        self.drops.retain(|d| d.y < PAD - 5.);
        if caught {
            self.rush = 5.;
            fx.score += 250;
            fx.burst(self.paddle as i32, 254, GOLD);
        }
        if struck {
            if self.powers[3] > 0 && self.powers[6] > 0 {
                self.rush = 3.;
            } else if self.shield > 0 {
                self.shield -= 1;
            } else {
                self.rush = 0.;
                self.combo = 0;
                self.tilt = 2.5;
            }
            fx.burst(self.paddle as i32, 254, ROSE);
        }
        self.tilt = (self.tilt - dt).max(0.);
    }
    fn hit(&mut self, k: usize, fx: &mut Fx) {
        let (x, y) = (self.blocks[k].x, self.blocks[k].y);
        self.combo += 1;
        self.hit_count += 1;
        if !self.bonus && self.hit_count % 5 == 0 {
            self.drops.push(Drop { x, y, bad: false });
        }
        let mut bolts = self.powers[2];
        for (j, b) in self.blocks.iter_mut().enumerate() {
            if b.hp <= 0 {
                continue;
            }
            let dist = (b.x - x).hypot(b.y - y);
            if j != k && dist > self.powers[0] as f32 * 56. {
                if bolts == 0 {
                    continue;
                }
                bolts -= 1;
            }
            let heavy = (self.rush > 0. || self.powers[7] > 0 && matches!(b.kind, 1 | 4))
                || (j != k && self.powers[0] > 0 && self.powers[2] > 0);
            b.hp = (b.hp - 1 - heavy as i32).max(0);
            b.flash = 0.11;
            fx.score += 10 * self.combo.min(12);
            fx.burst(b.x as i32, b.y as i32, if j == k { GOLD } else { VIOLET });
            if b.hp == 0 && b.kind == 2 {
                self.vault = self.combo >= 3 && matches!(self.wave, 2 | 5 | 8);
                fx.score += 500;
            }
        }
    }
    fn step(&mut self, dt: f32, fx: &mut Fx) {
        self.elapsed += dt;
        self.barrage(dt, fx);
        for b in &mut self.blocks {
            b.flash = (b.flash - dt).max(0.);
            if b.kind == 3 {
                b.x = 320. + (self.elapsed * (1.05 + self.phase as f32 * 0.44)).sin() * 134.;
                b.y = 71. + if self.phase == 3 { (self.elapsed * 3.).sin() * 7. } else { 0. };
            } else if self.wave >= 2 && !self.bonus {
                let amp = if b.kind == 4 { 25. } else { 8. };
                b.x = b.home + amp * (self.elapsed * 1.8 + b.y * 0.1).sin();
            }
        }
        let mut spawn = None;
        for j in 0..self.balls.len() {
            let mut b = self.balls[j];
            let speed = 214. + self.wave as f32 * 10. + self.combo.min(9) as f32 * 4.;
            let step = dt * speed * if b.vy > 0. { 1. / (1. + self.powers[3] as f32 * 0.16) } else { 1. };
            let old = b;
            b.x += step * b.vx;
            b.y += step * b.vy;
            if b.x < LEFT + 5. || b.x > RIGHT - 5. {
                b.vx = -b.vx;
                b.x = b.x.clamp(LEFT + 5., RIGHT - 5.);
            }
            if b.y < 39. {
                b.y = 39.;
                b.vy = b.vy.abs();
            }
            if b.vy > 0. && old.y < PAD - 5. && b.y >= PAD - 5. && (self.paddle - b.x).abs() < self.width() + 4. {
                let offset = (b.x - self.paddle) / self.width();
                b.vx = (offset * 0.88).clamp(-0.9, 0.9);
                if b.vx.abs() < 0.085 {
                    b.vx = old.vx.signum() * 0.085;
                }
                b.vy = -(1. - b.vx * b.vx).sqrt();
                b.y = PAD - 5.;
                self.combo = 0;
                fx.cue = Some("coin_bounce");
            }
            if b.y >= PAD + 8. && old.y < PAD + 8. && self.shield > 0 && b.vy > 0. {
                self.shield -= 1;
                b.vy = -b.vy;
                fx.burst(b.x as i32, 267, ICE);
            }
            for (k, brick) in self.blocks.iter().enumerate() {
                if brick.hp <= 0 {
                    continue;
                }
                let (w, h) = (brick.w / 2. + 5., brick.h / 2. + 5.);
                if (brick.x - b.x).abs() < w && (brick.y - b.y).abs() < h {
                    if (brick.x - old.x).abs() >= w {
                        b.vx = -b.vx
                    } else {
                        b.vy = -b.vy
                    }
                    b.x = old.x;
                    b.y = old.y;
                    let pierce = self.powers[5] > 0 && (self.hit_count + 1) % (4 - self.powers[5] as u32) == 0 && brick.hp == 1;
                    if pierce {
                        b.vx = old.vx;
                        b.vy = old.vy;
                    }
                    self.hit(k, fx);
                    if self.powers[1] > 0 && self.combo % if self.powers[5] > 0 { 2 } else { 3 } == 0 && self.balls.len() < 8 {
                        spawn = Some(Ball { vx: -b.vx, ..b });
                    }
                    break;
                }
            }
            self.balls[j] = b;
        }
        if let Some(b) = spawn {
            self.balls.push(b)
        }
        self.blocks.retain(|b| b.hp > 0);
        self.balls.retain(|b| b.y < 292.);
        // Crack a keystone during a streak to reveal the chamber behind the wall.
        // One free serve. An empty room awards a life and a miss costs nothing.
        if self.bonus {
            if self.blocks.is_empty() || self.balls.is_empty() || self.elapsed >= 12. {
                if self.blocks.is_empty() {
                    self.lives = (self.lives + 1).min(5);
                    fx.cue = Some("one_up");
                }
                self.choosing = true;
            }
            return;
        }
        if self.blocks.is_empty() {
            fx.score += 500 + self.lives as u32 * 100;
            fx.cue = Some("star_sound");
            if self.vault {
                self.bonus = true;
                self.elapsed = 0.;
                self.serve();
                for j in -3..=3i32 {
                    self.blocks.push(Block {
                        home: 320. + 52. * j as f32,
                        x: 320. + 52. * j as f32,
                        y: 80. + 20. * j.abs() as f32,
                        w: 36.,
                        h: 28.,
                        hp: 1,
                        kind: 2,
                        flash: 0.,
                    });
                }
                fx.cue = Some("secret");
            } else if self.wave == 9 {
                fx.end = Some(true)
            } else {
                self.choosing = true;
            }
        } else if self.balls.is_empty() {
            self.lives -= 1;
            fx.burst(self.paddle as i32, 258, ROSE);
            if self.lives == 0 {
                fx.end = Some(false)
            } else {
                self.serve()
            }
        }
    }
}
impl Play for Breaker {
    fn cancel(&mut self) {
        self.anchor = None;
    }
    fn tick(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        if self.choosing {
            if let Some(j) = (0..3).find(|&j| i.hit(card(j)) || i.choice == Some(j)) {
                let id = self.choices()[j];
                self.powers[id] += 1;
                if id == 4 {
                    self.lives = (self.lives + 2).min(5)
                }
                self.wave += 1;
                self.choosing = false;
                self.vault = false;
                self.bonus = false;
                self.build();
            }
            return;
        }
        if i.press {
            self.anchor = i.origin.or(i.point).map(|p| (p.0, self.paddle));
        }
        if let (Some((start, center)), Some((x, _))) = (self.anchor, i.point) {
            self.paddle = center + (x - start) * 1.65;
        } else {
            self.paddle += dt * 420. * (i.right as i32 - i.left as i32) as f32;
        }
        if i.lift {
            self.anchor = None;
        }
        self.paddle = self.paddle.clamp(LEFT + self.width(), RIGHT - self.width());
        if self.ready && (i.press || i.accept || i.left || i.right) {
            self.launch()
        }
        if self.ready {
            return;
        }
        let n = (dt * 160.).ceil().max(1.) as u32;
        for _ in 0..n {
            self.step(dt / n as f32, fx);
            if self.ready || self.choosing || fx.end.is_some() {
                break;
            }
        }
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        let c = if self.bonus { GOLD } else { [VIOLET, VIOLET, ROSE, ICE, ICE, ROSE, GOLD, VIOLET, ROSE][self.wave - 1] };
        let sky = if self.bonus { "wdw" } else { ["bits", "clouds", "bitfs"][(self.wave - 1) % 3] };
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
        for (index, b) in self.blocks.iter().enumerate() {
            let (x, y) = (b.x as i32, b.y as i32);
            let tint = if b.flash > 0. {
                PAPER
            } else {
                match b.kind {
                    0 => VIOLET,
                    1 if b.hp == 2 => ICE,
                    1 => rgb(0x7684ab),
                    2 => GOLD,
                    _ => ROSE,
                }
            };
            let r = R::new(x - b.w as i32 / 2, y - b.h as i32 / 2, b.w as i32, b.h as i32);
            panel(f, r, tint);
            f.rect(r.inflate(-3), mix(tint, INK, 0.48));
            match b.kind {
                0 => {
                    let model = match (x / 48 + y / 28 + self.wave as i32) % 3 {
                        0 => scene.foe(index as u32, Species::Grublin, b.x, b.y + 9., 5.6, fx.time),
                        1 => scene.foe(index as u32, Species::Octorok, b.x, b.y + 9., 6.4, fx.time),
                        _ => false,
                    };
                    if !model && !scene.prop(Prop::Goomba, b.x, b.y, 21., 0.2 * (fx.time * 3. + b.x).sin()) {
                        imp(f, x, y, 2, tint);
                    }
                }
                1 => {
                    scene.draw(f, "stone", r.inflate(-3));
                    scene.prop(Prop::Thwomp, b.x, b.y, 19., 0.);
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
                        _ => Species::Grublin,
                    };
                    if !scene.foe(index as u32, species, b.x - 20., b.y + 18., 13., fx.time)
                        && !scene.prop(Prop::Boo, b.x - 20., b.y, 43., 0.)
                    {
                        imp(f, x - 20, y, 4, ROSE);
                    }

                    label(f, x + 26, y - 7, &b.hp.to_string(), 2, PAPER)
                }
            }
        }
        if self.shield > 0 {
            rect(f, 97, 269, 446, 3, ICE);
        }
        if self.target > 0. {
            let x = self.target as i32;
            rect(f, x - 9, 105, 18, 151, with_alpha(ROSE, 90));
            label(f, x, 207, "!", 2, GOLD);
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
            label(
                f,
                320,
                199,
                if self.bonus {
                    "SECRET VAULT!"
                } else if self.wave % 3 == 0 {
                    "BREAK THE GUARDIAN"
                } else {
                    "TAP TO SERVE"
                },
                2,
                GOLD,
            );
            hint(
                f,
                if self.bonus {
                    "ONE SERVE   /   CLEAR FOR A HEART"
                } else if matches!(self.wave, 2 | 5 | 8) {
                    "HIT THE STAR AT 3X TO OPEN A VAULT"
                } else {
                    "SLIDE ANYWHERE   /   RETURN THE COMET"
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
            let status = if self.tilt > 0. {
                "SHRUNK"
            } else if self.rush > 0. {
                "DOUBLE HIT"
            } else {
                self.synergy()
            };
            if self.combo <= 1 && !self.vault {
                label(f, 320, 291, if status.is_empty() { "CATCH STARS   /   DODGE RED" } else { status }, 2, ICE);
            }
        }
        if let Some(b) = self.blocks.iter().find(|b| b.kind == 3) {
            label(f, 590, 114, "PHASE", 1, PAPER);
            label(f, 590, 130, &self.phase.to_string(), 3, ROSE);
            rect(f, 564, 162, 52, 6, INK);
            rect(f, 564, 162, 52 * b.hp / self.max_hp(), 6, ROSE);
        }
        bar(f, &format!("STARBREAKER  {}/9", self.wave), fx.score, self.lives);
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
            label(f, 320, 249, "EMBER + STORM   /   FORK + GHOST   /   FROST + ANCHOR", 1, ICE);
            hint(f, "PAIR POWERS TO EVOLVE   /   TAP ONE");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streak_opens_a_free_vault_between_waves() {
        for wave in [2, 5, 8] {
            let mut g = Breaker::new();
            let mut fx = Fx::default();
            g.wave = wave;
            g.build();
            g.blocks.retain(|b| b.kind == 2);
            g.combo = 2;
            g.hit(0, &mut fx);
            g.step(0.01, &mut fx);
            assert!(g.ready && g.bonus);
            g.launch();
            g.elapsed = 12.;
            g.step(0.01, &mut fx);
            assert!(g.choosing);
            assert_eq!(g.lives, 4);
        }
    }
    #[test]
    fn phases_warn_then_fire_and_ice_wall_converts_a_hit() {
        let mut g = Breaker::new();
        g.wave = 9;
        g.powers[3] = 1;
        g.powers[6] = 1;
        g.build();
        g.blocks[0].hp = 4;
        let mut fx = Fx::default();
        g.elapsed = 2.25;
        g.barrage(0.01, &mut fx);
        assert_eq!(g.phase, 3);
        assert_eq!(g.target, 320.);
        g.elapsed = 3.1;
        g.barrage(0.01, &mut fx);
        assert_eq!(g.drops.len(), 3);
        for _ in 0..110 {
            g.barrage(0.01, &mut fx);
        }
        assert!(g.rush > 0. && g.tilt == 0.);
    }
    #[test]
    fn miss_costs_one_life_and_pauses_for_serve() {
        let mut g = Breaker::new();
        let mut fx = Fx::default();
        g.launch();
        g.balls[0].y = 301.;
        g.tick(0.01, Input::default(), &mut fx);
        assert!(g.ready);
        assert_eq!(g.lives, 3);
    }
    #[test]
    fn all_waves_can_be_cleared_by_steering() {
        let mut g = Breaker::new();
        let mut fx = Fx::default();
        g.seed = 42;
        for n in 0..54000 {
            let mut i = Input { accept: true, choice: Some(0), ..Default::default() };
            if let Some(b) = g.balls.iter().max_by_key(|b| b.y as i32) {
                let goal = b.x + ((n as f32 * 0.035).sin() * 25.);
                i.left = goal < g.paddle - 3.;
                i.right = goal > g.paddle + 3.;
            }
            g.tick(1. / 60., i, &mut fx);
            if fx.end.is_some() {
                break;
            }
        }
        assert_eq!(fx.end, Some(true), "wave {}, {} left", g.wave, g.blocks.len())
    }
}
