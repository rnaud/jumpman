use super::{
    art::*,
    scene::{Prop, Scene},
    Fx, Input, Play,
};
use crate::experiments::foes::Species;

const MAPS: [[&str; 5]; 5] = [
    ["..bbrr.k", "r.rrbb..", "srr.b.rr", "bb.vvv.r", "..v....D"],
    ["r.r#bv.k", "br!b#..v", "s.rv..#v", "##.brrr!", "vvvb#..D"],
    ["srrb#!rk", "b#.r#rbv", "b!vkvb#v", "rb.#vv.v", "..rb#!.D"],
    ["kv.!r#k.", "r#v#r#bv", "rbvsvbbv", "!#r#r#!v", "vrbbr.vD"],
    ["k.r!v#bk", "b#v#b#br", "vsbbb!vv", "r#r#v#r#", "k!rvv.rD"],
];
const TYPES: [u8; 3] = *b"rbv";
const HUES: [Rgba; 3] = [ROSE, ICE, VIOLET];
const STEP: i32 = 48;
fn xy(n: usize) -> (i32, i32) {
    (152 + n as i32 % 8 * STEP, 63 + n as i32 / 8 * STEP)
}
fn at(x: f32, y: f32) -> Option<usize> {
    let (a, b) = (x - 128., y - 39.);
    if !(0.0..384.).contains(&a) || !(0.0..240.).contains(&b) {
        return None;
    }
    Some((a as usize / 48) + (b as usize / 48) * 8)
}
fn near(a: usize, b: usize) -> bool {
    (a / 8).abs_diff(b / 8) <= 1 && (a % 8).abs_diff(b % 8) <= 1
}
fn pick(j: usize) -> R {
    R::new(116 + j as i32 * 212, 124, 196, 83)
}
pub(super) struct Dungeon {
    floor: usize,
    tiles: [u8; 40],
    pos: usize,
    hp: i32,
    turns: i32,
    path: Vec<usize>,
    dash: bool,
    last: Option<(f32, f32)>,
    timer: f32,
    combo: u32,
    choice: bool,
    guard: bool,
    wild: bool,
    message: &'static str,
    until: f32,
}
impl Dungeon {
    pub fn new() -> Self {
        let mut d = Self {
            floor: 0,
            tiles: [0; 40],
            pos: 0,
            hp: 5,
            turns: 0,
            path: vec![],
            dash: false,
            last: None,
            timer: 0.,
            combo: 0,
            choice: false,
            guard: false,
            wild: false,
            message: "",
            until: 0.,
        };
        d.load();
        d
    }
    fn load(&mut self) {
        self.tiles.copy_from_slice(MAPS[self.floor].concat().as_bytes());
        self.pos = self.tiles.iter().position(|&c| c == b's').unwrap();
        self.tiles[self.pos] = b'.';
        self.turns = 10;
        self.choice = false;
        self.until = 0.;
        self.combo = 0;
    }
    fn keys(&self) -> usize {
        self.tiles.iter().filter(|&&t| t == b'k').count()
    }
    fn danger(&self, n: usize) -> bool {
        self.tiles.iter().enumerate().any(|(j, t)| {
            TYPES.contains(t)
                && near(n, j)
                && !self.path.contains(&j)
                && !self.path.iter().any(|&m| self.tiles[m] == b'!' && near(m, j))
        })
    }
    fn extend(&mut self, n: usize, fx: &mut Fx) {
        let Some(&last) = self.path.last() else { return };
        if n == last || !near(n, last) {
            return;
        }
        if self.path.len() >= 2 && self.path[self.path.len() - 2] == n {
            self.path.pop();
            self.until = 0.;
            return;
        }
        let c = self.tiles[n];
        if self.path.contains(&n) || c == b'#' || self.tiles[last] == b'D' {
            return;
        }
        let mut kinds = Vec::new();
        for m in self.path.iter().copied().chain([n]) {
            let t = self.tiles[m];
            if TYPES.contains(&t) && kinds.last() != Some(&t) {
                kinds.push(t)
            }
        }
        if kinds.len() > 1 + self.wild as usize {
            self.message = if self.wild { "PRISM ALLOWS ONE COLOR CHANGE" } else { "ONE FOE COLOR PER DASH" };
            self.until = fx.time + 1.;
            return;
        }
        if c == b'D' && self.keys() > self.path.iter().filter(|&&m| self.tiles[m] == b'k').count() {
            self.message = "FIND ALL KEYS BEFORE THE DOOR";
            self.until = fx.time + 1.;
            return;
        }
        self.path.push(n);
        self.until = 0.;
        fx.cue = Some("coin_bounce");
    }
    fn dash_step(&mut self, fx: &mut Fx) {
        self.pos = self.path.remove(0);
        let n = self.pos;
        let (x, y) = xy(n);
        let c = self.tiles[n];
        self.tiles[n] = b'.';
        if c == b'!' {
            for j in 0..40 {
                if near(n, j) && TYPES.contains(&self.tiles[j]) {
                    self.tiles[j] = b'.';
                    self.combo += 1;
                    let (a, b) = xy(j);
                    fx.burst(a, b, VIOLET);
                }
            }
            fx.cue = Some("break_box");
        } else if c == b'k' {
            fx.score += 250;
            fx.burst(x, y, GOLD)
        } else if TYPES.contains(&c) {
            self.combo += 1;
            fx.burst(x, y, ICE)
        }
        if !self.path.is_empty() {
            return;
        }
        self.dash = false;
        self.turns -= 1;
        fx.score += self.combo * self.combo * 40;
        if c == b'D' {
            fx.score += self.turns as u32 * 100 + 500;
            fx.cue = Some("star_sound");
            if self.floor + 1 == MAPS.len() {
                fx.end = Some(true)
            } else {
                self.choice = true;
            }
            return;
        }
        if self.danger(n) && !(self.guard && self.combo >= 3) {
            self.hp -= 1;
            fx.burst(x, y, ROSE);
            self.message = "TOO CLOSE!   /   LOST A HEART";
            self.until = fx.time + 1.1;
        }
        if self.hp <= 0 || self.turns == 0 {
            fx.end = Some(false)
        }
    }
}
impl Play for Dungeon {
    fn cancel(&mut self) {
        if !self.dash {
            self.last = None;
            self.path.clear()
        }
    }
    fn tick(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        if self.choice {
            if let Some(j) = (0..2).find(|&j| i.hit(pick(j)) || i.choice == Some(j)) {
                if j == 0 {
                    self.hp = (self.hp + 3).min(5)
                } else if !self.wild {
                    self.wild = true
                } else if !self.guard {
                    self.guard = true
                } else {
                    fx.score += 1000
                }
                self.floor += 1;
                self.load()
            }
            return;
        }
        if self.dash {
            self.timer -= dt;
            if self.timer <= 0. {
                self.timer += 0.08;
                self.dash_step(fx)
            }
            return;
        }
        if i.press {
            self.path = vec![self.pos];
            self.last = i.origin
        }
        if let Some((x, y)) = i.point {
            let (u, v) = self.last.unwrap_or((x, y));
            let n = ((x - u).hypot(y - v) / 7.).ceil().max(1.) as usize;
            for a in 1..=n {
                let t = a as f32 / n as f32;
                let (px, py) = (u + t * (x - u), v + t * (y - v));
                if let Some(j) = at(px, py) {
                    let (mx, my) = xy(j);
                    if (px - mx as f32).hypot(py - my as f32) < 22. {
                        self.extend(j, fx)
                    }
                }
            }
            self.last = i.point;
        }
        if i.lift {
            self.last = None;
            if self.path.len() > 1 {
                self.dash = true;
                self.path.remove(0);
                self.combo = 0;
                self.timer = 0.;
                self.until = 0.;
            } else {
                self.path.clear()
            }
        }
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        // Stalactites, hanging lamps and a glowing underground river.
        let lava = [ROSE, VIOLET, ICE, GOLD, ROSE][self.floor];
        gradient(f, 0, 270, INK, mix(INK, lava, 0.52));
        gradient(f, 270, 50, lava, INK);
        for j in 0..42 {
            let x = j * 17;
            let h = 44 + (j * 43) % 66;
            f.poly(&[(x as f32 - 14., 30.), (x as f32, h as f32), (x as f32 + 14., 30.)], INK);
            rect(f, x, 263 - (j * 17) % 23, 16, 28, INK);
            let y = 266 - (j * 47 + (fx.time * 18.) as i32) % 148;
            star(f, x, y, 1, GOLD);
        }
        if scene.sky(f, ["bitfs", "bbh", "bidw"][self.floor % 3], 0, 320, 170 * self.floor as i32) {
            rect(f, 0, 32, 640, 288, with_alpha(INK, 80));
        }
        for x in [68, 572] {
            for j in 0..9 {
                f.ring(x as f32, (33 + j * 7) as f32, 4., 1.5, rgb(0x797498));
            }
            f.disc(x as f32, 95., 23. + (fx.time * 6.).sin() * 3., with_alpha(GOLD, 46));
            if !scene.prop(Prop::Star, x as f32, 95., 34., (fx.time * 1.8).sin()) {
                jewel(f, x, 95, 14, GOLD);
            }
        }
        bar(f, &format!("DUNGEON CHAIN  {}/5", self.floor + 1), fx.score, self.hp);
        panel(f, R::new(124, 35, 392, 248), GOLD);
        for (j, &c) in self.tiles.iter().enumerate() {
            let (x, y) = xy(j);
            let selected = self.path.contains(&j);
            let tint = if selected {
                ICE
            } else if j % 2 == j / 8 % 2 {
                rgb(0x626084)
            } else {
                rgb(0x47496d)
            };
            let r = R::new(x - 23, y - 23, 46, 46);
            f.rect(r, mix(INK, tint, 0.64));
            if scene.draw(f, "stone", r) {
                f.rect(r, with_alpha(mix(INK, tint, 0.55), 206));
            }
            f.hline(x - 22, y - 22, 44, tint);
            if selected {
                f.frame(r, ICE)
            }
            if let Some(k) = TYPES.iter().position(|&t| t == c) {
                let col = HUES[k];
                f.rect(r.inflate(-2), with_alpha(col, if selected { 155 } else { 83 }));
                f.hline(x - 18, y + 18, 36, col);
                f.hline(x - 17, y + 19, 34, col);
                let species = [Species::Grublin, Species::Octorok, Species::Snippet][k];
                let xf = x as f32;
                let yf = y as f32;
                if !scene.foe(j as u32, species, xf, yf + 15., [10., 11., 11.][k], fx.time)
                    && !scene.prop([Prop::Goomba, Prop::Penguin, Prop::Boo][k], xf, yf, 32., 0.28 * (fx.time * 2. + xf).sin())
                {
                    imp(f, x, y, 3, col);
                }
                if near(j, self.pos) && !selected {
                    label(f, x + 16, y - 18, "!", 2, GOLD)
                }
            }
            match c {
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
                    if scene.draw(f, "crate", r) {
                        continue;
                    }
                    for k in 0..3 {
                        rect(f, x - 22, y - 22 + k * 15, 44, 14, INK);
                        rect(f, x - 20, y - 21 + k * 15, 40, 10, rgb(0x302c46));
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
                    let tint = if self.keys() == 0 { ICE } else { GOLD };
                    f.disc(x as f32, y as f32 - 5., 16., tint);
                    rect(f, x - 16, y - 7, 32, 24, tint);
                    rect(f, x - 12, y - 6, 24, 23, INK);
                    label(f, x, y - 3, if self.keys() == 0 { "GO" } else { "X" }, 2, tint)
                }
                _ => (),
            }
        }
        let mut prev = self.pos;
        for &j in &self.path {
            let (x, y) = xy(prev);
            let (a, b) = xy(j);
            for d in -2..=2 {
                f.line(((x + d) as f32, y as f32), ((a + d) as f32, b as f32), PAPER);
                f.line((x as f32, (y + d) as f32), (a as f32, (b + d) as f32), PAPER)
            }
            f.disc(a as f32, b as f32, 5., ICE);
            prev = j;
        }
        let (x, y) = xy(self.pos);
        f.ring(x as f32, y as f32, 21., 2.5, GOLD);
        if !scene.player(x as f32, y as f32 + 18., 39., 0.36, 0., if self.dash { 0.4 } else { 0. }) {
            hero(f, x, y, 3, GOLD);
        }
        for (x, num, s) in [(70, self.turns, "MOVES"), (570, self.keys() as i32, "KEYS")] {
            panel(f, R::new(x - 45, 121, 90, 74), GOLD);
            label(f, x, 133, s, 2, PAPER);
            label(f, x, 160, &num.to_string(), 3, GOLD);
        }
        if self.combo > 1 {
            label(f, 570, 213, &format!("{}X", self.combo), 2, ICE)
        }
        if self.choice {
            scene.clear();
            rect(f, 0, 33, 640, 287, with_alpha(INK, 219));
            label(f, 320, 75, "CHOOSE A REWARD", 3, GOLD);
            button(f, pick(0), "HEAL +3", ROSE);
            scene.draw(f, "mushroom", R::new(126, 148, 34, 34));
            let (name, desc) = if !self.wild {
                ("PRISM", "SWITCH FOE COLOR ONCE PER DASH")
            } else if !self.guard {
                ("WARD", "3 FOES IN ONE DASH BLOCKS A HIT")
            } else {
                ("TREASURE", "BANK 1000 POINTS")
            };
            button(f, pick(1), name, ICE);
            scene.draw(
                f,
                if !self.wild {
                    "triple-green-shell"
                } else if !self.guard {
                    "blue-shell"
                } else {
                    "star"
                },
                R::new(338, 148, 34, 34),
            );
            label(f, 320, 234, desc, 2, PAPER);
        } else if fx.time < self.until {
            hint(f, self.message)
        } else if self.path.len() > 1 && !self.dash {
            let protected = self.guard
                && self
                    .tiles
                    .iter()
                    .enumerate()
                    .filter(|(j, t)| {
                        TYPES.contains(t)
                            && (self.path.contains(j) || self.path.iter().any(|&m| self.tiles[m] == b'!' && near(m, *j)))
                    })
                    .count()
                    >= 3;
            if !protected && self.danger(prev) && self.tiles[prev] != b'D' {
                label(f, 320, 291, "DANGER   /   END AWAY FROM FOES", 2, ROSE)
            } else {
                hint(f, "RELEASE TO DASH   /   BACKTRACK TO UNDO")
            }
        } else {
            hint(f, if self.keys() == 0 { "DOOR OPEN!   /   TRACE TO GO" } else { "DRAG FROM HERO   /   MATCH FOES + GET KEYS" })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draw(g: &mut Dungeon, fx: &mut Fx, route: &[usize]) {
        for (j, &n) in route.iter().enumerate() {
            let (a, b) = xy(n);
            g.tick(
                0.01,
                Input { point: Some((a as f32, b as f32)), press: j == 0, lift: j + 1 == route.len(), ..Default::default() },
                fx,
            )
        }
        while g.dash {
            g.tick(0.08, Input::default(), fx)
        }
    }
    #[test]
    fn mixed_foes_require_prism_and_undo_is_free() {
        let mut g = Dungeon::new();
        let mut fx = Fx::default();
        draw(&mut g, &mut fx, &[16, 17, 16]);
        assert_eq!(g.turns, 10);
        draw(&mut g, &mut fx, &[16, 17, 25]);
        assert_eq!(g.pos, 17);
        g.wild = true;
        draw(&mut g, &mut fx, &[17, 18, 10, 2]);
        assert_eq!(g.pos, 2);
    }
    #[test]
    fn doors_require_keys_and_every_floor_can_be_cleared() {
        let mut g = Dungeon::new();
        let mut fx = Fx::default();
        let plans: &[&[&[usize]]] = &[
            &[&[16, 17, 18, 11, 4, 5, 6, 7], &[7, 15, 23, 31, 39]],
            &[&[16, 9, 10, 11, 4], &[4, 5, 6, 7], &[7, 15, 23, 31, 39]],
            &[&[0, 1, 2, 3], &[3, 11, 19], &[19, 20, 21, 14, 7], &[7, 15, 23, 31, 39]],
            &[&[19, 10, 2, 1, 0], &[0, 1, 2, 3, 4, 12, 20], &[20, 21, 14, 6], &[6, 7, 15, 23, 31, 39]],
            &[&[17, 8, 0], &[0, 8, 16, 24, 32], &[32, 33, 34, 26, 18], &[18, 19, 20, 21, 14, 7], &[7, 15, 23, 22, 30, 38, 39]],
        ];
        for (floor, plan) in plans.iter().enumerate() {
            for path in *plan {
                draw(&mut g, &mut fx, path);
                assert_eq!(g.pos, *path.last().unwrap(), "floor {floor} {path:?}");
                assert_ne!(fx.end, Some(false))
            }
            assert_eq!(g.keys(), 0);
            if floor < 4 {
                assert!(g.choice);
                g.tick(0.02, Input { choice: Some(if floor == 0 { 1 } else { 0 }), ..Default::default() }, &mut fx);
            }
        }
        assert_eq!(fx.end, Some(true));
    }
}
