use super::{
    art::*,
    scene::{Prop, Scene},
    Fx, Input, Play,
};
use crate::experiments::foes::Species;

type Pos = (i32, i32);
// Capitals are record plates, lowercase is the linked gate. A guard alternates
// between ! and the square to its right. The star is always the goal.
const ROOMS: [[&str; 5]; 6] = [
    ["#########", "#.A######", "#.#######", "#S..a..$#", "#########"],
    ["#....A###", "#.#######", "#S.a...$#", "#########", "#########"],
    ["#####..B#", "#####.###", "#S..a..b$", "#.#######", "#..A#####"],
    ["#A#######", "#.##...B#", "#.##!.###", "#S.a..b.$", "#########"],
    ["####...C#", "#A##b####", "#.##....B", "#S..a####", "###....c$"],
    ["#...A#.B#", "#.##...##", "#S.a.!..#", "##c###b##", "##..$#C##"],
];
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
        let next = (x + dx, y + dy);
        let t = self.route.len();
        let c = cell(self.level, next);
        self.until = 0.;
        if c == b'#' {
            self.say("WALL   /   TRY ANOTHER WAY", fx);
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
        if c == b'$' {
            fx.score += 1500 - 20 * self.moves.min(65) as u32;
            self.clear = true;
            let (a, b) = xy(next);
            fx.burst(a, b, GOLD);
            fx.cue = Some("star_sound");
            if self.level + 1 == ROOMS.len() {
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
        if self.clear {
            if i.press || i.accept {
                *self = Self::room(self.level + 1)
            }
            return;
        }
        if i.hit(RESET) || i.choice == Some(1) {
            *self = Self::room(self.level);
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
        let t = self.route.len() - 1;
        let glow = COLORS[self.level % 3];
        gradient(f, 0, 320, INK, mix(INK, glow, 0.45));
        if scene.sky(f, ["bbh", "wdw", "bits"][self.level % 3], 0, 320, 160 * self.level as i32) {
            rect(f, 0, 32, 640, 288, with_alpha(INK, 86));
        }
        for x in [56, 584] {
            for j in 0..7 {
                let r = 8. + (j as f32 * 12. + fx.time * 9.) % 84.;
                f.ring(x as f32, 160., r, 1., mix(INK, glow, 0.4));
            }
            for j in 0..3 {
                let col = COLORS[j];
                if tile(self.level, b'A' + j as u8).is_some() {
                    let u = x + j as i32 * 25 - 25;
                    if x == 56 {
                        jewel(f, u, 81, 11, if self.echoes[j].is_empty() { mix(INK, col, 0.32) } else { col });
                    }
                }
            }
        }
        bar(f, &format!("ECHO HEIST  {}/6", self.level + 1), fx.score, 0);
        label(f, 515, 11, &format!("{} MOVES", self.moves), 1, ICE);
        panel(f, R::new(109, 40, 422, 239), VIOLET);
        for i in 0..45 {
            let p = (i % 9, i / 9);
            let (x, y) = xy(p);
            let c = cell(self.level, p);
            rect(f, x - 22, y - 22, 44, 44, if i % 2 == 0 { rgb(0x43486c) } else { rgb(0x3a4064) });
            let r = R::new(x - 22, y - 22, 44, 44);
            if scene.draw(f, "tile", r) {
                f.rect(r, with_alpha(rgb(0x706e99), 216));
            }
            f.hline(x - 21, y - 21, 42, rgb(0x8996be));
            match c {
                b'#' => {
                    if scene.draw(f, "stone", r) {
                        f.rect(r, with_alpha(INK, 168));
                        f.hline(x - 21, y - 21, 42, rgb(0x6a658a));
                        rect(f, x - 22, y + 15, 44, 7, with_alpha(INK, 160));
                        if i % 8 == 0 {
                            scene.draw(f, "crate", r.inflate(-3));
                        }
                        continue;
                    }
                    rect(f, x - 22, y - 22, 44, 44, rgb(0x191936));
                    for j in 0..3 {
                        let w = if j == 1 { 12 } else { 27 };
                        for (left, n) in [(x - 21, w), (x - 20 + w, 41 - w)] {
                            rect(f, left, y - 23 + j * 12, n, 11, rgb(0x29274c));
                            f.hline(left, y - 23 + j * 12, n, rgb(0x383862))
                        }
                    }
                    if i % 7 == 0 {
                        star(f, x, y, 5, GOLD);
                        f.disc(x as f32, y as f32, 13., with_alpha(GOLD, 35))
                    }
                }
                b'A'..=b'C' | b'a'..=b'c' => {
                    let j = (c.to_ascii_uppercase() - b'A') as usize;
                    let tint = COLORS[j];
                    if c.is_ascii_uppercase() {
                        f.ring(x as f32, y as f32, 17., 3., tint);
                    } else if !self.open(j, t) {
                        for k in -2..=2 {
                            rect(f, x + k * 9 - 2, y - 21, 5, 42, tint)
                        }
                        rect(f, x - 11, y - 10, 22, 21, INK);
                    } else {
                        f.hline(x - 20, y + 18, 40, tint);
                    }
                    label(f, x, y - 7, &(c.to_ascii_uppercase() as char).to_string(), 2, tint);
                }
                b'$' => {
                    f.disc(x as f32, y as f32, 20., with_alpha(GOLD, 68));
                    if !scene.prop(Prop::Star, x as f32, y as f32, 36., 0.65 * (fx.time * 2.).sin()) {
                        star(f, x, y, 17, GOLD);
                    }
                    star(f, x + 12, y - 10, 4, PAPER)
                }
                _ => (),
            }
        }
        if let Some(p) = self.guard(t + 1) {
            let (x, y) = xy(p);
            label(f, x, y - 7, "!", 2, ROSE);
        }
        if let Some(p) = self.guard(t) {
            let (x, y) = xy(p);
            f.ring(x as f32, y as f32, 20., 2., ROSE);
            if !scene.foe(
                1,
                if self.level % 2 == 0 { Species::Grublin } else { Species::Octorok },
                x as f32,
                y as f32 + 15.,
                11.,
                fx.time,
            ) && !scene.prop(Prop::Goomba, x as f32, y as f32, 34., 0.)
            {
                imp(f, x, y, 3, ROSE);
            }
        }
        for (j, path) in self.echoes.iter().enumerate() {
            if path.is_empty() {
                continue;
            }
            for &p in path.iter().take(t) {
                let (x, y) = xy(p);
                f.disc(x as f32, y as f32, 2., COLORS[j])
            }
            let p = path[t.min(path.len() - 1)];
            let (x, y) = xy(p);
            f.disc(x as f32, y as f32, 17., with_alpha(COLORS[j], 118));
            if !scene.draw(f, "boo", R::new(x - 15, y - 15, 30, 30)) && !scene.prop(Prop::Boo, x as f32, y as f32, 25., 0.) {
                hero(f, x - 4, y, 2, COLORS[j]);
            }
            if !self.open(j, t) {
                let (a, b) = xy(*path.last().unwrap());
                label(f, a + 12, b + 8, &(path.len() - 1 - t).to_string(), 1, PAPER)
            }
        }
        let (x, y) = xy(self.here());
        let u = ((fx.time - self.last_step) * 9.).min(1.);
        let (a, b) = xy(self.route[t.saturating_sub(1)]);
        let px = x as f32 + (a - x) as f32 * (1. - u);
        let py = y as f32 + (b - y) as f32 * (1. - u) - 12. * u * (1. - u);
        if !scene.player(px, py + 17., 38., 0.42 * (x - a).signum() as f32, 0., if u < 1. { u } else { 0. }) {
            hero(f, px as i32, py as i32, 3, ROSE);
        }
        if !self.clear {
            scene.foe(2, Species::Grublin, 58., 254., 15., fx.time);
            scene.foe(3, Species::Octorok, 581., 88., 14., fx.time);
        }
        let plate = cell(self.level, self.here());
        let on = (b'A'..=b'C').contains(&plate) && self.echoes[(plate - b'A') as usize].is_empty();
        button(f, RESET, "RESET", PAPER);
        button(f, RECORD, "RECORD", if on { GOLD } else { ICE });
        button(f, WAIT, "WAIT", PAPER);
        hint(
            f,
            if self.clear {
                "STAR TAKEN!   /   TAP FOR NEXT VAULT"
            } else if on {
                "TAP RECORD TO LEAVE AN ECHO"
            } else if fx.time < self.until {
                self.notice
            } else if self.echoes[0].is_empty() {
                "SWIPE TO A PLATE   /   RECORD YOUR ROUTE"
            } else {
                "OPEN MATCHING GATES   /   REACH THE STAR"
            },
        );
    }
}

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
                        let next = (p.0 + d.0, p.1 + d.1);
                        let c = cell(level, next);
                        if c == b'#' || ((b'a'..=b'c').contains(&c) && !g.open((c - b'a') as usize, n)) {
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
        }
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
