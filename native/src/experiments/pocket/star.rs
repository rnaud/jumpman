use super::{
    art::*,
    scene::{Prop, Scene},
    Fx, Input, Play,
};
use crate::experiments::foes::Species;

use crate::characters::Character;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Event {
    Tower,
    Rush,
    Blitz,
}
const EVENTS: [Event; 3] = [Event::Tower, Event::Rush, Event::Blitz];
const MODES: [&str; 3] = ["TOWER", "RUSH", "BLITZ"];
const SAVE: &str = "starbreaker_events_v1";
fn tab(n: usize) -> R {
    R::new(12, 64 + n as i32 * 60, 73, 51)
}
const CAST: R = R::new(553, 192, 74, 66);
const CHARGE: u32 = 8;
fn talent(c: Character) -> (&'static str, &'static str) {
    match c {
        Character::Mario => ("NOVA", "SPLIT INTO THREE"),
        Character::Bowser => ("BLAZE", "DOUBLE DAMAGE"),
        Character::Link => ("GUARD", "SAVE NEXT MISS"),
        Character::YoungLink => ("FOCUS", "SLOW TIME"),
        Character::Banjo => ("WINGS", "EXTRA WIDE PADDLE"),
        Character::Smash(_) => ("SMASH", "BREAK ARMOR"),
    }
}
// A dot leaves a channel. Foes, armor, stars and bombs occupy the same
// 9-column grid. Bosses roam above two shorter rows of escorts.
const WAVES: [(&str, &[&str]); 12] = [
    ("FUSE HALL", &[".oao*oao.", "oo.b.b.oo", ".oo...oo."]),
    ("CROSS FIRE", &["aooo*oooa", ".ab...ba.", "..ooooo..", "...a.a..."]),
    ("STAMPEDE", &["oa.....ao", "..bo.ob.."]),
    ("SKY GATES", &["...o*o...", "..ao.oa..", ".ab...ba.", "ao.....oa"]),
    ("SLIPSTREAM", &["ao..*..oa", "boa...aob", "..oaoao..", "...b.b..."]),
    ("NIGHT PACK", &[".oa.b.ao.", "o..a.a..o"]),
    ("FOUNDRY", &["aao.*.oaa", ".ob...bo.", "..ao.oa..", "...obo..."]),
    ("RICOCHET", &[".aob*boa.", "o..a.a..o", "ao.....oa", "..ao.oa.."]),
    ("WHITEOUT", &["a..obo..a", ".oa...ao."]),
    ("ECLIPSE", &["b..a*a..b", "oa.o.o.ao", ".oa.b.ao.", "..aa.aa.."]),
    ("NIGHTFALL", &["aaoo*ooaa", ".b.a.a.b.", "ao..b..oa", ".oao.oao."]),
    ("LAST LIGHT", &["aob.a.boa", "..ao.oa.."]),
];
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
    vy: f32,
    vx: f32,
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
    event: Event,
    records: [u32; 3],
    started: bool,
    clock: f32,
    aim: f32,
    charge: u32,
    focus: f32,
    wings: f32,
    last_hit: f32,
    volley: u32,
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
    warning_phase: u8,
    tilt: f32,
    lives: i32,
    paddle: f32,
    anchor: Option<(f32, f32, f32)>,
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
            event: Event::Tower,
            records: if cfg!(test) {
                [0; 3]
            } else {
                super::store::get(SAVE).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
            },
            started: false,
            clock: 90.,
            aim: 0.36,
            charge: 0,
            focus: 0.,
            wings: 0.,
            last_hit: 0.,
            volley: 0,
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
            warning_phase: 1,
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
    fn select(&mut self, event: Event) {
        self.event = event;
        self.wave = if event == Event::Rush { 3 } else { 1 };
        self.build();
    }
    fn finish(&mut self, fx: &mut Fx, won: bool) {
        let j = self.event as usize;
        if fx.score > self.records[j] {
            self.records[j] = fx.score;
            if !cfg!(test) {
                super::store::set(SAVE, serde_json::json!(self.records));
            }
        }
        fx.summary = format!("{}   /   WAVE {}   /   EVENT BEST {}", MODES[j], self.wave, self.records[j]);
        fx.end = Some(won);
    }
    fn world(&self) -> usize {
        (self.wave - 1) / 3
    }
    fn warps(&self) -> bool {
        !self.bonus && matches!(self.world(), 1 | 3)
    }
    fn bumpers(&self) -> bool {
        !self.bonus && self.world() >= 2
    }
    fn cast(&mut self, fx: &mut Fx) {
        if self.charge < CHARGE || self.ready {
            return;
        }
        self.charge = 0;
        match fx.hero {
            Character::Mario => {
                if let Some(b) = self.balls.first().copied() {
                    for vx in [-0.62f32, 0.62] {
                        if self.balls.len() < 10 {
                            self.balls.push(Ball { vx, vy: -(1. - vx * vx).sqrt(), ..b });
                        }
                    }
                }
            }
            Character::Bowser => self.rush = 8.,
            Character::Link => self.shield += 1,
            Character::YoungLink => self.focus = 6.,
            Character::Banjo => self.wings = 9.,
            Character::Smash(_) => {
                for b in &mut self.blocks {
                    if b.hp > 1 {
                        b.hp = (b.hp - 2).max(1);
                        b.flash = 0.18;
                    }
                }
                self.rush = 3.;
            }
        }
        fx.burst(self.paddle as i32, 245, ICE);
        fx.cue = Some("star_sound");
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
        self.tilt = 0.;
        self.focus = 0.;
        self.wings = 0.;
        self.volley = 0;
        if boss {
            self.blocks.push(Block { x: 320., home: 320., y: 71., w: 108., h: 48., hp: self.max_hp(), kind: 3, flash: 0. });
        }
        for (row, pattern) in WAVES[self.wave - 1].1.iter().enumerate() {
            for (col, c) in pattern.bytes().enumerate() {
                let kind = match c {
                    b'o' => 0,
                    b'a' => 1,
                    b'*' => 2,
                    b'b' => 5,
                    _ => continue,
                };
                let x = 320. + (col as f32 - 4.) * 48.;
                self.blocks.push(Block {
                    home: x,
                    x,
                    y: (if boss { 115. } else { 63. }) + row as f32 * 29.,
                    w: if kind == 5 { 27. } else { 42. },
                    h: 24.,
                    hp: if kind == 1 { 2 } else { 1 },
                    kind,
                    flash: 0.,
                });
            }
        }
        // Fracture the wings to create bank shots through the side passages.
        if !self.bumpers() {
            for side in [-1., 1.] {
                let x = 320. + side * if self.wave % 2 == 0 { 117. } else { 162. };
                self.blocks.push(Block {
                    x,
                    home: x,
                    y: 182.,
                    w: if boss { 44. } else { 62. },
                    h: 15.,
                    hp: 2,
                    kind: 4,
                    flash: 0.,
                });
            }
        }
        self.serve()
    }
    fn max_hp(&self) -> i32 {
        match self.wave {
            3 => 7,
            6 => 12,
            9 => 15,
            _ => 19,
        }
    }
    fn serve(&mut self) {
        self.ready = true;
        self.aim = 0.36;
        self.last_hit = self.elapsed;
        self.balls.clear();
        self.drops.clear();
        self.target = 0.;
        self.next_attack = self.elapsed + 3.;
        self.paddle = 320.;
        self.combo = 0;
        self.anchor = None;
    }
    fn launch(&mut self) {
        self.started = true;
        self.ready = false;
        for j in 0..=self.powers[1].min(3) {
            let dx = [self.aim, -0.52, 0.72, -0.18][j as usize];
            self.balls.push(Ball { x: self.paddle, y: PAD - 6., vx: dx, vy: -(1f32 - dx * dx).sqrt() });
        }
    }
    fn width(&self) -> f32 {
        42. + self.powers[3] as f32 * 8. + if self.wings > 0. { 30. } else { 0. } - if self.tilt > 0. { 15. } else { 0. }
    }
    fn choices(&self) -> [usize; 3] {
        let mut rng = crate::experiments::swarm_core::Rng::new(self.seed.wrapping_add(self.wave as u64));
        let caps = [3, 3, 3, 3, 0, 2, 2, 1];
        let mut pool: Vec<_> = (0..8).filter(|&j| self.powers[j] < caps[j]).collect();
        let mut out = [4; 3];
        for (n, slot) in out.iter_mut().enumerate() {
            if n == 2 && self.lives <= 2 && self.event != Event::Blitz {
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
    // The targeting reticle and the actual volley use the same paths.
    // Each tuple is a start x, horizontal speed and landing x.
    fn attack(&self) -> Vec<(f32, f32, f32)> {
        let mut shots = vec![];
        let mut add = |start: f32, end: f32| {
            let start = start.clamp(LEFT + 10., RIGHT - 10.);
            let end = end.clamp(LEFT + 10., RIGHT - 10.);
            if !shots.iter().any(|&(_, _, x): &(f32, f32, f32)| (x - end).abs() < 36.) {
                shots.push((start, (end - start) * self.drop_speed() / (PAD - 105.), end));
            }
        };
        let x = self.target;
        match self.wave {
            3 => add(x, x),
            6 => {
                let sign = if self.volley % 2 == 0 { 1. } else { -1. };
                add(x + sign * 145., x);
                if self.warning_phase >= 2 {
                    add(x - sign * 125., x + sign * 90.);
                }
            }
            9 => {
                add(x, x);
                for d in [-1., 1.] {
                    add(x + d * 42., x + d * (72. + 9. * self.warning_phase as f32));
                }
            }
            _ => {
                let gap = ((self.volley as usize * 3) + self.warning_phase as usize) % 5;
                for n in 0..5 {
                    if n != gap && n != (gap + 1) % 5 && (self.warning_phase > 1 || n % 2 == 0) {
                        add(320., 144. + 88. * n as f32);
                    }
                }
            }
        }
        shots
    }
    fn drop_speed(&self) -> f32 {
        113. + 15. * self.warning_phase as f32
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
                self.warning_phase = self.phase;
                self.target = self.paddle;
                fx.cue = Some("bonk");
            }
            if self.elapsed >= self.next_attack {
                for (x, vx, _) in self.attack() {
                    self.drops.push(Drop { x, y: 100., vx, vy: self.drop_speed(), bad: true });
                }
                self.volley += 1;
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
            d.x += d.vx * dt;
            d.y += dt * d.vy;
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
        self.last_hit = self.elapsed;
        self.charge = (self.charge + 1).min(CHARGE);
        self.hit_count += 1;
        if !self.bonus && self.hit_count % 5 == 0 {
            self.drops.push(Drop { x, y, vx: 0., vy: 89., bad: false });
        }
        let mut blasts = vec![];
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
            if b.hp == 0 && b.kind == 5 {
                blasts.push((b.x, b.y));
            }
            if b.hp == 0 && b.kind == 2 && !self.bonus {
                self.vault = self.combo >= 3 && matches!(self.wave, 2 | 5 | 8 | 11);
                fx.score += 500;
            }
        }
        while let Some((x, y)) = blasts.pop() {
            for b in &mut self.blocks {
                if b.hp <= 0 || (b.x - x).hypot(b.y - y) > 73. {
                    continue;
                }
                b.hp -= 1;
                b.flash = 0.15;
                fx.score += 75;
                if b.hp == 0 && b.kind == 5 {
                    blasts.push((b.x, b.y));
                }
                if b.hp == 0 && b.kind == 2 {
                    fx.score += 500;
                    self.vault = self.combo >= 3 && matches!(self.wave, 2 | 5 | 8 | 11);
                }
                fx.burst(b.x as i32, b.y as i32, ROSE);
            }
            fx.cue = Some("bonk");
        }
    }
    fn step(&mut self, dt: f32, fx: &mut Fx) {
        if self.event == Event::Blitz {
            self.clock = (self.clock - dt).max(0.);
            if self.clock <= 0. {
                self.finish(fx, true);
                return;
            }
        }
        self.wings = (self.wings - dt).max(0.);
        self.focus = (self.focus - dt).max(0.);
        let dt = if self.focus > 0. { dt * 0.63 } else { dt };
        self.elapsed += dt;
        self.barrage(dt, fx);
        for b in &mut self.blocks {
            b.flash = (b.flash - dt).max(0.);
            if b.kind == 3 {
                let a = self.elapsed * (1.05 + self.phase as f32 * 0.4);
                let (dx, dy) = match self.wave {
                    3 => (a.sin(), 0.),
                    6 => ((a.sin() * 1.9).tanh(), (a * 2.).sin()),
                    9 => ((a * 0.75).sin(), (a * 1.5).cos()),
                    _ => ((a.sin() + 0.44 * (a * 2.2).cos()) * 0.75, (a * 2.6).cos()),
                };
                b.x = 320. + dx * 139.;
                b.y = 69. + dy * 8.;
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
                if self.warps() && (155.0..=215.).contains(&b.y) {
                    b.vx = -b.vx;
                    b.x = LEFT + RIGHT - b.x;
                    fx.burst(b.x as i32, b.y as i32, VIOLET);
                    fx.cue = Some("teleport");
                }
            }
            if self.bumpers() {
                for x in [198., 442.] {
                    let (dx, dy) = (b.x - x, b.y - 194.);
                    let len = dx.hypot(dy);
                    let dot = b.vx * dx + b.vy * dy;
                    if len < 22. && dot < 0. {
                        let nx = dx / len;
                        let ny = dy / len;
                        b.vx = (b.vx - 2. * dot / len * nx).clamp(-0.94, 0.94);
                        b.vy = (1. - b.vx * b.vx).sqrt() * (b.vy - 2. * dot / len * ny).signum();
                        b.x = x + nx * 22.;
                        b.y = 194. + ny * 22.;
                        fx.burst(x as i32, 194, ICE);
                        fx.cue = Some("coin_bounce");
                    }
                }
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
                // Steer a stalled rally toward the last few targets on a clean return.
                if self.elapsed - self.last_hit > 4. && self.blocks.len() <= 4 {
                    if let Some(goal) = self.blocks.iter().min_by_key(|a| (a.x - b.x).abs() as u32) {
                        b.vx = ((goal.x - b.x) / (goal.x - b.x).hypot(goal.y - b.y)).clamp(-0.94, 0.94);
                    }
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
                    let dx = b.x - brick.x;
                    let dy = b.y - brick.y;
                    if w - dx.abs() < h - dy.abs() {
                        if dx * b.vx >= 0. {
                            continue;
                        }
                        b.vx = -b.vx;
                        b.x = brick.x + dx.signum() * w;
                    } else {
                        if dy * b.vy >= 0. {
                            continue;
                        }
                        b.vy = -b.vy;
                        b.y = brick.y + dy.signum() * h;
                    }
                    let pierce = self.powers[5] > 0 && (self.hit_count + 1) % (4 - self.powers[5] as u32) == 0 && brick.hp == 1;
                    if pierce {
                        b = old;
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
                    if self.event == Event::Blitz {
                        self.clock += 10.;
                    } else {
                        self.lives = (self.lives + 1).min(5);
                    }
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
            } else if self.wave == WAVES.len() {
                self.finish(fx, true);
            } else {
                self.choosing = true;
            }
        } else if self.balls.is_empty() {
            if self.event == Event::Blitz {
                self.clock = (self.clock - 4.).max(0.);
            } else {
                self.lives -= 1;
            }
            fx.burst(self.paddle as i32, 258, ROSE);
            if self.lives == 0 || self.clock <= 0. {
                self.finish(fx, self.event == Event::Blitz);
            } else {
                self.serve()
            }
        }
    }
}
impl Play for Breaker {
    fn restart(&mut self) -> bool {
        let event = self.event;
        *self = Self::new();
        self.select(event);
        true
    }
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
                self.wave += if self.event == Event::Rush { 3 } else { 1 };
                self.choosing = false;
                self.vault = false;
                self.bonus = false;
                self.build();
            }
            return;
        }
        if !self.started {
            if let Some(n) = (0..3).find(|&j| i.hit(tab(j)) || i.choice == Some(j) && !i.accept) {
                self.select(EVENTS[n]);
                fx.cue = Some("coin");
                return;
            }
        }
        if !self.ready && (i.accept || i.hit(CAST)) {
            self.cast(fx);
        }
        if i.press {
            self.anchor = i.origin.or(i.point).map(|(x, y)| (x, y, self.paddle));
        }
        if self.ready {
            if let (Some((start, _, _)), Some((x, _))) = (self.anchor, i.point) {
                if (x - start).abs() > 3. {
                    self.aim = ((x - start) / 133.).clamp(-0.91, 0.91);
                }
            } else {
                self.aim = (self.aim + dt * 1.45 * (i.right as i32 - i.left as i32) as f32).clamp(-0.91, 0.91);
            }
            if i.accept || (i.lift && self.anchor.is_some()) {
                self.anchor = None;
                self.launch();
                fx.cue = Some("coin_bounce");
            } else {
                return;
            }
        } else {
            if let (Some((start, y0, center)), Some((x, y))) = (self.anchor, i.point) {
                self.paddle = center + (x - start) * 1.65;
                if y0 - y > 43. && self.charge >= CHARGE {
                    self.cast(fx);
                    self.anchor = Some((x, y, self.paddle));
                }
            } else if i.point.is_none() {
                self.paddle += dt * 460. * (i.right as i32 - i.left as i32) as f32;
            }
            if i.lift {
                self.anchor = None;
            }
            self.paddle = self.paddle.clamp(LEFT + self.width(), RIGHT - self.width());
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
        self.draw(f, fx, scene)
    }
}

#[path = "citadel.rs"]
mod citadel;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_serve_previews_and_cancel_never_fires() {
        let mut g = Breaker::new();
        let mut fx = Fx::default();
        let press = Input { press: true, point: Some((260., 165.)), ..Default::default() };
        let drag = Input { point: Some((172., 165.)), ..Default::default() };
        let lift = Input { lift: true, ..drag };
        g.tick(0.01, press, &mut fx);
        g.tick(0.01, drag, &mut fx);
        assert!(g.balls.is_empty() && g.aim < -0.6);
        g.cancel();
        g.tick(0.01, lift, &mut fx);
        assert!(g.ready);
        g.tick(0.01, press, &mut fx);
        g.tick(0.01, lift, &mut fx);
        assert!(g.balls[0].vx < -0.6);
        g.charge = CHARGE;
        g.tick(0.01, press, &mut fx);
        g.tick(0.01, Input { point: Some((265., 112.)), ..Default::default() }, &mut fx);
        assert_eq!((g.balls.len(), g.charge), (3, 0));
    }
    #[test]
    fn events_keep_distinct_records_and_blitz_counts_only_live_play() {
        let mut g = Breaker::new();
        let mut fx = Fx::default();
        g.select(Event::Blitz);
        g.tick(1., Input::default(), &mut fx);
        assert_eq!(g.clock, 90.);
        g.launch();
        g.balls.clear();
        g.step(0.01, &mut fx);
        assert!(g.ready && g.clock < 86. && g.lives == 4);
        g.launch();
        g.clock = 0.01;
        fx.score = 675;
        g.step(0.02, &mut fx);
        assert_eq!(g.records, [0, 0, 675]);
        assert_eq!(fx.end, Some(true));
    }
    #[test]
    fn each_guardian_warns_before_firing_its_own_pattern() {
        let mut g = Breaker::new();
        for (wave, count) in [(3, 1), (6, 2), (9, 3), (12, 3)] {
            g.wave = wave;
            g.build();
            g.warning_phase = 3;
            g.target = 320.;
            let shots = g.attack();
            assert_eq!(shots.len(), count);
            assert!(shots.iter().all(|&(x, vx, end)| (x + vx * 153. / g.drop_speed() - end).abs() < 0.01));
            if wave == 6 {
                assert!(shots[0].1 * shots[1].1 < 0.);
            }
            if wave == 12 {
                assert!(shots.iter().all(|s| s.0 == 320.));
            }
        }
    }
    #[test]
    fn rails_transfer_and_bumpers_deflect_without_repeated_hits() {
        let mut g = Breaker::new();
        g.wave = 10;
        g.build();
        g.launch();
        let mut fx = Fx::default();
        g.balls[0] = Ball { x: 101., y: 185., vx: -0.8, vy: 0.6 };
        g.step(0.005, &mut fx);
        assert!(g.balls[0].x > 530. && g.balls[0].vx < 0.);
        g.balls[0] = Ball { x: 198., y: 216., vx: 0., vy: -1. };
        g.step(0.005, &mut fx);
        assert!(g.balls[0].vy > 0.);
        g.step(0.005, &mut fx);
        assert!(g.balls[0].y > 216.);
    }
    #[test]
    fn formations_fit_and_bombs_chain_once() {
        for (_, rows) in WAVES {
            assert!(rows.iter().all(|row| row.len() == 9));
        }
        let mut g = Breaker::new();
        let bomb = g.blocks.iter().position(|b| b.kind == 5).unwrap();
        let x = g.blocks[bomb].x;
        for b in g.blocks.iter_mut().filter(|b| b.kind == 5) {
            b.x = x + 30.;
        }
        g.hit(bomb, &mut Fx::default());
        assert!(g.blocks.iter().filter(|b| b.kind == 5).all(|b| b.hp == 0));
        assert!(g.blocks.iter().any(|b| b.hp > 0));
    }
    #[test]
    fn streak_opens_a_free_vault_between_waves() {
        for wave in [2, 5, 8, 11] {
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
        for event in [Event::Tower, Event::Rush] {
            steer(event);
        }
    }
    #[test]
    fn unattended_serves_do_not_clear_the_tower() {
        let mut g = Breaker::new();
        let mut fx = Fx::default();
        g.seed = 42;
        for _ in 0..5400 {
            g.tick(1. / 60., Input { accept: g.ready, choice: g.choosing.then_some(0), ..Default::default() }, &mut fx);
            if fx.end.is_some() {
                break;
            }
        }
        assert_eq!(fx.end, Some(false));
        assert_eq!(g.wave, 1);
    }
    fn steer(event: Event) {
        let mut g = Breaker::new();
        g.select(event);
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
