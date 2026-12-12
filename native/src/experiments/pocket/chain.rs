use super::{
    art::*,
    scene::{Prop, Scene},
    Fx, Input, Play,
};
use crate::experiments::foes::Species;

use crate::{characters::Character, experiments::swarm_core::Rng};
#[path = "catacombs.rs"]
mod catacombs;
use catacombs::ROOMS;
const MAP: R = R::new(18, 46, 102, 47);
const BACK: R = R::new(18, 256, 104, 45);
const RISK: R = R::new(132, 239, 376, 41);
const SAVE: &str = "dungeon_chain_v2";
const EVENTS: [&str; 3] = ["DESCENT", "HUNT", "DAILY"];
fn tab(j: usize) -> R {
    R::new(59 + j as i32 * 176, 12, 168, 49)
}
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Ledger {
    medals: [u8; 12],
    records: [u32; 3],
    daily: u64,
}
impl Ledger {
    fn stars(&self) -> u32 {
        self.medals.iter().map(|m| (m & 7).count_ones()).sum()
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Event {
    Descent,
    Hunt,
    Daily,
}
impl Event {
    fn length(self) -> usize {
        if self == Self::Descent {
            ROOMS.len()
        } else {
            4
        }
    }
    fn room(self, stage: usize, seed: u64) -> usize {
        match self {
            Self::Descent => stage,
            Self::Hunt => stage * 3 + 2,
            Self::Daily if stage == 3 => 11,
            Self::Daily => stage * 3 + Rng::new(seed.wrapping_add(103 * stage as u64)).below(3) as usize,
        }
    }
}
fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() / 86400
}
const SKILL: R = R::new(19, 204, 102, 59);
const ITEMS: [(&str, &str, &str); 10] = [
    ("PRISM", "SWAP COLOR ONCE", "triple-green-shell"),
    ("WARD", "3 KILLS BLOCK HITS", "blue-shell"),
    ("BOOTS", "+2 MOVES PER FLOOR", "mushroom"),
    ("FANG", "4 KILLS HEAL 1", "red-shell"),
    ("ORB", "DOUBLE CHARGE", "thunder-bolt"),
    ("CROWN", "DOUBLE CHAIN SCORE", "star"),
    ("MAGNET", "PULL NEARBY GOLD", "triple-green-shell"),
    ("VOLT", "REACTIONS HIT FOR +3", "thunder-bolt"),
    ("CLOAK", "ONE WARD EACH ROOM", "boo"),
    ("LENS", "KEYS GIVE A MOVE", "mushroom"),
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
fn explode(tiles: &mut [u8; 40], origin: usize, mut impact: impl FnMut(usize, u8)) {
    tiles[origin] = b'.';
    let mut bombs = vec![origin];
    while let Some(n) = bombs.pop() {
        for (j, t) in tiles.iter_mut().enumerate() {
            if !near(n, j) {
                continue;
            }
            if *t == b'!' {
                bombs.push(j);
            } else if !TYPES.contains(t) && *t != b'%' {
                continue;
            }
            impact(j, *t);
            *t = b'.';
        }
    }
}
#[derive(Clone)]
pub(super) struct Dungeon {
    event: Event,
    stage: usize,
    ledger: Ledger,
    map: bool,
    started: bool,
    risk: bool,
    relic: bool,
    steps: usize,
    hurt: bool,
    shocked: bool,

    floor: usize,
    seed: u64,
    gear: u16,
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
    message: &'static str,
    until: f32,
}
impl Dungeon {
    pub fn new() -> Self {
        let ledger = if cfg!(test) {
            Ledger::default()
        } else {
            super::store::get(SAVE).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
        };
        let mut d = Self {
            event: Event::Descent,
            stage: 0,
            ledger,
            map: false,
            started: false,
            risk: false,
            relic: false,
            steps: 0,
            hurt: false,
            shocked: false,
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
            message: "",
            until: 0.,
        };
        d.setup(Event::Descent);
        d
    }
    fn setup(&mut self, event: Event) {
        self.event = event;
        self.stage = 0;
        self.risk = event == Event::Daily;
        if self.risk {
            self.seed = today();
            if self.ledger.daily != self.seed {
                self.ledger.records[2] = 0;
                self.ledger.daily = self.seed;
            }
        } else {
            self.seed = super::run_seed();
        }
        let stars = if event == Event::Descent { self.ledger.stars() } else { 0 };
        self.shield = (stars >= 6) as u32;
        self.charge = if stars >= 12 { 4 } else { 0 };
        self.gold = if stars >= 24 { 6 } else { 0 };
        self.map = false;
        self.load();
    }
    fn load(&mut self) {
        self.floor = self.event.room(self.stage, self.seed);
        self.tiles = catacombs::board(self.seed, self.floor);
        self.boss = ROOMS[self.floor].boss;
        self.steps = 0;
        if self.has(8) {
            self.shield += 1;
        }
        self.relic = false;
        self.hurt = false;
        self.shocked = false;
        self.path.clear();
        self.last = None;
        self.dash = false;
        self.previous = 0;
        self.empowered = false;
        self.pos = self.tiles.iter().position(|&c| c == b's').unwrap();
        self.tiles[self.pos] = b'.';
        self.turns = ROOMS[self.floor].par + if self.risk { 3 } else { 5 } + 2 * self.has(2) as i32;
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
        let t = self.steps;
        match self.floor {
            2 => n / 8 == t % 5,
            5 => n % 8 == t % 8 || n % 8 == 7 - t % 8,
            8 => (n % 8 + n / 8 + t) % 4 == 0,
            _ => (n % 8 + t) % 4 == 0 || n / 8 == (t * 2) % 5,
        }
    }
    fn weakness(&self) -> u8 {
        TYPES[(self.floor / 3 + self.steps) % 3]
    }
    fn exit_open(&self) -> bool {
        self.boss == 0 && self.keys() == 0 && !self.tiles.contains(&b'P') && (!self.risk || self.relic)
    }
    fn well(&self, n: usize) -> usize {
        if self.tiles[n] == b'O' {
            (0..40).find(|&j| j != n && self.tiles[j] == b'O').unwrap_or(n)
        } else {
            n
        }
    }
    fn keys(&self) -> usize {
        self.tiles.iter().filter(|&&t| t == b'k').count()
    }
    fn threatened(&self, n: usize) -> bool {
        self.marked(n) || self.shocked || self.tiles.iter().enumerate().any(|(j, c)| TYPES.contains(c) && near(n, j))
    }
    fn warn(&mut self, fx: &Fx, s: &'static str) {
        self.message = s;
        self.until = fx.time + 1.2;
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
        if matches!(c, b'|' | b'D') && self.tiles.iter().enumerate().any(|(j, &v)| v == b'P' && !self.path.contains(&j)) {
            self.warn(fx, "LIGHT EVERY GREEN RUNE TO OPEN THE BARS");
            return;
        }
        // Count only foes still standing when the trace reaches them. A bomb
        // can clear a mixed-color passage (including linked bombs) mid-dash.
        let mut remaining = self.tiles;
        let mut kinds = Vec::new();
        for m in self.path.iter().copied().skip(1).chain([n]) {
            let t = remaining[m];
            if t == b'!' {
                explode(&mut remaining, m, |_, _| {});
            } else if t == b'%' {
                self.warn(fx, "BLAST CRACKED WALLS WITH A BOMB");
                return;
            } else if TYPES.contains(&t) && kinds.last() != Some(&t) {
                kinds.push(t);
            }
        }
        if kinds.len() > 1 + self.has(0) as usize && !(self.empowered && fx.hero == Character::Mario) {
            self.message = if self.has(0) { "PRISM ALLOWS ONE COLOR CHANGE" } else { "ONE FOE COLOR PER DASH" };
            self.until = fx.time + 1.;
            return;
        }
        if c == b'D' && self.risk && !self.relic && !self.path.iter().any(|&m| self.tiles[m] == b'*') {
            self.warn(fx, "TAKE THE STAR BEFORE LEAVING");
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
    fn start_dash(&mut self) {
        self.started = true;
        self.dash = true;
        self.path.remove(0);
        self.combo = 0;
        self.element = 0;
        self.timer = 0.09;
        self.until = 0.;
        self.hurt = false;
        self.shocked = false;
    }
    // Preview uses the same ordered resolution as a real lift. Persistence is
    // confined to tick so hovering a route can never grant rewards.
    fn forecast(&self, hero: Character) -> (Self, u32) {
        let mut next = self.clone();
        let mut fx = Fx { hero, ..Default::default() };
        next.start_dash();
        while next.dash {
            next.dash_step(&mut fx);
        }
        (next, fx.score)
    }
    fn dash_step(&mut self, fx: &mut Fx) {
        self.pos = self.path.remove(0);
        let n = self.pos;
        let (x, y) = xy(n);
        let c = self.tiles[n];
        if c == b'^' && self.steps % 2 == 0 {
            self.shocked = true;
            fx.burst(x, y, ROSE);
        }
        if !matches!(c, b'O' | b'^') {
            self.tiles[n] = b'.';
        }
        if c == b'!' {
            explode(&mut self.tiles, n, |j, t| {
                if TYPES.contains(&t) {
                    self.combo += 1;
                }
                let (a, b) = xy(j);
                fx.burst(a, b, if t == b'%' { GOLD } else { VIOLET });
            });
            fx.cue = Some("break_box");
        } else if c == b'P' {
            if !self.tiles.contains(&b'P') {
                for tile in &mut self.tiles {
                    if *tile == b'|' {
                        *tile = b'.';
                    }
                }
                self.warn(fx, "RUNES LIT   /   BARS OPEN");
            } else {
                self.warn(fx, "RUNE LIT   /   FIND THE NEXT");
            }
            fx.burst(x, y, ICE);
            fx.cue = Some("teleport");
        } else if c == b'*' {
            self.relic = true;
            fx.score += 750;
            self.gold += 2;
            fx.burst(x, y, GOLD);
            self.warn(fx, "STAR SECURED   /   +750");
            fx.cue = Some("star_sound");
        } else if c == b'G' {
            self.gold += 4;
            fx.burst(x, y, GOLD);
        } else if c == b'k' {
            if self.has(9) {
                self.turns += 1;
            }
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
        self.pos = self.well(n);
        if self.pos != n {
            let (a, b) = xy(self.pos);
            fx.burst(x, y, VIOLET);
            fx.burst(a, b, ICE);
            fx.cue = Some("teleport");
            self.warn(fx, "WELL JUMP");
        }
        let (x, y) = xy(self.pos);
        if self.has(6) {
            for (j, c) in self.tiles.iter_mut().enumerate() {
                if *c == b'G' && near(self.pos, j) {
                    self.gold += 4;
                    *c = b'.';
                    let (a, b) = xy(j);
                    fx.burst(a, b, GOLD);
                }
            }
        }
        // Reaching the door escapes nearby enemies, but the hero still
        // crosses any live bolts that were on the way to it.
        let danger = if c == b'D' { self.shocked } else { self.threatened(self.pos) };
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
            if self.has(7) {
                damage += 3;
                fx.score += 150;
            }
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
        if self.boss > 0 && self.element == self.weakness() {
            damage += self.combo;
            match self.floor {
                2 => self.gold += 2,
                5 => self.shield += 1,
                8 => self.turns += 1,
                _ => damage += self.combo,
            }
            self.warn(fx, "WEAK SPOT   /   CRITICAL HIT");
        }
        if self.boss > 0 && damage > 0 {
            self.boss = (self.boss - damage as i32).max(0);
            fx.burst(570, 86, if self.boss == 0 { GOLD } else { ROSE });
            if self.boss == 0 {
                self.warn(fx, "GUARDIAN DOWN");
                fx.cue = Some("star_sound");
            }
        }
        self.steps += 1;
        fx.score += self.combo * self.combo * 40 * boost * (1 + self.has(5) as u32);
        if danger && !(self.has(1) && self.combo >= 3) {
            if self.shield > 0 {
                self.shield -= 1;
                self.message = "BLOCKED";
                self.until = fx.time + 0.8;
            } else {
                self.hurt = true;
                self.hp -= 1;
                fx.burst(x, y, ROSE);
                self.message = "HIT   /   LOST A HEART";
                self.until = fx.time + 1.1;
            }
        }
        if self.hp <= 0 {
            fx.end = Some(false);
            return;
        }
        if c == b'D' {
            fx.score += self.turns as u32 * 100 + 500;
            fx.cue = Some("star_sound");
            if self.risk {
                fx.score += 1200;
                self.gold += 6;
                self.shield += 1;
            }
            if self.stage + 1 == self.event.length() {
                fx.end = Some(true)
            } else {
                self.choice = true;
            }
            return;
        }
        if self.turns == 0 {
            fx.end = Some(false)
        }
    }
    fn save_progress(&mut self, fx: &mut Fx) {
        if self.choice || fx.end == Some(true) {
            let medal = 1 | ((self.relic as u8) << 1) | (((self.steps as i32 <= ROOMS[self.floor].par) as u8) << 2);
            self.ledger.medals[self.floor] |= medal;
        }
        let j = self.event as usize;
        self.ledger.records[j] = self.ledger.records[j].max(fx.score);
        if !cfg!(test) {
            super::store::set(SAVE, serde_json::json!(&self.ledger));
        }
        if fx.end.is_some() {
            let reason = if self.hp <= 0 {
                "NO HEARTS"
            } else if self.turns == 0 && fx.end == Some(false) {
                "NO MOVES"
            } else {
                "CLEAR"
            };
            fx.summary =
                format!("{}  {}   /   BEST {}   /   {} STARS", EVENTS[j], reason, self.ledger.records[j], self.ledger.stars());
        }
    }
}
impl Play for Dungeon {
    fn restart(&mut self) -> bool {
        let event = self.event;
        let ledger = self.ledger.clone();
        *self = Self::new();
        self.ledger = ledger;
        self.setup(event);
        true
    }
    fn cancel(&mut self) {
        if !self.dash {
            self.last = None;
            self.path.clear()
        }
    }
    fn tick(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        if self.dash {
            self.timer -= dt;
            if self.timer <= 0. {
                self.timer += 0.09;
                self.dash_step(fx);
                if self.choice || fx.end.is_some() {
                    self.save_progress(fx);
                }
            }
            return;
        }
        if self.map {
            if !self.started {
                for (j, event) in [Event::Descent, Event::Hunt, Event::Daily].into_iter().enumerate() {
                    if i.hit(tab(j)) || i.choice == Some(j) {
                        self.setup(event);
                        fx.cue = Some("teleport");
                        return;
                    }
                }
            }
            if i.hit(BACK) || i.accept {
                self.map = false;
            }
            return;
        }
        if self.choice {
            if self.event != Event::Daily && (i.hit(RISK) || i.choice == Some(3)) {
                self.risk = !self.risk;
                fx.cue = Some("coin_bounce");
                return;
            }
            if let Some(j) = (0..3).find(|&j| i.hit(pick(j)) || i.choice == Some(j)) {
                if j == 0 {
                    self.hp = (self.hp + 3).min(5);
                } else {
                    let id = self.draft()[j - 1];
                    if j == 2 {
                        if self.gold < 6 {
                            self.warn(fx, "NEED SIX GOLD   /   PICK A FREE CARD");
                            fx.cue = Some("bonk");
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
                }
                self.stage += 1;
                self.load();
                fx.cue = Some("teleport");
            }
            return;
        }
        if i.hit(MAP) || i.choice == Some(4) {
            self.cancel();
            self.map = true;
            return;
        }
        if i.hit(SKILL) || i.accept {
            if self.charge >= 4 {
                self.started = true;
            }
            self.use_skill(fx);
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
                self.start_dash();
            } else {
                self.path.clear()
            }
        }
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        self.draw(f, fx, scene)
    }
}

#[path = "crypt.rs"]
mod crypt;
#[cfg(test)]
#[path = "expedition_tests.rs"]
mod tests;
