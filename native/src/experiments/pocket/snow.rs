use super::{
    art::*,
    scene::{Prop, Scene},
    store, Fx, Input, Play,
};
use crate::{characters::Character, experiments::foes::Species};
use bevy::{math::vec3, prelude::*};
#[path = "downhill.rs"]
mod downhill;
use downhill::{Event as Beat, Kind::*, *};
#[path = "slope.rs"]
mod slope;

const CUPS: [[usize; 3]; 2] = [[0, 2, 1], [1, 3, 4]];
const CUP_NAMES: [&str; 2] = ["ALPINE CUP", "ECLIPSE CUP"];
const GOALS: [u32; 5] = [3, 4, 4, 2, 3];
const MODE_NAMES: [&str; 5] = ["RACE", "TRIAL", "TRICKS", "SURVIVAL", "CUP"];
const RIDERS: [&str; 4] = ["YOU", "PENGUIN", "GOOMBA", "BOO"];
const BOARD: R = R::new(32, 156, 168, 46);
const LEFT: R = R::new(48, 96, 90, 48);
const RIGHT: R = R::new(502, 96, 90, 48);
fn tab(n: usize) -> R {
    R::new(32 + n as i32 * 109, 43, 104, 42)
}
fn hero(c: Character) -> usize {
    match c {
        Character::Mario => 0,
        Character::Bowser => 1,
        Character::Link => 2,
        Character::YoungLink => 3,
        Character::Banjo => 4,
        Character::Smash(_) => 5,
    }
}
const TALENT: [&str; 6] = ["ALL ROUND", "POWER", "EDGE GRIP", "AGILITY", "AIR TIME", "BALANCE"];
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Records {
    peaks: u32,
    quests: u32,
    cups: u32,
    best: [f32; 5],
    style: [u32; 5],
    wins: [u32; 5],
}
impl Records {
    fn unlocked(&self) -> usize {
        let count = self.peaks.count_ones();
        1 + (count >= 1) as usize
            + (count >= 2) as usize
            + ((count >= 2 && (self.cups > 0 || self.quests.count_ones() >= 3)) as usize)
    }
    fn record(&mut self, r: &Race) -> bool {
        if !r.cleared {
            return false;
        }
        let m = r.m;
        self.peaks |= 1 << m;
        if r.riders[0].task(m) >= GOALS[m] {
            self.quests |= 1 << m;
        }
        self.style[m] = self.style[m].max(r.riders[0].style_score);
        if r.won() {
            self.wins[m] |= 1 << r.mode as usize;
        }
        if self.best[m] == 0. || r.time < self.best[m] {
            self.best[m] = r.time;
            true
        } else {
            false
        }
    }
}
#[derive(PartialEq)]
enum Phase {
    Choose,
    Riding,
    Finish,
    Podium,
}
pub(super) struct Run {
    race: Race,
    phase: Phase,
    board: usize,
    records: Records,
    cup: usize,
    leg: usize,
    scores: [u32; 4],
    bank: u32,
    lag: f32,
    slow: f32,
    celebration: f32,
    camera_x: f32,
    fov: f32,
    notice: &'static str,
    until: f32,
    pass: f32,
    ghost: Vec<[f32; 3]>,
    line: Vec<[f32; 3]>,
    saved: bool,
}
impl Run {
    pub fn new() -> Self {
        let mut records: Records = store::get("avalanche.tour").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        // Preserve previous board unlocks. Old time trials used a different route.
        if records.peaks == 0 {
            records.peaks = store::get_f64("avalanche.medals").unwrap_or(0.) as u32 & 7;
        }
        Self {
            race: Race::new(0, Mode::Race),
            phase: Phase::Choose,
            board: 0,
            records,
            cup: 0,
            leg: 0,
            scores: [0; 4],
            bank: 0,
            lag: 0.,
            slow: 0.,
            celebration: 0.,
            camera_x: 0.,
            fov: 1.,
            notice: "",
            until: 0.,
            pass: 0.,
            ghost: vec![],
            line: vec![],
            saved: false,
        }
    }
    fn ghost_key(&self) -> String {
        format!("avalanche.tour.line.{}", self.race.m)
    }
    fn change(&mut self, m: usize, mode: Mode) {
        self.race = Race::new(m, mode);
        self.phase = Phase::Choose;
        self.lag = 0.;
        self.slow = 0.;
        self.pass = 0.;
        self.celebration = 0.;
        self.camera_x = 0.;
        self.fov = 1.;
        self.line.clear();
        self.ghost.clear();
        self.notice = "";
        self.until = 0.;
        self.saved = false;
    }
    fn choose(&mut self, i: Input, fx: &mut Fx) {
        if let Some(n) = (0..5).find(|&n| i.hit(tab(n)) || i.choice == Some(n)) {
            self.leg = 0;
            self.bank = 0;
            self.scores = [0; 4];
            self.change(if n == 4 { CUPS[self.cup][0] } else { self.race.m }, MODES[n]);
            fx.cue = Some("move_menu");
            return;
        }
        if i.hit(LEFT) || i.hit(RIGHT) {
            let m = if self.race.mode == Mode::Cup {
                self.cup ^= 1;
                CUPS[self.cup][0]
            } else {
                (self.race.m + if i.hit(LEFT) { 4 } else { 1 }) % 5
            };
            self.change(m, self.race.mode);
            fx.cue = Some("move_menu");
            return;
        }
        if i.hit(BOARD) {
            self.board = (self.board + 1) % self.records.unlocked();
            fx.cue = Some("coin_bounce");
            return;
        }
        if i.point.is_some() && !i.press {
            return;
        }
        if i.left || i.right || i.press || i.accept {
            self.phase = Phase::Riding;
            if self.race.mode == Mode::Trial {
                self.ghost = store::get(&self.ghost_key()).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            }
        }
    }
    fn announce(&mut self, msg: &'static str, duration: f32) {
        self.notice = msg;
        self.until = self.race.time + duration;
    }
    fn feedback(&mut self, fx: &mut Fx) {
        let (msg, sound) = match self.race.riders[0].event {
            Beat::None => return,
            Beat::Jump => {
                fx.cue = Some("triple_jump");
                return;
            }
            Beat::Crash => ("WIPEOUT", "bonk"),
            Beat::Gate => ("CLEAN GATE", "coin"),
            Beat::Grind => (if self.race.m == 2 { "ROOT GRIND" } else { "RAIL GRIND" }, "coin_bounce"),
            Beat::Launch => ("KICKER", "triple_jump"),
            Beat::Cut => ("SECRET PASS", "secret"),
            Beat::Spin => ("CLEAN 360", "gem2"),
            Beat::Double => {
                self.slow = 0.42;
                ("PERFECT 720", "gem3")
            }
            Beat::Clear => ("CLEAR", "land"),
            Beat::Skid => ("ROUGH LANDING", "hurt"),
        };
        if self.race.riders[0].event != Beat::Clear {
            self.announce(msg, 0.82);
        }
        fx.cue = Some(sound);
    }
    fn race_step(&mut self, i: Input, fx: &mut Fx) {
        let rank = self.race.rank(0);
        let cuts = self.race.cut;
        let style = Style::new(self.board, hero(fx.hero));
        self.race.step(Controls { edge: (i.right as i32 - i.left as i32) as f32, tuck: i.left && i.right }, style);
        if self.race.rank(0) < rank && self.pass <= 0. {
            self.pass = 0.82;
            self.announce("OVERTAKE", 0.65);
            fx.cue = Some("gem1");
        }
        if cuts < self.race.cut && self.race.riders[0].live() {
            self.announce("SURVIVED CUT", 1.);
            fx.cue = Some("one_up");
        }
        self.feedback(fx);
        let me = &self.race.riders[0];
        if self.line.len() as f32 <= self.race.time * 10. {
            self.line.push([me.x, me.z, me.height()]);
        }
        let mode = self.race.mode;
        fx.score = self.bank + if mode == Mode::Style { me.style_score } else { me.points };
        self.camera_x += (me.x - self.camera_x) * STEP * 10.;
        let target = 0.97 + 0.11 * ((me.speed - 15.) / 22.).clamp(0., 1.) + self.pass * 0.045;
        self.fov += (target - self.fov) * STEP * 5.;
        if !me.live() {
            if self.race.cleared && mode != Mode::Style {
                fx.score += (100. - self.race.time).max(0.) as u32 * 100 + (4 - me.place) as u32 * 1200;
            }
            self.phase = Phase::Finish;
            self.celebration = if self.race.cleared { 1.35 } else { 0.68 };
            fx.cue = Some(if self.race.won() {
                "star_sound"
            } else if self.race.cleared {
                "round_end"
            } else {
                "bonk"
            });
        }
    }
    fn cup_leader(&self) -> usize {
        let mut ids = self.race.standings();
        ids.sort_by_key(|&j| std::cmp::Reverse(self.scores[j]));
        ids[0]
    }
    fn settle(&mut self, fx: &mut Fx) {
        let before = self.records.unlocked();
        let tasks = self.records.quests;
        let best = self.records.record(&self.race);
        if best && !cfg!(test) {
            store::set(&self.ghost_key(), serde_json::json!(&self.line));
        }
        if self.race.mode == Mode::Cup {
            for (k, id) in self.race.standings().into_iter().enumerate() {
                self.scores[id] += [9, 6, 3, 0][k];
            }
            self.bank = fx.score;
            if self.leg == 2 && self.cup_leader() == 0 {
                self.records.cups |= 1 << self.cup;
            }
        }
        if !cfg!(test) {
            store::set("avalanche.tour", serde_json::json!(&self.records));
        }
        self.saved = true;
        let r = &self.race;
        self.notice = if self.records.unlocked() > before {
            ["", "", "JET UNLOCKED", "CLOUD UNLOCKED", "RAPTOR UNLOCKED"][self.records.unlocked()]
        } else if self.records.quests != tasks {
            "CHALLENGE COMPLETE"
        } else if best {
            "NEW BEST TIME"
        } else {
            ""
        };
        if r.mode == Mode::Cup && self.leg < 2 {
            self.phase = Phase::Podium;
            return;
        }
        let me = &r.riders[0];
        let won = if r.mode == Mode::Cup { self.cup_leader() == 0 } else { r.won() };
        fx.summary = if r.mode == Mode::Cup {
            format!(
                "{}  /  {} PTS  /  {}",
                CUP_NAMES[self.cup],
                self.scores[0],
                if self.notice.is_empty() {
                    if won {
                        "CHAMPION"
                    } else {
                        RIDERS[self.cup_leader()]
                    }
                } else {
                    self.notice
                }
            )
        } else if r.caught {
            "CAUGHT BY THE AVALANCHE".into()
        } else if me.out {
            "ELIMINATED AT THE CUT".into()
        } else {
            let result = match r.mode {
                Mode::Trial => format!("{:.1} / {:.1} SEC", r.time, PAR[r.m]),
                Mode::Style => format!("{} / {} STYLE", me.style_score, TARGET[r.m]),
                _ => format!("PLACE {} OF 4   {:.1} S", me.place, r.time),
            };
            format!(
                "{}   /   {}",
                result,
                if self.notice.is_empty() { format!("{} SPINS", me.tricks) } else { self.notice.into() }
            )
        };
        fx.end = Some(won);
    }
    fn update(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        fx.ambience = None;
        match self.phase {
            Phase::Choose => {
                self.choose(i, fx);
                if self.phase == Phase::Choose {
                    return;
                }
            }
            Phase::Finish => {
                self.celebration -= dt;
                if self.celebration <= 0. && !self.saved {
                    self.settle(fx);
                }
                return;
            }
            Phase::Podium => {
                if i.press || i.accept {
                    self.leg += 1;
                    self.change(CUPS[self.cup][self.leg], Mode::Cup);
                    self.phase = Phase::Riding;
                    fx.cue = Some("select_mission");
                }
                return;
            }
            Phase::Riding => (),
        }
        self.pass = (self.pass - dt).max(0.);
        self.lag += if self.slow > 0. { dt * 0.50 } else { dt };
        self.slow = (self.slow - dt).max(0.);
        while self.lag + 0.000001 >= STEP && self.phase == Phase::Riding {
            self.lag -= STEP;
            self.race_step(i, fx);
        }
        if self.phase == Phase::Riding {
            let me = &self.race.riders[0];
            let zone = me.z % 300.;
            let sound = if me.stun > 0. {
                "ENV_MOVING_SAND_SNOW"
            } else if me.rail > 0. {
                "ENV_SLIDING"
            } else if me.air > 0. || me.speed > 31. {
                "AIR_HOWLING_WIND"
            } else if (34.0..90.).contains(&zone) || (206.0..282.).contains(&zone) {
                ["ENV_WIND2", "ENV_DRONING1", "ENV_WATERFALL2", "ENV_MERRY_GO_ROUND_CREAKING", "ENV_WIND1"][self.race.m]
            } else {
                "ENV_WIND1"
            };
            fx.ambience = Some(sound);
        }
    }
    fn at(&self, x: f32, z: f32) -> Vec3 {
        let m = self.race.m;
        let here = self.race.riders[0].z;
        let bend = |d: f32| (d / (56. - m as f32 * 4.) + m as f32).sin() * (4. + m as f32 * 1.3);
        let split = ((z % 300. - 110.) / 84.).clamp(0., 1.) * std::f32::consts::PI;
        // The two trails wrap around a ravine, rejoining before the next landmark.
        let branch = (x / 0.2).clamp(-1., 1.) * split.sin().powi(2) * 4.;
        vec3(x * 9. + branch + bend(z) - bend(here), altitude(z, m) - altitude(here, m), here - z)
    }
}
impl Play for Run {
    fn restart(&mut self) -> bool {
        self.leg = 0;
        self.bank = 0;
        self.scores = [0; 4];
        self.change(if self.race.mode == Mode::Cup { CUPS[self.cup][0] } else { self.race.m }, self.race.mode);
        true
    }
    fn cancel(&mut self) {
        self.race.riders[0].cancel_jump();
    }
    fn tick(&mut self, dt: f32, i: Input, fx: &mut Fx) {
        self.update(dt, i, fx);
    }
    fn paint(&self, f: &mut Fb, fx: &Fx, s: &mut Scene) {
        self.scene(f, fx, s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tap(r: R) -> Input {
        let (x, y) = r.center();
        Input { point: Some((x as f32, y as f32)), press: true, ..Default::default() }
    }
    #[test]
    fn menu_selects_all_courses_and_modes_without_starting() {
        let mut g = Run::new();
        let mut fx = Fx::default();
        for n in 0..4 {
            g.update(0.02, tap(tab(n)), &mut fx);
            for m in 0..5 {
                assert_eq!(g.race.m, m);
                assert_eq!(g.race.mode, MODES[n]);
                g.update(0.02, tap(RIGHT), &mut fx);
                assert!(g.phase == Phase::Choose && fx.ambience.is_none());
            }
        }
        g.update(0.02, tap(LEFT), &mut fx);
        assert_eq!(g.race.m, 4);
    }
    #[test]
    fn hold_alone_never_wins_at_phone_rates() {
        for fps in [30, 60, 120] {
            for m in 0..5 {
                let mut g = Run::new();
                let mut fx = Fx::default();
                g.change(m, Mode::Race);
                for _ in 0..fps * 150 {
                    g.update(1. / fps as f32, Input { left: true, right: true, ..Default::default() }, &mut fx);
                    if fx.end.is_some() {
                        break;
                    }
                }
                assert_eq!(fx.end, Some(false), "mountain {m}, {fps} Hz");
                assert!(fx.ambience.is_none());
            }
        }
    }
    #[test]
    fn cancelled_tuck_does_not_launch() {
        let mut g = Run::new();
        let mut fx = Fx::default();
        g.tick(0.2, Input { left: true, right: true, ..Default::default() }, &mut fx);
        assert!(fx.ambience.is_some());
        g.cancel();
        g.tick(0.02, Input::default(), &mut fx);
        assert_eq!(g.race.riders[0].air, 0.);
    }
    #[test]
    fn both_cups_run_three_legs_and_deliver_once() {
        for cup in 0..2 {
            let mut g = Run::new();
            let mut fx = Fx::default();
            g.records = Records::default();
            g.update(0.01, tap(tab(4)), &mut fx);
            if cup == 1 {
                g.update(0.01, tap(RIGHT), &mut fx);
            }
            for leg in 0..3 {
                assert_eq!(g.leg, leg);
                assert_eq!(g.race.m, CUPS[cup][leg]);
                for _ in 0..4800 {
                    let r = &g.race;
                    let c = pilot(&r.riders[0], r.m, &r.features, r.time, 0, None);
                    g.update(
                        1. / 30.,
                        Input { accept: true, left: c.tuck || c.edge < 0., right: c.tuck || c.edge > 0., ..Default::default() },
                        &mut fx,
                    );
                    if g.phase == Phase::Podium || fx.end.is_some() {
                        break;
                    }
                }
                assert_eq!(g.scores[0], (leg + 1) as u32 * 9);
                if leg < 2 {
                    assert!(g.phase == Phase::Podium && fx.end.is_none());
                    g.update(0.1, Input::default(), &mut fx);
                    g.update(0.1, Input { accept: true, ..Default::default() }, &mut fx);
                }
            }
            assert_eq!(fx.end, Some(true));
            assert_eq!(g.records.cups, 1 << cup);
            let loaded: Records = serde_json::from_value(serde_json::to_value(&g.records).unwrap()).unwrap();
            assert_eq!(loaded.unlocked(), 4);
            assert!(g.restart());
            assert!(g.phase == Phase::Choose);
            assert_eq!(g.scores, [0; 4]);
            assert_eq!(g.race.m, CUPS[cup][0]);
        }
    }
    #[test]
    fn records_need_distinct_peaks_and_faster_times() {
        let mut rec = Records::default();
        let mut r = Race::new(0, Mode::Trial);
        r.time = 42.;
        assert!(!rec.record(&r));
        r.cleared = true;
        assert!(rec.record(&r));
        assert!(!rec.record(&r));
        assert_eq!(rec.unlocked(), 2);
        r.m = 2;
        rec.record(&r);
        assert_eq!(rec.unlocked(), 3);
        rec.quests = 7;
        assert_eq!(rec.unlocked(), 4);
    }
}
