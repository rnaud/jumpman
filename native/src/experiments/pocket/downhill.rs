//! Deterministic downhill simulation. All riders use the same controls and collisions.
//! z is metres from the start, x is a fraction of the piste's half-width.
pub const STEP: f32 = 1. / 120.;
pub const NAMES: [&str; 5] = ["FROST PEAK", "EMBER RUN", "FERN FALLS", "GHOST RIDGE", "SKY ISLES"];
pub const LENGTH: [f32; 5] = [1200., 1500., 1500., 1800., 1800.];
pub const PAR: [f32; 5] = [41., 55., 54., 64., 60.];
pub const TARGET: [u32; 5] = [900, 1200, 1500, 1700, 2200];
pub const BOARDS: [&str; 4] = ["CARVER", "JET", "CLOUD", "RAPTOR"];
pub const TASKS: [&str; 5] = ["GRIND 3 RAILS", "CLEAR 4 RIVERS", "RIDE 4 ROOTS", "FIND 2 CUTS", "LAND 3 SPINS"];
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Gate,
    Pine,
    Log,
    Ramp,
    Rail,
    Arch,
    Bridge,
    Lava,
    Vent,
    Ghost,
    Lift,
    Void,
}
use Kind::*;
#[derive(Clone, Copy, Debug)]
pub struct Feature {
    pub z: f32,
    pub x: f32,
    pub kind: Kind,
}
impl Feature {
    pub fn center(self, t: f32) -> f32 {
        match self.kind {
            Ghost => 0.67 * (1.85 * t + self.z).sin(),
            Lift => 0.54 * (1.55 * t + self.z).sin(),
            _ => self.x,
        }
    }
    pub fn active(self, t: f32) -> bool {
        match self.kind {
            Vent => (t + self.z * 0.13) % 3.2 < 1.85,
            Lift => (t + self.z * 0.11) % 4. < 2.85,
            _ => true,
        }
    }
    pub fn gap(self) -> f32 {
        match self.kind {
            Lava => 6.,
            Lift => 7.,
            Void => 10.,
            Bridge => 6.,
            _ => 0.,
        }
    }
    pub fn jump(self) -> bool {
        matches!(self.kind, Log | Lava | Bridge | Lift | Void)
    }
}
pub fn fork(z: f32) -> bool {
    (111.0..193.).contains(&(z % 300.))
}
pub fn express(z: f32, m: usize) -> f32 {
    if ((z / 300.) as usize + m) % 2 == 0 {
        -1.
    } else {
        1.
    }
}
pub fn altitude(z: f32, m: usize) -> f32 {
    -0.15 * z + 3.2 * (z / 29. + m as f32).sin() + 1.15 * (z / 14.).cos()
}
pub fn grade(z: f32, m: usize) -> f32 {
    altitude(z - 0.5, m) - altitude(z + 0.5, m)
}
pub fn course(m: usize) -> Vec<Feature> {
    let mut features = Vec::new();
    for section in 0..(LENGTH[m] as usize / 300) {
        let base = section as f32 * 300.;
        let fast = express(base, m);
        let bend = if section % 3 == 1 { -fast } else { fast };
        let mut add = |d, x, kind| features.push(Feature { z: base + d, x, kind });
        add(28., if section == 0 { 0. } else { bend * 0.48 }, Gate);
        match m {
            0 => {
                add(51., bend * 0.55, Ramp);
                add(51., -bend * 0.55, Pine);
                add(73., 0., Log);
            }
            1 => {
                add(45., bend * 0.46, Vent);
                add(73., 0., Lava);
            }
            2 => {
                add(44., 0., Pine);
                add(44., bend * 0.53, Rail);
                add(78., -bend * 0.34, Pine);
            }
            3 => {
                add(43., 0., Ghost);
                add(73., 0., Lift);
            }
            _ => {
                add(48., bend * 0.48, Ramp);
                add(68., 0., Void);
            }
        }
        // A clean star line skips the last bend. The outside rail is safer.
        add(102., fast * 0.54, Arch);
        add(119., -fast * 0.55, Rail);
        add(141., fast * 0.54, Log);
        add(170., fast * 0.54, Arch);
        add(177., -fast * 0.55, Gate);
        match m {
            0 => {
                add(210., -bend * 0.52, Gate);
                add(232., 0., Bridge);
                add(271., bend * 0.48, Rail);
            }
            1 => {
                add(213., 0., Vent);
                add(231., bend * 0.52, Ramp);
                add(246., 0., Lava);
                add(278., -bend * 0.41, Vent);
            }
            2 => {
                add(213., 0., Pine);
                add(213., -bend * 0.56, Rail);
                add(244., -bend * 0.54, Pine);
                add(261., bend * 0.53, Ramp);
                add(280., 0., Log);
            }
            3 => {
                add(214., 0., Ghost);
                add(249., 0., Lift);
                add(282., 0., Ghost);
            }
            _ => {
                add(214., -bend * 0.49, Ramp);
                add(234., 0., Void);
                add(267., bend * 0.49, Ramp);
                add(284., 0., Void);
            }
        }
    }
    features
}

#[derive(Clone, Copy, Default)]
pub struct Controls {
    pub edge: f32,
    pub tuck: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub turn: f32,
    pub speed: f32,
    pub float: f32,
    pub grace: f32,
    pub grip: f32,
}
impl Style {
    pub fn new(board: usize, hero: usize) -> Self {
        let mut s = Self { turn: 1., speed: 0., float: 1., grace: 0.17, grip: 1. };
        match board {
            0 => s.turn = 1.16,
            1 => {
                s.speed = 2.5;
                s.grip = 0.76;
            }
            2 => {
                s.float = 1.21;
                s.speed = -1.;
            }
            _ => {
                s.grip = 1.4;
                s.grace += 0.055;
                s.turn = 0.9;
            }
        }
        match hero {
            1 => {
                s.speed += 1.2;
                s.turn *= 0.91;
            }
            2 => s.grip *= 1.24,
            3 => s.turn *= 1.11,
            4 => s.float *= 1.09,
            5 => s.grace += 0.035,
            _ => s.grip *= 1.06,
        }
        s
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub enum Event {
    #[default]
    None,
    Jump,
    Crash,
    Gate,
    Grind,
    Launch,
    Cut,
    Spin,
    Double,
    Clear,
    Skid,
}
#[derive(Clone, Debug)]
pub struct Rider {
    pub x: f32,
    pub z: f32,
    pub v: f32,
    pub speed: f32,
    pub tuck: f32,
    pub air: f32,
    pub duration: f32,
    pub spin: f32,
    pub rail: f32,
    pub stun: f32,
    pub boost: f32,
    pub combo: u32,
    pub tricks: u32,
    pub style_score: u32,
    pub points: u32,
    pub cuts: u32,
    pub rails: u32,
    pub rivers: u32,
    pub crashes: u32,
    pub place: usize,
    pub out: bool,

    pub event: Event,
    side: f32,
    clean: bool,
    entry: bool,
    cursor: usize,
    settled: f32,
    buffer: f32,
}
impl Rider {
    pub fn new(i: usize) -> Self {
        Self {
            x: [0., -0.56, 0.57, 0.12][i],
            z: [0., 4., 7., 11.][i],
            v: 0.,
            speed: 17.,
            tuck: 0.,
            air: 0.,
            duration: 1.,
            spin: 0.,
            rail: 0.,
            stun: 0.,
            boost: 0.,
            combo: 0,
            tricks: 0,
            style_score: 0,
            points: 0,
            cuts: 0,
            rails: 0,
            rivers: 0,
            crashes: 0,
            place: 0,
            out: false,
            event: Event::None,
            side: 0.,
            clean: false,
            entry: false,
            cursor: 0,
            settled: 0.,
            buffer: 0.,
        }
    }
    pub fn height(&self) -> f32 {
        let u = self.air / self.duration;
        10.8 * u * (1. - u) * self.duration * self.duration + if self.rail > 0. { 0.54 } else { 0. }
    }
    pub fn task(&self, m: usize) -> u32 {
        match m {
            0 | 2 => self.rails,
            1 => self.rivers,
            3 => self.cuts,
            _ => self.tricks,
        }
    }
    pub fn cancel_jump(&mut self) {
        self.tuck = 0.;
        self.buffer = 0.;
    }
    pub fn live(&self) -> bool {
        self.place == 0 && !self.out
    }
    fn jump(&mut self, s: Style, ramp: bool) {
        self.duration = s.float * if ramp { 1.24 } else { 0.94 };
        self.air = self.duration;
        self.rail = 0.;
        self.spin = 0.;
        self.buffer = 0.;
        self.settled = 0.;
        self.event = Event::Jump;
    }
    fn crash(&mut self) {
        if self.stun > 0. {
            return;
        }
        self.crashes += 1;
        self.stun = 0.94;
        self.boost = 0.;
        self.rail = 0.;
        self.air = 0.;
        self.speed = 5.;
        self.v *= 0.22;
        self.clean = false;
        self.tuck = 0.;
        self.buffer = 0.;
        self.combo = 0;
        self.event = Event::Crash;
    }
    fn reward(&mut self, e: Event, p: u32, boost: f32) {
        self.event = e;
        self.boost = self.boost.max(boost);
        self.combo = (self.combo + 1).min(6);
        self.points += p * self.combo;
        if matches!(e, Event::Spin | Event::Double | Event::Grind) {
            self.style_score += p * (3 + self.combo) / 4;
        }
    }
    fn land(&mut self, s: Style) {
        let rev = self.spin.abs();
        if rev < 0.4 {
            return;
        }
        let turns = rev.round();
        if (rev - turns).abs() > s.grace || self.settled < 0.065 {
            if (rev - turns).abs() > 0.36 {
                self.crash();
            } else {
                self.speed *= 0.64;
                self.combo = 0;
                self.event = Event::Skid;
            }
        } else {
            self.tricks += 1;
            if turns >= 2. {
                self.reward(Event::Double, 480, 2.)
            } else {
                self.reward(Event::Spin, 230, 1.4)
            }
        }
    }
    pub fn advance(&mut self, m: usize, features: &[Feature], time: f32, ctl: Controls, s: Style) {
        use Event as E;
        self.event = E::None;
        if !self.live() {
            return;
        }
        self.stun = (self.stun - STEP).max(0.);
        self.boost = (self.boost - STEP).max(0.);
        self.rail = (self.rail - STEP).max(0.);
        self.buffer = (self.buffer - STEP).max(0.);
        let edge = if self.stun > 0. || ctl.tuck { 0. } else { ctl.edge };
        let airborne = self.air > 0.;
        if ctl.tuck && self.stun == 0. {
            self.tuck += STEP;
        } else {
            if self.tuck >= 0.085 {
                self.buffer = 0.11;
            }
            self.tuck = 0.;
        }
        if airborne {
            self.air = (self.air - STEP).max(0.);
            self.spin += edge * STEP * 2.;
            if edge == 0. {
                self.settled += STEP;
            } else {
                self.settled = 0.;
            }
            if self.air == 0. {
                self.land(s);
            }
        }
        if self.buffer > 0. && self.air == 0. && self.stun == 0. {
            self.jump(s, false);
        }
        // A reverse edge scrubs lateral momentum. On ice the board continues to slide.
        let grip = if self.air > 0. {
            3.6
        } else if m == 0 && self.z % 300. > 194. {
            4.3
        } else {
            8.1
        } * s.grip;
        let desired = edge * s.turn * if self.air > 0. { 0.62 } else { 1.64 };
        let braking = if self.v * edge < 0. { 1.36 } else { 1. };
        self.v += (desired - self.v) * (STEP * grip * braking).min(1.);
        if self.rail <= 0. {
            self.x = (self.x + self.v * STEP).clamp(-0.98, 0.98);
        }
        if fork(self.z) {
            if self.side == 0. {
                self.side = if self.x < 0. { -1. } else { 1. };
                self.clean = self.entry;
                if self.x.abs() < 0.19 {
                    self.crash();
                }
            }
            if self.x * self.side < 0.21 {
                self.v = 0.;
                self.x = self.side * 0.21;
            }
        } else {
            self.side = 0.;
        }
        let g = grade(self.z, m);
        let drive = if self.stun > 0. {
            5.
        } else if self.x.abs() > 0.88 {
            12.
        } else if self.boost > 0. {
            37.
        } else if self.rail > 0. {
            32.
        } else if ctl.tuck {
            29.5 + s.speed
        } else {
            23.5 + s.speed
        };
        let goal = drive + g * 12. - 1.8 - self.v.abs() * 1.35;
        self.speed += (goal - self.speed)
            * STEP
            * if self.stun > 0. {
                8.
            } else if self.air > 0. {
                0.5
            } else if goal < self.speed {
                2.1
            } else {
                1.55
            };
        let prev = self.z;
        self.z += self.speed * STEP;
        while let Some(&f) = features.get(self.cursor) {
            if f.z > self.z {
                break;
            }
            let dx = (self.x - f.center(time)).abs();
            let first = prev <= f.z;
            let last = self.z >= f.z + f.gap();
            if last {
                self.cursor += 1;
            }
            if self.stun <= 0. {
                match f.kind {
                    Gate if dx < 0.25 => self.reward(E::Gate, 85, 0.58),
                    Pine if dx < 0.19 => self.crash(),
                    Vent if dx < 0.26 && f.active(time) && self.height() < 1.85 => self.crash(),
                    Ghost if dx < 0.21 && self.height() < 1.55 => self.crash(),
                    Log if self.height() < 0.82 && (if f.x == 0. { self.x.abs() < 0.79 } else { self.x * f.x > 0. }) => {
                        self.crash()
                    }
                    Ramp if dx < 0.29 && self.air == 0. => {
                        self.jump(s, true);
                        self.reward(E::Launch, 70, 0.65);
                    }
                    Rail if dx < 0.23 && self.height() < 0.9 => {
                        self.x = f.x;
                        self.v = 0.;
                        self.rail = 0.54;
                        self.air = 0.;
                        self.rails += 1;
                        self.reward(E::Grind, 145, 0.75);
                    }
                    Arch if !fork(f.z) => {
                        self.entry = dx < 0.26;
                        if self.entry {
                            self.reward(E::Gate, 90, 0.45);
                        }
                    }
                    Arch if dx < 0.26 && self.clean => {
                        self.cuts += 1;
                        self.reward(E::Cut, 480, 1.85);
                        self.z += 17.;
                    }
                    Bridge | Lava | Void | Lift => {
                        let supported = (f.kind == Lift && f.active(time) && dx < 0.32)
                            || (f.kind == Bridge && self.x.abs() < 0.56 && self.speed > 22.);
                        if self.air == 0. && !supported {
                            // Recover across the far lip. One missed crossing is one crash.
                            self.crash();
                            if !last {
                                self.cursor += 1;
                            }
                        } else if last && !first {
                            if f.kind == Lava {
                                self.rivers += 1;
                            }
                            self.reward(E::Clear, 75, 0.35);
                        }
                    }
                    _ => (),
                }
            }
            if !last {
                break;
            }
        }
    }
}

// Each rival sees the next section of piste. They commit to a line, sometimes
// misread a hazard and make a new decision after a mistake or overtake.
pub fn pilot(r: &Rider, m: usize, features: &[Feature], time: f32, id: usize, traffic: Option<f32>) -> Controls {
    let sector = (r.z / 300.) as usize;
    let side = express(r.z, m);
    let attack = match id {
        0 => true,
        1 => false,
        2 => sector % 2 == 0,
        _ => sector % 3 != 0,
    };
    let line = if attack { side * 0.54 } else { -side * 0.55 };
    let ahead = &features[r.cursor..];
    let preferred = if r.z % 300. > 80. && r.z % 300. < 190. { line } else { 0. };
    let mut aim = preferred;
    let mut jump = false;
    let mut prep = false;
    let mut distance = 99.;
    for &f in ahead {
        let d = f.z - r.z;
        if d > 39. {
            break;
        }
        let miss = id != 0 && (r.cursor * 17 + id * 13 + m * 7) % [1, 6, 9, 12][id] == 0;
        if f.jump() && d > 0. && (f.x == 0. || f.x * line > 0.) && !miss {
            let delta = d / r.speed.max(10.);
            if delta < 0.68 && r.air <= 0. {
                prep = true;
                jump = delta < 0.35 && r.tuck >= 0.085;
            }
        }
        if d < 0. || d > distance || miss {
            continue;
        }
        let x = f.center(time + d / r.speed.max(10.));
        match f.kind {
            Arch => aim = line,
            Gate | Rail if fork(f.z) && attack => continue,
            Gate | Rail | Ramp => aim = x,
            Pine | Ghost | Vent => {
                if x.abs() < 0.22 {
                    aim = if r.x.abs() > 0.2 { r.x.signum() * 0.55 } else { side * 0.55 };
                } else {
                    aim = -x.signum() * 0.32;
                }
            }
            Log if f.x != 0. => aim = line,
            _ => continue,
        }
        distance = d;
    }
    if r.air > 0. {
        let trick = id != 1 && (id == 0 || r.duration > 1.1 || sector % 2 == id % 2);
        let want = if r.duration > 1.2 && id != 2 { 2. } else { 1. };
        let dir = if r.spin == 0. {
            if r.x > 0. {
                -1.
            } else {
                1.
            }
        } else {
            r.spin.signum()
        };
        return Controls { edge: if trick && r.spin.abs() < want - 0.01 && r.air > 0.08 { dir } else { 0. }, tuck: false };
    }
    if prep {
        return Controls { edge: 0., tuck: !jump };
    }
    if distance > 24. && !fork(r.z) {
        if let Some(other) = traffic {
            aim = if other > 0. { -0.46 } else { 0.46 };
        }
    }
    let dx = aim - r.x - r.v * 0.11;
    let edge = if dx.abs() > 0.08 { dx.signum() } else { 0. };
    // A tuck is a commitment. Releasing it launches the board.
    let straight = distance > 21. && edge == 0. && (id == 0 || id == 3);
    Controls { edge, tuck: straight }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Race,
    Trial,
    Style,
    Knockout,
    Cup,
}
pub const MODES: [Mode; 5] = [Mode::Race, Mode::Trial, Mode::Style, Mode::Knockout, Mode::Cup];
pub const CUTS: [f32; 3] = [0.32, 0.61, 0.86];
pub struct Race {
    pub riders: [Rider; 4],
    pub m: usize,
    pub mode: Mode,
    pub time: f32,
    pub features: Vec<Feature>,
    pub gap: f32,
    pub cut: usize,
    pub caught: bool,
    pub cleared: bool,
}
impl Race {
    pub fn new(m: usize, mode: Mode) -> Self {
        let mut riders = std::array::from_fn(Rider::new);
        if matches!(mode, Mode::Trial | Mode::Style) {
            for r in &mut riders[1..] {
                r.out = true;
            }
        }
        Self { riders, m, mode, time: 0., features: course(m), gap: 65., cut: 0, caught: false, cleared: false }
    }
    pub fn rank(&self, i: usize) -> usize {
        let r = &self.riders[i];
        if r.place > 0 {
            return r.place;
        }
        1 + self.riders.iter().filter(|o| !o.out && (o.place > 0 || o.z > r.z)).count()
    }
    pub fn step(&mut self, ctl: Controls, style: Style) {
        self.time += STEP;
        let mut actions = [ctl; 4];
        for i in 1..4 {
            let r = &self.riders[i];
            if !r.live() {
                continue;
            }
            let traffic = self
                .riders
                .iter()
                .find(|o| o.live() && (0.01..6.).contains(&(o.z - r.z)) && (o.x - r.x).abs() < 0.28)
                .map(|o| o.x);
            actions[i] = pilot(r, self.m, &self.features, self.time, i, traffic);
        }
        let length = LENGTH[self.m];
        let mut arrivals = Vec::new();
        for (i, r) in self.riders.iter_mut().enumerate() {
            if !r.live() {
                continue;
            }
            let before = r.z;
            r.advance(self.m, &self.features, self.time, actions[i], if i == 0 { style } else { Style::new(0, i) });
            if r.z >= length {
                arrivals.push((i, (length - before) / (r.z - before)));
            }
        }
        arrivals.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut place = self.riders.iter().filter(|r| r.place > 0).count();
        for (i, _) in arrivals {
            place += 1;
            self.riders[i].place = place;
        }
        if self.mode == Mode::Knockout && self.cut < 3 && self.riders.iter().any(|r| r.z >= length * CUTS[self.cut]) {
            let loser =
                self.riders.iter().enumerate().filter(|(_, r)| r.live()).min_by(|a, b| a.1.z.total_cmp(&b.1.z)).unwrap().0;
            self.riders[loser].out = true;
            self.cut += 1;
        }
        let me = &self.riders[0];
        let chase = if self.mode == Mode::Style { 16. } else { 18.4 + self.m as f32 * 0.45 };
        self.gap = (self.gap + (me.speed - chase) * STEP).min(76.);
        if me.event == Event::Crash {
            self.gap -= 7.;
        }
        if me.place > 0 {
            self.cleared = true;
        } else if self.gap <= 0. {
            self.caught = true;
            self.riders[0].out = true;
        }
    }
    pub fn won(&self) -> bool {
        self.cleared
            && match self.mode {
                Mode::Trial => self.time <= PAR[self.m],
                Mode::Style => self.riders[0].style_score >= TARGET[self.m],
                _ => self.riders[0].place == 1,
            }
    }
    pub fn standings(&self) -> [usize; 4] {
        let mut ids = [0, 1, 2, 3];
        ids.sort_by_key(|&i| (self.riders[i].out, self.rank(i)));
        ids
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn drive(m: usize, mode: Mode, passive: bool, board: usize) -> Race {
        let mut race = Race::new(m, mode);
        for _ in 0..18000 {
            let ctl = if passive {
                Controls { edge: 0., tuck: true }
            } else {
                pilot(&race.riders[0], m, &race.features, race.time, 0, None)
            };
            race.step(ctl, Style::new(board, 0));
            if !race.riders[0].live() {
                break;
            }
        }
        race
    }
    #[test]
    fn modes_and_challenges_are_reachable() {
        for m in 0..5 {
            for mode in [Mode::Trial, Mode::Style, Mode::Knockout] {
                let r = drive(m, mode, false, 0);
                assert!(r.won(), "{m} {mode:?} finished at {} with {} cuts", r.riders[0].z, r.cut);
                if mode == Mode::Knockout {
                    assert_eq!(r.cut, 3);
                }
                assert!(r.riders[0].task(m) >= [3, 4, 4, 2, 3][m]);
            }
        }
    }
    #[test]
    fn control_and_landing_tradeoffs() {
        let mut r = Rider::new(0);
        let s = Style::new(0, 0);
        r.spin = 1.;
        r.settled = 0.1;
        r.land(s);
        assert_eq!(r.event, Event::Spin);
        r.spin = 2.;
        r.land(s);
        assert_eq!(r.event, Event::Double);
        r.settled = 0.;
        r.land(s);
        assert_eq!(r.event, Event::Skid);
        r.spin = 1.5;
        r.land(s);
        assert_eq!(r.event, Event::Crash);
        assert_eq!(r.combo, 0);
        assert!(Style::new(2, 4).float > s.float);
        assert!(Style::new(1, 1).speed > s.speed);
        assert!(Style::new(3, 2).grip > s.grip);
    }
    #[test]
    fn failed_crossing_costs_one_crash() {
        let mut r = Rider::new(0);
        let features = [Feature { z: 1., x: 0., kind: Void }];
        for _ in 0..360 {
            r.advance(4, &features, 0., Controls::default(), Style::new(0, 0));
        }
        assert_eq!(r.crashes, 1);
        assert!(r.z > 11.);
    }
    #[test]
    fn no_passive_trial_gold() {
        for m in 0..5 {
            for board in 0..4 {
                assert!(!drive(m, Mode::Trial, true, board).won());
            }
        }
    }
    #[test]
    fn no_free_wins() {
        for m in 0..5 {
            for board in 0..4 {
                let race = drive(m, Mode::Race, true, board);
                let me = &race.riders[0];
                println!("{} {} passive {}m place {} crashes {}", NAMES[m], board, me.z, me.place, me.crashes);
                assert!(!race.won() && !me.live());
            }
        }
    }
    #[test]
    fn skilled_line() {
        let mut wins = 0;
        for m in 0..5 {
            let race = drive(m, Mode::Race, false, 0);
            let me = &race.riders[0];
            println!(
                "{} {:.1}s place {} crashes {} trick {} cuts {} rail {} score {} rivals {:?}",
                NAMES[m],
                race.time,
                me.place,
                me.crashes,
                me.tricks,
                me.cuts,
                me.rails,
                me.style_score,
                race.riders.each_ref().map(|r| (r.z as i32, r.crashes, r.tricks, r.cuts))
            );
            wins += race.won() as i32;
        }
        assert_eq!(wins, 5);
    }
}
