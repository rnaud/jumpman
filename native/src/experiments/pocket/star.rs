use super::{
    art::*,
    scene::{Prop, Scene},
    Fx, Input, Play,
};
use crate::experiments::foes::Species;

const POWERS: [(&str, &str, Rgba); 5] = [
    ("EMBER", "BLAST NEIGHBORS", rgb(0xff9243)),
    ("FORK", "SPLIT THE SHOT", ICE),
    ("STORM", "ZAP A SECOND FOE", VIOLET),
    ("FROST", "SLOW FALL + WIDE", rgb(0x8fcaff)),
    ("REPAIR", "RESTORE 2 LIVES", ROSE),
];
const ICONS: [&str; 5] = ["red-shell", "triple-green-shell", "thunder-bolt", "blue-shell", "mushroom"];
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
struct Block {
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
    powers: [i32; 5],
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
            powers: [0; 5],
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
        let boss = self.wave % 3 == 0;
        if boss {
            self.blocks.push(Block {
                x: 320.,
                y: 71.,
                w: 108.,
                h: 48.,
                hp: if self.wave == 6 { 12 } else { 7 },
                kind: 3,
                flash: 0.,
            });
        }
        for row in 0..if boss { 2 } else { 3 + self.wave / 4 } {
            for col in 0..9 {
                if match self.wave {
                    1 => row == 2 && col % 2 == 0,
                    2 => row == 1 && col % 2 != 0,
                    3 | 6 => row == 1 && col > 1 && col < 7,
                    4 => row == col % 4,
                    _ => (row + col) % 4 == 0,
                } {
                    continue;
                }
                let kind = if row == 0 && col == 4 && !boss {
                    2
                } else if (row + col + self.wave) % 4 == 0 || boss {
                    1
                } else {
                    0
                };
                self.blocks.push(Block {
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
        self.serve()
    }
    fn serve(&mut self) {
        self.ready = true;
        self.balls.clear();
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
        42. + self.powers[3] as f32 * 8.
    }
    fn choices(&self) -> [usize; 3] {
        let a = self.wave - 1;
        [a % 4, (a + 1) % 4, if self.lives < 4 { 4 } else { (a + 2) % 4 }]
    }
    fn hit(&mut self, k: usize, fx: &mut Fx) {
        let (x, y) = (self.blocks[k].x, self.blocks[k].y);
        self.combo += 1;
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
            b.hp -= 1;
            b.flash = 0.11;
            fx.score += 10 * self.combo.min(12);
            fx.burst(b.x as i32, b.y as i32, if j == k { GOLD } else { VIOLET });
            if b.hp == 0 && b.kind == 2 {
                self.vault = self.combo >= 3 && matches!(self.wave, 2 | 5);
                fx.score += 500;
            }
        }
    }
    fn step(&mut self, dt: f32, fx: &mut Fx) {
        self.elapsed += dt;
        for b in &mut self.blocks {
            b.flash = (b.flash - dt).max(0.);
            if b.kind == 3 {
                b.x = 320. + (self.elapsed * 1.45).sin() * 134.
            }
        }
        let mut spawn = None;
        for j in 0..self.balls.len() {
            let mut b = self.balls[j];
            let speed = 214. + self.wave as f32 * 12. + self.combo.min(9) as f32 * 4.;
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
                    self.hit(k, fx);
                    if self.powers[1] > 0 && self.combo % 3 == 0 && self.balls.len() < 8 {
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
            } else if self.wave == 6 {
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
        let c = if self.bonus { GOLD } else { [VIOLET, VIOLET, ROSE, ICE, ICE, ROSE][self.wave - 1] };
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
                _ => {
                    let species = if self.wave == 3 { Species::Bigbutt } else { Species::Wolfos };
                    if !scene.foe(index as u32, species, b.x - 20., b.y + 18., 13., fx.time)
                        && !scene.prop(Prop::Boo, b.x - 20., b.y, 43., 0.)
                    {
                        imp(f, x - 20, y, 4, ROSE);
                    }

                    label(f, x + 26, y - 7, &b.hp.to_string(), 2, PAPER)
                }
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
                } else if matches!(self.wave, 2 | 5) {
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
        bar(f, &format!("STARBREAKER  {}/6", self.wave), fx.score, self.lives);
        for (j, &n) in self.powers[..4].iter().enumerate() {
            if n > 0 && !scene.draw(f, ICONS[j], R::new(38, 138 + j as i32 * 24, 24, 24)) {
                jewel(f, 50, 150 + j as i32 * 24, 9, POWERS[j].2)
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
            hint(f, "TAP ONE TO CONTINUE");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streak_opens_a_free_vault_between_waves() {
        let mut g = Breaker::new();
        let mut fx = Fx::default();
        g.wave = 2;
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
        for n in 0..36000 {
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
