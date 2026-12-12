use super::{
    art::*,
    scene::{Prop, Scene},
    Fx, Input, Play,
};
use crate::experiments::foes::Species;

use bevy::{camera::ScalingMode, math::vec3, prelude::*};
type Pos = (i32, i32);
// Capitals are record plates, lowercase is the linked gate. A guard alternates
// between ! and the square to its right. The star is always the goal.
const ROOMS: [[&str; 5]; 9] = [
    ["#########", "#.A######", "#.#######", "#S..a..$#", "#########"],
    ["#....A###", "#.#######", "#S.a...$#", "#########", "#########"],
    ["#####..B#", "#####.###", "#S..a..b$", "#.#######", "#..A#####"],
    ["#A#######", "#.##...B#", "#.##!.###", "#S.a..b.$", "#########"],
    ["####...C#", "#A##b####", "#.##....B", "#S..a####", "###....c$"],
    ["#...A#.B#", "#.##...##", "#S.a.!..#", "##c###b##", "##..$#C##"],
    ["#..A#####", "#.#######", "#S.a~~.$#", "###.#####", "##+.#####"],
    ["#A##...B#", "#.##.#..#", "#S.a~~.b$", "##.###.##", "##+###.##"],
    ["#A##..B##", "#.##.####", "#S.a~~bc$", "##.###.##", "##+###C##"],
];
const NAMES: [&str; 9] =
    ["GALLERY", "CLOCK HALL", "TWIN LOCK", "WATCHPOST", "CASCADE", "CROSSROADS", "SKY FERRY", "LIFT SHAFT", "CROWN VAULT"];
const PAR: [usize; 9] = [9, 16, 23, 23, 35, 42, 12, 21, 31];
const UNDO: R = R::new(12, 188, 90, 48);
const MAP: R = R::new(12, 60, 90, 44);
fn door(n: usize) -> R {
    R::new(80 + (n as i32 % 3) * 162, 63 + (n as i32 / 3) * 62, 154, 54)
}
const RECORD: R = R::new(538, 106, 90, 64);
const RESET: R = R::new(12, 119, 90, 55);
const WAIT: R = R::new(538, 187, 90, 50);
const COLORS: [Rgba; 3] = [ICE, GOLD, VIOLET];
fn xy((x, y): Pos) -> Pos {
    (136 + x * 46, 67 + y * 46)
}
fn cell(level: usize, (x, y): Pos) -> u8 {
    ROOMS[level].get(y as usize).and_then(|r| r.as_bytes().get(x as usize)).copied().unwrap_or(b'#')
}
fn tile(level: usize, c: u8) -> Option<Pos> {
    (0..45).map(|i| (i % 9, i / 9)).find(|&p| cell(level, p) == c)
}
pub(super) struct Vault {
    level: usize,
    cleared: u16,
    medals: u16,
    map: bool,
    treasure: bool,
    route: Vec<Pos>,
    echoes: [Vec<Pos>; 3],
    moves: usize,
    drag: Option<(f32, f32)>,
    notice: &'static str,
    until: f32,
    clear: bool,
    last_step: f32,
}
impl Vault {
    pub fn new() -> Self {
        Self::room(0)
    }
    fn room(level: usize) -> Self {
        Self {
            level,
            cleared: 0,
            medals: 0,
            map: false,
            treasure: false,
            route: vec![tile(level, b'S').unwrap()],
            echoes: Default::default(),
            moves: 0,
            drag: None,
            notice: "",
            until: 0.,
            clear: false,
            last_step: -1.,
        }
    }
    fn enter(&mut self, level: usize) {
        let (cleared, medals) = (self.cleared, self.medals);
        *self = Self::room(level);
        self.cleared = cleared;
        self.medals = medals;
    }
    fn unlocked(&self, n: usize) -> bool {
        let done = |j: usize| self.cleared & (1 << j) != 0;
        match n {
            0 => true,
            1 | 6 => done(0),
            2 | 3 => done(1),
            4 | 5 => done(2) && done(3),
            7 => done(6),
            8 => done(4) && done(5) && done(7),
            _ => false,
        }
    }
    fn ferry(&self, t: usize) -> Option<Pos> {
        tile(self.level, b'~').map(|(x, y)| (x + [0, 0, 1, 1][t % 4], y))
    }
    fn step(&self, p: Pos, d: Pos, t: usize) -> Option<Pos> {
        let dest = if d == (0, 0) && cell(self.level, p) == b'~' { self.ferry(t)? } else { (p.0 + d.0, p.1 + d.1) };
        match cell(self.level, dest) {
            b'#' => None,
            b'~' if self.ferry(t) != Some(dest) => None,
            _ => Some(dest),
        }
    }
    fn here(&self) -> Pos {
        *self.route.last().unwrap()
    }
    fn open(&self, j: usize, turn: usize) -> bool {
        let path = &self.echoes[j];
        !path.is_empty() && turn + 1 >= path.len()
    }
    fn guard(&self, turn: usize) -> Option<Pos> {
        tile(self.level, b'!').map(|(x, y)| (x + (turn % 2) as i32, y))
    }
    fn say(&mut self, s: &'static str, fx: &Fx) {
        self.notice = s;
        self.until = fx.time + 1.25
    }
    fn record(&mut self, fx: &mut Fx) {
        let c = cell(self.level, self.here());
        if !(b'A'..=b'C').contains(&c) {
            self.say("STAND ON A LIT PLATE FIRST", fx);
            return;
        }
        let j = (c - b'A') as usize;
        if !self.echoes[j].is_empty() {
            self.say("ALREADY RECORDED", fx);
            return;
        }
        self.echoes[j] = std::mem::take(&mut self.route);
        self.route.push(self.echoes[j][0]);
        self.say("ECHO SAVED   /   MOVE TO REPLAY", fx);
        fx.cue = Some("teleport");
    }
    fn walk(&mut self, (dx, dy): Pos, fx: &mut Fx) {
        let (x, y) = self.here();
        let t = self.route.len();
        self.until = 0.;
        let Some(next) = self.step((x, y), (dx, dy), t) else {
            self.say(
                if cell(self.level, (x + dx, y + dy)) == b'~' { "WAIT FOR THE LIFT" } else { "WALL   /   TRY ANOTHER WAY" },
                fx,
            );
            return;
        };
        let c = cell(self.level, next);
        if c == b'$' && (0..3).any(|j| tile(self.level, b'A' + j as u8).is_some() && !self.open(j, t)) {
            self.say("POWER ALL PLATES FIRST", fx);
            return;
        }
        if (b'a'..=b'c').contains(&c) && !self.open((c - b'a') as usize, t) {
            self.say(
                if self.echoes[(c - b'a') as usize].is_empty() { "RECORD ON THE MATCHING PLATE" } else { "WAIT FOR YOUR ECHO" },
                fx,
            );
            return;
        }
        self.moves += 1;
        if self.guard(t) == Some(next) || (self.guard(t - 1) == Some(next) && self.guard(t) == Some(self.here())) {
            self.route.truncate(1);
            self.say("CAUGHT!   /   ECHOES KEPT", fx);
            fx.burst(320, 160, ROSE);
            return;
        }
        self.route.push(next);
        self.last_step = fx.time;
        fx.cue = Some("footstep");
        if c == b'+' && !self.treasure {
            self.treasure = true;
            self.say("TIME SHARD   /   PAR +6", fx);
            fx.cue = Some("coin");
        }
        if c == b'$' {
            let bit = 1 << self.level;
            if self.cleared & bit == 0 {
                fx.score += 1500 - 20 * self.moves.min(65) as u32;
            }
            self.cleared |= bit;
            if self.moves <= PAR[self.level] + 6 * self.treasure as usize && self.medals & bit == 0 {
                self.medals |= bit;
                fx.score += 500;
            }
            self.clear = true;
            let (a, b) = xy(next);
            fx.burst(a, b, GOLD);
            fx.cue = Some("star_sound");
            if self.level + 1 == ROOMS.len() {
                fx.summary = format!("{} GOLD TIMES   /   9 VAULTS", self.medals.count_ones());
                fx.end = Some(true)
            }
        }
    }
}
impl Play for Vault {
    fn cancel(&mut self) {
        self.drag = None
    }
    fn tick(&mut self, _: f32, i: Input, fx: &mut Fx) {
        if self.map {
            if let Some(n) = (0..9).find(|&n| i.hit(door(n)) && self.unlocked(n)) {
                self.enter(n);
                fx.cue = Some("teleport");
            } else if i.accept {
                if let Some(n) = (0..9).find(|&n| self.unlocked(n) && self.cleared & (1 << n) == 0) {
                    self.enter(n);
                }
            } else if i.press && !self.clear {
                self.map = false;
            }
            return;
        }
        if i.hit(MAP) || self.clear {
            if i.press || i.accept {
                self.map = true;
                self.drag = None;
            }
            return;
        }
        if i.hit(UNDO) || i.choice == Some(0) {
            if self.route.len() > 1 {
                self.route.pop();
                self.treasure = self.route.iter().chain(self.echoes.iter().flatten()).any(|&p| cell(self.level, p) == b'+');
                self.last_step = -1.;
                self.moves = self.moves.saturating_sub(1);
                self.say("REWOUND ONE TURN", fx);
                fx.cue = Some("teleport");
            }
            return;
        }
        if i.hit(RESET) || i.choice == Some(1) {
            self.enter(self.level);
            return;
        }
        if i.hit(RECORD) || i.accept {
            self.record(fx);
            return;
        }
        if i.hit(WAIT) {
            self.walk((0, 0), fx);
            return;
        }
        if i.press {
            self.drag = i.origin.or(i.point);
        }
        if let Some(d) = i.dir {
            self.walk(d, fx)
        }
        if i.lift {
            if let (Some((x, y)), Some((u, v))) = (self.drag.take(), i.point) {
                let (a, b) = (u - x, v - y);
                self.walk(
                    if a.abs().max(b.abs()) < 11. {
                        (0, 0)
                    } else if a.abs() > b.abs() {
                        (a.signum() as i32, 0)
                    } else {
                        (0, b.signum() as i32)
                    },
                    fx,
                )
            }
        }
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, scene: &mut Scene) {
        self.draw(f, fx, scene);
    }
}

#[path = "vault.rs"]
mod vault;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_plate_and_exit_has_a_safe_timed_route() {
        for level in 0..ROOMS.len() {
            let mut g = Vault::room(level);
            let mut fx = Fx::default();
            for goal in *b"ABC$" {
                let Some(dest) = tile(level, goal) else { continue };
                // Search moves including waits and verify with the actual input rules.
                let mut q = std::collections::VecDeque::from([(g.here(), vec![])]);
                let mut seen = std::collections::HashSet::new();
                while let Some((p, path)) = q.pop_front() {
                    if p == dest {
                        for d in path {
                            g.walk(d, &mut fx)
                        }
                        break;
                    }
                    let n = path.len() + 1;
                    if n > 52 || !seen.insert((p, n)) {
                        continue;
                    }
                    for d in [(1, 0), (0, 1), (-1, 0), (0, -1), (0, 0)] {
                        let Some(next) = g.step(p, d, n) else { continue };
                        let c = cell(level, next);
                        if (c == b'$' && goal != b'$')
                            || c == b'#'
                            || ((b'a'..=b'c').contains(&c) && !g.open((c - b'a') as usize, n))
                        {
                            continue;
                        }
                        if g.guard(n) == Some(next) || g.guard(n - 1) == Some(next) && g.guard(n) == Some(p) {
                            continue;
                        }
                        let mut route = path.clone();
                        route.push(d);
                        q.push_back((next, route));
                    }
                }
                assert_eq!(g.here(), dest, "room {level}");
                if goal != b'$' {
                    g.record(&mut fx)
                }
            }
            assert!(g.clear);
            assert_ne!(g.medals & (1 << level), 0, "room {level} must allow gold");
        }
    }
    #[test]
    fn map_connects_both_wings_and_lift_carries_a_waiting_player() {
        let mut g = Vault::new();
        assert!(!g.unlocked(8));
        g.cleared = 1;
        assert!(g.unlocked(1) && g.unlocked(6));
        g.cleared = 0xff;
        assert!(g.unlocked(8));
        g.enter(6);
        assert_eq!(g.cleared, 0xff);
        assert_eq!(g.step((4, 2), (0, 0), 2), Some((5, 2)));
        assert_eq!(g.step((3, 2), (1, 0), 2), None);
    }
    #[test]
    fn route_replays_one_step_per_move_and_wait_opens_gate() {
        let mut g = Vault::room(1);
        let mut fx = Fx::default();
        for d in [(0, -1), (0, -1), (1, 0), (1, 0), (1, 0), (1, 0)] {
            g.walk(d, &mut fx)
        }
        g.record(&mut fx);
        g.walk((1, 0), &mut fx);
        g.walk((1, 0), &mut fx);
        assert_eq!(g.here(), (2, 2));
        for _ in 0..4 {
            g.walk((0, 0), &mut fx)
        }
        g.walk((1, 0), &mut fx);
        assert_eq!(g.here(), (3, 2));
    }
}
