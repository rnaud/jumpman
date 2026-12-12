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
const ROOMS: [[&str; 5]; 18] = [
    ["#########", "#.A+#####", "#.#######", "#S..a..$#", "#########"],
    ["#....A+##", "#.#######", "#S.a...$#", "#########", "#########"],
    ["#####..B#", "#####.###", "#S..a..b$", "#.#######", "#..A+####"],
    ["#A#######", "#.##...B+", "#.##!.###", "#S.a..b.$", "#########"],
    ["####...C+", "#A##b####", "#.##....B", "#S..a####", "###....c$"],
    ["#...A#.B#", "#.##...##", "#S.a.!..#", "##c###b##", "##..$#C+#"],
    ["#..A#####", "#.#######", "#S.a~~.$#", "##+.#####", "#########"],
    ["#A##...B#", "#.##.#..#", "#S.a~~.b$", "##.###.##", "##+###.##"],
    ["#A##..B##", "#.##.####", "#S.a~~bc$", "##.###.##", "##+###C##"],
    // * conducts only while a recording occupies it. Consecutive = tiles
    // require extending the signal by recording a wait or a second echo.
    ["#########", "#.*.A+###", "#.#######", "#S..=.a$#", "#########"],
    ["#+#######", "#.*B#####", "#.#######", "#S..==bA#", "######a.$"],
    // O transports on entry. Keys collected by an echo unlock d on its clock.
    ["#S.O##O.k", "#.######A", "#..d.a.$#", "##+######", "#########"],
    ["#A.##O.B#", "##b##.###", "#S..O####", "#.#######", "#+..a.b.$"],
    // % discharges on odd turns. The guard still intercepts a head-on swap.
    ["#+.B#####", "#.#######", "#S%..b.a$", "###.#!.##", "###..%A##"],
    ["#A..k####", "####.####", "#O#O.S..+", "#d###.###", "#b$##a%B#"],
    ["#..*B####", "#.#######", "#S..=b~~a", "#.######$", "#A+######"],
    ["#O..C+###", "#.#######", "#Sb.*..A#", "#.#######", "#B.O==ca$"],
    ["#A.k.O###", "#b#######", "#S..*..C+", "#.#######", "#B#O==dc$"],
];
const NAMES: [&str; 18] = [
    "GALLERY",
    "CLOCK HALL",
    "TWIN LOCK",
    "WATCHPOST",
    "CASCADE",
    "CROSSROADS",
    "SKY FERRY",
    "LIFT SHAFT",
    "CROWN VAULT",
    "PULSE",
    "LONG NOTE",
    "KEYHOLE",
    "BACK DOOR",
    "TRIPWIRE",
    "SWITCHBACK",
    "SKY SIGNAL",
    "HARMONICS",
    "FINAL RIFT",
];
const PAR: [usize; 18] = [9, 16, 23, 23, 35, 42, 12, 21, 31, 11, 19, 13, 23, 23, 25, 19, 28, 29];
const KEEP: R = R::new(80, 9, 154, 43);
const RIFT: R = R::new(242, 9, 154, 43);
const DAILY: R = R::new(404, 9, 154, 43);
const BACK: R = R::new(80, 252, 154, 42);

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Records {
    best: [usize; 18],
    gold: u32,
    shards: u32,
    daily: Option<(u64, usize)>,
}
impl Records {
    fn score(&self) -> u32 {
        self.best.iter().filter(|&&m| m > 0).map(|&m| 1500 - 20 * m.min(65) as u32).sum::<u32>()
            + 500 * self.gold.count_ones()
            + 250 * self.shards.count_ones()
    }
}
const SAVE: &str = "echo_vaults_v1";
#[derive(Clone, Copy)]
struct Job {
    day: u64,
    rooms: [usize; 3],
    leg: usize,
    moves: usize,
}
impl Job {
    fn today() -> Self {
        let day = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() / 86400;
        let mut rng = crate::experiments::swarm_core::Rng::new(day);
        Self { day, rooms: [rng.below(6) as usize, 6 + rng.below(6) as usize, 12 + rng.below(6) as usize], leg: 0, moves: 0 }
    }
}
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
    records: Records,
    page: usize,
    daily: Option<Job>,
    order: Vec<usize>,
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
        let mut g = Self::room(0);
        if !cfg!(test) {
            g.records = super::store::get(SAVE).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        }
        g
    }
    fn room(level: usize) -> Self {
        Self {
            level,
            records: Records::default(),
            page: level / 9,
            daily: None,
            order: vec![],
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
        let (records, daily) = (std::mem::take(&mut self.records), self.daily);
        *self = Self::room(level);
        self.records = records;
        self.daily = daily;
    }
    fn unlocked(&self, n: usize) -> bool {
        let done = |j: usize| self.records.best[j] != 0;
        match n {
            0 => true,
            1 | 6 => done(0),
            2 | 3 => done(1),
            4 | 5 => done(2) && done(3),
            7 => done(6),
            8 => done(4) && done(5) && done(7),
            9 => true,
            10..=17 => done(n - 1),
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
            b'O' if d != (0, 0) => (0..45).map(|i| (i % 9, i / 9)).find(|&q| q != dest && cell(self.level, q) == b'O'),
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
    fn next_signal(&self, t: usize) -> Option<usize> {
        self.echoes
            .iter()
            .filter_map(|path| path.iter().enumerate().skip(t + 1).find(|(_, p)| cell(self.level, **p) == b'*').map(|(n, _)| n))
            .min()
    }
    fn pulse(&self, turn: usize) -> bool {
        self.echoes.iter().any(|e| e.get(turn).is_some_and(|&p| cell(self.level, p) == b'*'))
    }
    fn key(&self, turn: usize) -> bool {
        self.echoes.iter().chain([&self.route]).any(|e| e.iter().take(turn + 1).any(|&p| cell(self.level, p) == b'k'))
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
        self.order.push(j);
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
        if c == b'=' && !self.pulse(t) {
            self.say("RECORD OVER T   /   CROSS ON THE LIT TURN", fx);
            return;
        }
        if c == b'd' && !self.key(t) {
            self.say("FIND THE KEY OR WAIT FOR ITS ECHO", fx);
            return;
        }
        if c == b'$' && self.daily.is_some() && !self.treasure {
            self.say("DAILY   /   TAKE THE SHARD BEFORE THE STAR", fx);
            return;
        }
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
        if (c == b'%' && t % 2 == 1)
            || self.guard(t) == Some(next)
            || (self.guard(t - 1) == Some(next) && self.guard(t) == Some(self.here()))
        {
            self.route.truncate(1);
            self.treasure = self.echoes.iter().flatten().any(|&p| cell(self.level, p) == b'+');
            self.say(if c == b'%' { "TRIPPED   /   CROSS ON EVEN TURNS" } else { "CAUGHT!   /   ECHOES KEPT" }, fx);
            fx.burst(320, 160, ROSE);
            return;
        }
        self.route.push(next);
        self.last_step = fx.time;
        fx.cue = Some("footstep");
        if c == b'O' || c == b'k' || c == b'=' {
            let (x, y) = xy(next);
            fx.burst(x, y, ICE);
            fx.cue = Some(if c == b'O' { "teleport" } else { "coin" });
        }
        if c == b'+' && !self.treasure {
            self.treasure = true;
            self.say("TIME SHARD   /   PAR +6", fx);
            fx.cue = Some("coin");
        }
        if c == b'$' {
            let bit = 1 << self.level;
            let gold = self.moves <= PAR[self.level] + 6 * self.treasure as usize;
            if let Some(job) = &mut self.daily {
                job.moves += self.moves;
                fx.score += 2000 - 20 * self.moves.min(95) as u32;
                if job.leg == 2 {
                    let best = self.records.daily.filter(|(day, _)| *day == job.day).map_or(job.moves, |(_, n)| n.min(job.moves));
                    self.records.daily = Some((job.day, best));
                    fx.summary = format!("DAILY   /   {} MOVES   /   BEST {}", job.moves, best);
                    fx.end = Some(true);
                }
            } else {
                let best = &mut self.records.best[self.level];
                if *best == 0 || self.moves < *best {
                    *best = self.moves;
                }
                if gold {
                    self.records.gold |= bit;
                }
                if self.treasure {
                    self.records.shards |= bit;
                }
                // Score the collection once, including progress from earlier sessions.
                fx.score = self.records.score();
                if self.level % 9 == 8 {
                    fx.summary = format!(
                        "{} GOLD   /   {} SHARDS   /   18 VAULTS",
                        self.records.gold.count_ones(),
                        self.records.shards.count_ones()
                    );
                    fx.end = Some(true);
                }
            }
            if !cfg!(test) {
                super::store::set(SAVE, serde_json::json!(&self.records));
            }
            self.clear = true;
            let (a, b) = xy(next);
            fx.burst(a, b, GOLD);
            fx.cue = Some("star_sound");
        }
    }
}
impl Play for Vault {
    fn cancel(&mut self) {
        self.drag = None
    }
    fn tick(&mut self, _: f32, i: Input, fx: &mut Fx) {
        if self.daily.is_none() {
            fx.score = self.records.score();
        }
        if self.map {
            if i.hit(KEEP) || i.hit(RIFT) {
                self.page = i.hit(RIFT) as usize;
            } else if i.hit(DAILY) {
                let job = Job::today();
                fx.score = 0;
                self.daily = Some(job);
                self.enter(job.rooms[0]);
            } else if i.hit(BACK) && !self.clear {
                self.map = false;
            } else if let Some(n) = (0..9)
                .map(|j| self.page * 9 + j)
                .find(|&n| self.unlocked(n) && (i.hit(door(n % 9)) || (i.accept && self.records.best[n] == 0)))
            {
                self.daily = None;
                self.enter(n);
                fx.cue = Some("teleport");
            }
            return;
        }
        if self.clear {
            if i.press || i.accept {
                if let Some(job) = &mut self.daily {
                    job.leg += 1;
                    let n = job.rooms[job.leg];
                    self.enter(n);
                } else {
                    self.map = true;
                }
            }
            return;
        }
        if i.hit(MAP) {
            self.map = true;
            self.drag = None;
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
            } else if let Some(j) = self.order.pop() {
                self.route = std::mem::take(&mut self.echoes[j]);
                self.last_step = -1.;
                self.say("ECHO RECALLED   /   EDIT AND RECORD", fx);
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
        if i.hit(WAIT) || i.choice == Some(2) {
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
    fn play(g: &mut Vault, fx: &mut Fx, solution: &str) {
        for action in solution.bytes() {
            if action == b' ' {
                let n = g.order.len();
                g.record(fx);
                assert_eq!(g.order.len(), n + 1, "room {}: {}", g.level + 1, g.notice);
            } else {
                let d = match action {
                    b'U' => (0, -1),
                    b'D' => (0, 1),
                    b'L' => (-1, 0),
                    b'R' => (1, 0),
                    b'.' => (0, 0),
                    _ => unreachable!(),
                };
                let n = g.route.len();
                g.walk(d, fx);
                assert_eq!(g.route.len(), n + 1, "room {} turn {}: {}", g.level + 1, n, g.notice);
            }
        }
    }
    #[test]
    fn daily_pool_has_eighteen_shard_routes() {
        for (j, solution) in [
            "UURRL RR..RRRR",
            "UURRRRRL R......RRRRR",
            "DDRRRL RR...RRUURR RR...RRR..RR",
            "UUU R.RRRUURRRL R.RRR.....RRR",
            "UU RRRURRRR RRRLRU.UURRRRL RRRLRLRDRR...RR",
            "UURRR UURRRDRRUR RLR.RRRURDDDRL RLRLRRRLRLL..DDRR",
            "UURR RDURRRRR",
            "UU RR.RUURRR RRLDDUURRRRRR",
            "UU RR.RUURR RRLRRR.RDD RRLDDUURRRRRR",
            "UURRRRL RRRR..RR",
            "UUUDR.R RRLRRRRR RRLRRRRRDR",
            "RRRRD DDRDURRRRR",
            "RRRRR RRL.UUL RLDDRRRRRRR",
            ".RRDDR.RR UURR UD.RRRRRRR",
            "LUULLL RRLLDD.RR RRRLLLLLDDR",
            "DDRL UURRR RR.RR..R.RRD",
            "DD DDUURRR.RRR DDRRRRRRL DDRRRLRRR.RR",
            "DD .UU .....RRR.RRRRL .UURRRRRRR...RR",
        ]
        .iter()
        .enumerate()
        {
            let mut g = Vault::room(j);
            play(&mut g, &mut Fx::default(), solution);
            assert!(g.clear && g.treasure, "shard in room {}", j + 1);
            assert_ne!(g.records.gold & (1 << j), 0, "gold in room {}", j + 1);
        }
    }
    #[test]
    fn daily_needs_three_shards_and_preserves_campaign_progress() {
        let mut g = Vault::new();
        let mut fx = Fx::default();
        g.records.best[0] = 9;
        g.daily = Some(Job { day: 4, rooms: [0, 9, 11], leg: 0, moves: 0 });
        play(&mut g, &mut fx, "UUR RRRRR");
        g.walk((1, 0), &mut fx);
        assert!(!g.clear);
        g.tick(0., Input { choice: Some(1), ..Default::default() }, &mut fx);
        let mut total = 0;
        for solution in ["UURRL RR..RRRR", "UURRRRL RRRR..RR", "RRRRD DDRDURRRRR"] {
            play(&mut g, &mut fx, solution);
            assert!(g.clear);
            total += g.moves;
            if fx.end.is_none() {
                g.tick(0., Input { press: true, ..Default::default() }, &mut fx);
            }
        }
        assert_eq!(g.records.daily, Some((4, total)));
        assert_eq!(g.records.best[9], 0);
        assert_eq!(g.records.best[0], 9);
        assert_eq!(fx.end, Some(true));
    }
    #[test]
    fn long_note_requires_recorded_wait_and_can_be_recut() {
        let mut g = Vault::room(10);
        let mut fx = Fx::default();
        play(&mut g, &mut fx, "UURR RRR");
        g.walk((1, 0), &mut fx);
        assert_eq!(g.route.len(), 4);
        for _ in 0..5 {
            g.tick(0., Input { choice: Some(0), ..Default::default() }, &mut fx);
        }
        assert!(g.order.is_empty());
        play(&mut g, &mut fx, ".R RRRRRR RRRRRRDR");
        assert!(g.clear && g.moves == PAR[10]);
    }
    #[test]
    fn every_plate_and_exit_has_a_safe_timed_route() {
        for level in 0..9 {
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
            assert_ne!(g.records.gold & (1 << level), 0, "room {level} must allow gold");
        }
    }
    #[test]
    fn map_connects_both_wings_and_lift_carries_a_waiting_player() {
        let mut g = Vault::new();
        assert!(!g.unlocked(8));
        g.records.best[0] = 9;
        assert!(g.unlocked(1) && g.unlocked(6));
        g.records.best[..8].fill(10);
        assert!(g.unlocked(8));
        g.enter(6);
        assert!(g.unlocked(8));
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
