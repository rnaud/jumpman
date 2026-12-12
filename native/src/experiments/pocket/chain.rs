use super::{
    art::*,
    scene::{Prop, Scene},
    Fx, Input, Play,
};
use crate::experiments::foes::Species;

use crate::{characters::Character, experiments::swarm_core::Rng};
const FIRST: [&str; 5] = ["..bbrr.k", "r.rrbb..", "srr.b.rr", "bb.vvv.r", "..v....D"];
const DEPTH: usize = 8;
const SKILL: R = R::new(19, 204, 102, 59);
const ITEMS: [(&str, &str, &str); 6] = [
    ("PRISM", "SWAP COLOR ONCE", "triple-green-shell"),
    ("WARD", "3 KILLS BLOCK HITS", "blue-shell"),
    ("BOOTS", "+2 MOVES PER FLOOR", "mushroom"),
    ("FANG", "4 KILLS HEAL 1", "red-shell"),
    ("ORB", "DOUBLE CHARGE", "thunder-bolt"),
    ("CROWN", "DOUBLE CHAIN SCORE", "star"),
];
fn skill(c: Character) -> (&'static str, &'static str) {
    match c {
        Character::Mario => ("RAINBOW", "ALL COLORS THIS DASH"),
        Character::Bowser => ("ROAR", "BURN ALL ADJACENT FOES"),
        Character::Link => ("SHIELD", "BLOCK 2 HITS"),
        Character::YoungLink => ("REWIND", "GAIN 2 MOVES"),
        Character::Banjo => ("HONEY", "HEAL 2 HEARTS"),
        Character::Smash(_) => ("SMASH", "DOUBLE DAMAGE AND SCORE"),
    }
}
// Cut one route across the floor before scattering optional treasure. Each
// stretch has one element, so every key is reachable without a particular item.
fn floor_plan(seed: u64, depth: usize) -> ([u8; 40], [usize; 8]) {
    let mut rng = Rng::new(seed.wrapping_add(3571 * depth as u64));
    let mut tiles = [b'.'; 40];
    for t in &mut tiles {
        *t = match rng.below(14) {
            0..=2 => b'#',
            3 => b'!',
            4 => b'G',
            5..=6 => b'.',
            _ => TYPES[rng.below(3) as usize],
        };
    }
    let mut route = [0; 8];
    let mut y = rng.below(5) as i32;
    let first = rng.below(3) as usize;
    let flip = rng.chance(0.5);
    for (x, n) in route.iter_mut().enumerate() {
        y = (y + rng.below(3) as i32 - 1).clamp(0, 4);
        *n = y as usize * 8 + if flip { 7 - x } else { x };
        tiles[*n] = match x {
            0 => b's',
            7 => b'D',
            3 => b'k',
            5 if depth >= 3 => b'k',
            1 | 2 => TYPES[first],
            _ => TYPES[(first + 1) % 3],
        };
    }
    // A cache and a blast tile off the direct path always offer a detour.
    for (x, c) in [(2, b'G'), (5, b'!')] {
        let n = route[x];
        tiles[if n >= 16 { n - 8 } else { n + 8 }] = c;
    }
    (tiles, route)
}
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
    R::new(50 + j as i32 * 182, 102, 174, 133)
}
pub(super) struct Dungeon {
    floor: usize,
    seed: u64,
    gear: u8,
    gold: u32,
    charge: u32,
    shield: u32,
    empowered: bool,
    boss: i32,
    element: u8,
    previous: u8,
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
            seed: super::run_seed(),
            gear: 0,
            gold: 0,
            charge: 0,
            shield: 0,
            empowered: false,
            boss: 0,
            element: 0,
            previous: 0,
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
        if self.floor == 0 {
            self.tiles.copy_from_slice(FIRST.concat().as_bytes());
        } else {
            self.tiles = floor_plan(self.seed, self.floor).0;
        }
        self.boss = match self.floor {
            2 => 3,
            5 => 4,
            7 => 4,
            _ => 0,
        };
        self.previous = 0;
        self.empowered = false;
        self.pos = self.tiles.iter().position(|&c| c == b's').unwrap();
        self.tiles[self.pos] = b'.';
        self.turns = 10 + 2 * self.has(2) as i32;
        self.choice = false;
        self.until = 0.;
        self.combo = 0;
    }
    fn has(&self, id: usize) -> bool {
        self.gear & (1 << id) != 0
    }
    fn draft(&self) -> [usize; 2] {
        let mut rng = Rng::new(self.seed.wrapping_add(self.floor as u64));
        let mut free: Vec<_> = (0..ITEMS.len()).filter(|&j| !self.has(j)).collect();
        let mut out = [ITEMS.len(); 2];
        for v in &mut out {
            if !free.is_empty() {
                *v = free.swap_remove(rng.below(free.len() as u32) as usize);
            }
        }
        out
    }
    fn use_skill(&mut self, fx: &mut Fx) {
        let (_, text) = skill(fx.hero);
        self.message = text;
        self.until = fx.time + 1.4;
        if self.charge < 4 || self.empowered {
            if !self.empowered {
                self.message = "CLEAR FOES TO CHARGE YOUR SKILL";
            }
            return;
        }
        self.charge = 0;
        fx.cue = Some("teleport");
        match fx.hero {
            Character::Link => self.shield += 2,
            Character::YoungLink => self.turns += 2,
            Character::Banjo => self.hp = (self.hp + 2).min(5),
            Character::Bowser => {
                for (j, c) in self.tiles.iter_mut().enumerate() {
                    if near(j, self.pos) && TYPES.contains(c) {
                        *c = b'.';
                        let (x, y) = xy(j);
                        fx.burst(x, y, ROSE);
                        self.boss = (self.boss - 1).max(0);
                        fx.score += 80;
                    }
                }
            }
            _ => self.empowered = true,
        }
    }
    fn marked(&self, n: usize) -> bool {
        if self.boss == 0 {
            return false;
        }
        match self.floor {
            2 => n / 8 == self.turns as usize % 5,
            5 => n % 8 == self.turns as usize % 8 || n % 8 == (self.turns as usize + 1) % 8,
            _ => (n % 8 + n / 8 + self.turns as usize) % 3 == 0,
        }
    }
    fn keys(&self) -> usize {
        self.tiles.iter().filter(|&&t| t == b'k').count()
    }
    fn danger(&self, n: usize) -> bool {
        self.marked(n)
            || self.tiles.iter().enumerate().any(|(j, t)| {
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
        if kinds.len() > 1 + self.wild as usize && !(self.empowered && fx.hero == Character::Mario) {
            self.message = if self.wild { "PRISM ALLOWS ONE COLOR CHANGE" } else { "ONE FOE COLOR PER DASH" };
            self.until = fx.time + 1.;
            return;
        }
        if c == b'D' && self.boss > 0 {
            self.message = "BREAK THE GUARDIAN WITH CHAINS";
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
        } else if c == b'G' {
            self.gold += 4;
            fx.burst(x, y, GOLD);
        } else if c == b'k' {
            fx.score += 250;
            fx.burst(x, y, GOLD)
        } else if TYPES.contains(&c) {
            self.combo += 1;
            self.element = c;
            fx.burst(x, y, ICE)
        }
        if !self.path.is_empty() {
            return;
        }
        self.dash = false;
        let danger = self.danger(n);
        self.turns -= 1;
        let boost = if self.empowered && matches!(fx.hero, Character::Smash(_)) { 2 } else { 1 };
        self.empowered = false;
        self.charge = (self.charge + self.combo * (1 + self.has(4) as u32)).min(4);
        self.gold += self.combo;
        if self.combo >= 4 && self.has(3) {
            self.hp = (self.hp + 1).min(5);
        }
        let mut damage = self.combo * boost;
        if self.element != 0 && self.previous != 0 && self.element != self.previous {
            let pair = [self.element, self.previous];
            if pair.contains(&b'r') && pair.contains(&b'b') {
                self.shield += 1;
                self.message = "STEAM   /   SHIELD +1";
            } else if pair.contains(&b'b') {
                self.turns += 1;
                self.message = "FROST   /   MOVE +1";
            } else {
                damage += 2;
                fx.score += 300;
                self.message = "FLARE   /   +2 DAMAGE";
            }
            self.until = fx.time + 1.;
        }
        self.previous = self.element;
        self.boss = (self.boss - damage as i32).max(0);
        fx.score += self.combo * self.combo * 40 * boost * (1 + self.has(5) as u32);
        if c == b'D' {
            fx.score += self.turns as u32 * 100 + 500;
            fx.cue = Some("star_sound");
            if self.floor + 1 == DEPTH {
                fx.end = Some(true)
            } else {
                self.choice = true;
            }
            return;
        }
        if danger && !(self.guard && self.combo >= 3) {
            if self.shield > 0 {
                self.shield -= 1;
                self.message = "BLOCKED";
                self.until = fx.time + 0.8;
            } else {
                self.hp -= 1;
                fx.burst(x, y, ROSE);
                self.message = "TOO CLOSE!   /   LOST A HEART";
                self.until = fx.time + 1.1;
            }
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
            if let Some(j) = (0..3).find(|&j| i.hit(pick(j)) || i.choice == Some(j)) {
                if j == 0 {
                    self.hp = (self.hp + 3).min(5);
                } else {
                    let id = self.draft()[j - 1];
                    if j == 2 {
                        if self.gold < 6 {
                            return;
                        }
                        self.gold -= 6;
                        self.hp = (self.hp + 1).min(5);
                    }
                    if id < ITEMS.len() {
                        self.gear |= 1 << id;
                    } else {
                        fx.score += 1200;
                    }
                    self.guard = self.has(1);
                    self.wild = self.has(0);
                }
                self.floor += 1;
                self.load();
                fx.cue = Some("teleport");
            }
            return;
        }
        if i.hit(SKILL) || i.accept {
            self.use_skill(fx);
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
                self.element = 0;
                self.timer = 0.;
                self.until = 0.;
            } else {
                self.path.clear()
            }
        }
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        // Stalactites, hanging lamps and a glowing underground river.
        let lava = [ROSE, VIOLET, ICE, GOLD][self.floor % 4];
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
        if self.boss > 0 {
            let species = match self.floor {
                2 => Species::Grublin,
                5 => Species::Octorok,
                _ => Species::Snippet,
            };
            if !scene.foe(51, species, 572., 100., 15., fx.time) {
                scene.prop(Prop::Boo, 572., 76., 44., 0.);
            }
            label(f, 572, 103, &format!("BOSS  {}", self.boss), 2, ROSE);
        } else {
            {
                let x = 572;
                for j in 0..9 {
                    f.ring(x as f32, (33 + j * 7) as f32, 4., 1.5, rgb(0x797498));
                }
                f.disc(x as f32, 95., 23. + (fx.time * 6.).sin() * 3., with_alpha(GOLD, 46));
                if !scene.prop(Prop::Star, x as f32, 95., 34., (fx.time * 1.8).sin()) {
                    jewel(f, x, 95, 14, GOLD);
                }
            }
        }
        bar(f, &format!("DUNGEON CHAIN  {}/8", self.floor + 1), fx.score, self.hp);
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
            if self.marked(j) {
                f.frame(r, ROSE);
                f.frame(r.inflate(-1), ROSE);
                label(f, x - 15, y - 18, "!", 1, ROSE);
            }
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
                b'G' => {
                    if !scene.draw(f, "star", r.inflate(-7)) {
                        jewel(f, x, y, 15, GOLD);
                    }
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
                    let tint = if self.keys() == 0 && self.boss == 0 { ICE } else { GOLD };
                    f.disc(x as f32, y as f32 - 5., 16., tint);
                    rect(f, x - 16, y - 7, 32, 24, tint);
                    rect(f, x - 12, y - 6, 24, 23, INK);
                    label(f, x, y - 3, if self.keys() == 0 && self.boss == 0 { "GO" } else { "X" }, 2, tint)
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
                format!("{} / 4", self.charge)
            },
            1,
            GOLD,
        );
        label(f, 570, 243, &format!("{} GOLD", self.gold), 1, GOLD);
        label(f, 570, 257, &format!("{} WARDS", self.shield), 1, ICE);
        for j in 0..ITEMS.len() {
            if self.has(j) {
                let r = R::new(32 + 26 * (j % 3) as i32, 42 + 26 * (j / 3) as i32, 22, 22);
                if !scene.draw(f, ITEMS[j].2, r) {
                    panel(f, r, GOLD);
                    label(f, r.center().0, r.y + 4, &ITEMS[j].0[..1], 2, PAPER);
                }
            }
        }
        if self.previous != 0 {
            label(
                f,
                70,
                98,
                match self.previous {
                    b'r' => "FIRE",
                    b'b' => "ICE",
                    _ => "STORM",
                },
                2,
                PAPER,
            );
        }
        if self.choice {
            scene.clear();
            rect(f, 0, 33, 640, 287, with_alpha(INK, 220));
            label(f, 320, 58, &format!("CAMP   /   {} GOLD", self.gold), 3, GOLD);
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
            hint(f, "PICK ONE   /   EQUIPMENT LASTS ALL RUN");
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
            if self.boss > 0 {
                hint(f, "CHAIN FOES TO HIT BOSS   /   AVOID RED RIMS");
                return;
            }
            hint(
                f,
                if self.keys() == 0 && self.boss == 0 {
                    "DOOR OPEN!   /   TRACE TO GO"
                } else {
                    "DRAG FROM HERO   /   MATCH FOES + GET KEYS"
                },
            )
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
    fn random_floors_allow_a_no_gear_clear_and_keep_detours() {
        for seed in 0..150 {
            for depth in 1..DEPTH {
                let mut g = Dungeon::new();
                g.seed = seed;
                g.floor = depth;
                g.load();
                let (_, p) = floor_plan(seed, depth);
                assert!(g.tiles.contains(&b'G') && g.tiles.contains(&b'!'));
                let mut fx = Fx::default();
                for path in [&p[..4], &p[3..7], &p[6..]] {
                    draw(&mut g, &mut fx, path);
                }
                assert_eq!((g.pos, g.keys(), g.boss), (p[7], 0, 0), "{seed} {depth}");
                assert!(g.choice || fx.end == Some(true));
            }
        }
    }
    #[test]
    fn mixing_elements_and_charged_abilities_have_distinct_effects() {
        let mut g = Dungeon::new();
        let mut fx = Fx::default();
        g.tiles.fill(b'.');
        g.tiles[17] = b'r';
        g.tiles[18] = b'b';
        draw(&mut g, &mut fx, &[16, 17]);
        draw(&mut g, &mut fx, &[17, 18]);
        assert_eq!(g.shield, 1);
        fx.hero = Character::Link;
        g.charge = 4;
        g.use_skill(&mut fx);
        assert_eq!(g.shield, 3);
        g.use_skill(&mut fx);
        assert_eq!(g.shield, 3);
        fx.hero = Character::Banjo;
        g.hp = 2;
        g.charge = 4;
        g.use_skill(&mut fx);
        assert_eq!(g.hp, 4);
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
        g.pos = 38;
        draw(&mut g, &mut fx, &[38, 39]);
        assert_eq!(g.pos, 38);
        g.load();
        draw(&mut g, &mut fx, &[16, 17, 18, 11, 4, 5, 6, 7]);
        draw(&mut g, &mut fx, &[7, 15, 23, 31, 39]);
        for depth in 1..DEPTH {
            assert!(g.choice);
            g.tick(0.01, Input { choice: Some(0), ..Default::default() }, &mut fx);
            let (_, p) = floor_plan(g.seed, depth);
            draw(&mut g, &mut fx, &p[..4]);
            draw(&mut g, &mut fx, &p[3..7]);
            draw(&mut g, &mut fx, &p[6..]);
            assert_eq!(g.pos, p[7]);
        }
        assert_eq!(fx.end, Some(true));
    }
}
