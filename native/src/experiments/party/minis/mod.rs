//! The mini-games: every one is played by four real Marios on a real spot of Bob-omb Battlefield (the summit, the
//! meadows, the bridge field...). Each game is an engine-free module with a deterministic seeded core and a bot policy:
//! the core reads where the four bodies are ([`Body`]), turns the controls into [`Drive`]s, and asks for knockbacks and
//! pick-ups ([`MiniEv`]); the app plays them on the full SM64 physics (`CrowdMario`), while tests and the board's headless
//! mode use [`Kin`], a small kinematic stand-in on the same [`Field`].
use super::common::*;
use std::sync::Arc;

pub mod bomb_rain;
pub mod coin_scramble;
pub mod crowd_rush;
pub mod field;
pub mod flat_out;
pub mod goomba_stomp;
pub mod race;
pub mod star_stack;
pub mod star_tag;
pub mod summit_crown;
pub mod tiny_peak;

pub use field::*;

/// How a game is controlled (shown on the intro card).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Run with the stick, A jumps.
    Run,
    /// Run, A jumps, B punches (a punch in the air is a dive).
    Fight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Mini {
    CoinScramble,
    SummitCrown,
    BombRain,
    StarTag,
    GoombaStomp,
    FlatOut,
    TinyPeak,
    CrowdRush,
    StarStack,
}

pub const MINI_COUNT: usize = 9;
pub const ALL_MINIS: [Mini; MINI_COUNT] = [Mini::CoinScramble, Mini::SummitCrown, Mini::BombRain, Mini::StarTag, Mini::GoombaStomp, Mini::FlatOut, Mini::TinyPeak, Mini::CrowdRush, Mini::StarStack];

/// How a game's scores read on the results card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreKind {
    /// A whole count (coins, stomps, stars...).
    Count,
    /// Seconds with a decimal.
    Seconds,
    /// A race: [`race::finish_score`] for a finish time, a share of the course otherwise.
    Race,
}

pub struct MiniInfo {
    pub key: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub control: Control,
    /// What the score means, for the results list.
    pub unit: &'static str,
    /// Where on the battlefield it is played.
    pub place: &'static str,
    /// The one-line goal on the intro card and the mini-game list.
    pub goal: &'static str,
}

impl Mini {
    pub fn info(self) -> MiniInfo {
        use Control::*;
        let (key, name, blurb, control, unit, place) = match self {
            Mini::CoinScramble => ("coins", "Coin Scramble", "Coins rain on the hills. Grab the most: gold coins are worth three, and some sit on the ledges.", Run, "coins", "the hills east of the mountain"),
            Mini::SummitCrown => ("crown", "Summit Crown", "Hold the crown circle on the summit alone to score. Punch rivals out of it, and off the mountain.", Fight, "seconds", "the summit"),
            Mini::BombRain => ("bombs", "Bob-omb Rain", "Bob-ombs fall where the red rings grow. Dodge the blasts: three hits and you are out.", Run, "points", "the field of wooden posts north of the start"),
            Mini::StarTag => ("star", "Star Tag", "Grab the star and keep it: it scores while you hold it. Punch the holder to steal it.", Fight, "seconds", "the floating island"),
            Mini::GoombaStomp => ("stomp", "Goomba Stomp", "Goombas pour in and chase you. Jump on them to score; bounce from one onto the next for double. Walking into one hurts.", Run, "points", "the high meadow in the north-west"),
            Mini::FlatOut => ("flat", "Flat Out", "The world goes flat: everyone runs one side-on lane over the meadow hill. Coins float along it; land on a rival's head to knock three of theirs loose.", Run, "coins", "a slice of the high meadow"),
            Mini::TinyPeak => ("tiny", "Pint-Size Peak", "Everyone is shrunk to a quarter of their size and the battlefield towers over you. Race up the giant slope to the star at the top.", Run, "race", "the giant slope from the start to the bridge"),
            Mini::CrowdRush => ("crowd", "Crowd Rush", "A crowd of Marios races you up the mountain path. Push through it: every crowd Mario who reaches the top after you is a point.", Run, "Marios beaten", "the mountain path"),
            Mini::StarStack => ("stack", "Star Stack", "Blocks drop from the sky and stack into a staircase toward the star. Climb it and grab the star; punch rivals off the steps. Do not stand under a falling block!", Fight, "stars", "the flat of the high meadow"),
        };
        let goal = match self {
            Mini::CoinScramble => "Grab the most coins.",
            Mini::SummitCrown => "Hold the crown circle alone.",
            Mini::BombRain => "Dodge the Bob-ombs.",
            Mini::StarTag => "Hold the star the longest.",
            Mini::GoombaStomp => "Stomp the most Goombas.",
            Mini::FlatOut => "Grab the most coins on the flat lane.",
            Mini::TinyPeak => "Be first to the star at the top.",
            Mini::CrowdRush => "Beat the crowd to the top.",
            Mini::StarStack => "Climb the falling blocks to the star.",
        };
        MiniInfo { key, name, blurb, control, unit, place, goal }
    }

    /// How the scores read.
    pub fn score_kind(self) -> ScoreKind {
        match self.info().unit {
            u if u.contains("seconds") => ScoreKind::Seconds,
            "race" => ScoreKind::Race,
            _ => ScoreKind::Count,
        }
    }

    /// How much bigger the battlefield is for this game (Pint-Size Peak plays on the course scaled up around the players).
    pub fn world_scale(self) -> f64 {
        match self {
            Mini::TinyPeak => tiny_peak::SCALE,
            _ => 1.0,
        }
    }

    pub fn from_key(s: &str) -> Option<Mini> {
        let s = s.to_ascii_lowercase();
        ALL_MINIS.iter().copied().find(|m| m.info().key == s || m.info().name.to_ascii_lowercase().replace([' ', '-'], "") == s.replace(['_', '-', ' '], ""))
    }

    pub fn idx(self) -> usize {
        ALL_MINIS.iter().position(|m| *m == self).unwrap()
    }

    /// Radius of the arena (SM64 units).
    pub fn radius(self) -> f64 {
        match self {
            Mini::CoinScramble => 950.0,
            Mini::SummitCrown => 700.0,
            Mini::BombRain => 800.0,
            Mini::StarTag => 800.0,
            Mini::GoombaStomp => 850.0,
            Mini::FlatOut => flat_out::HALF,
            // The races lie on a corridor along their route; on a stand-in disc the route crosses it.
            Mini::TinyPeak | Mini::CrowdRush => 3000.0,
            Mini::StarStack => 850.0,
        }
    }

    /// Build the game for the `active` players on `field`.
    pub fn make(self, seed: u64, active: [bool; 4], field: Arc<Field>) -> Box<dyn MiniGame> {
        match self {
            Mini::CoinScramble => Box::new(coin_scramble::CoinScramble::new(seed, active, field)),
            Mini::SummitCrown => Box::new(summit_crown::SummitCrown::new(seed, active, field)),
            Mini::BombRain => Box::new(bomb_rain::BombRain::new(seed, active, field)),
            Mini::StarTag => Box::new(star_tag::StarTag::new(seed, active, field)),
            Mini::GoombaStomp => Box::new(goomba_stomp::GoombaStomp::new(seed, active, field)),
            Mini::FlatOut => Box::new(flat_out::FlatOut::new(seed, active, field)),
            Mini::TinyPeak => Box::new(tiny_peak::TinyPeak::new(seed, active, field)),
            Mini::CrowdRush => Box::new(crowd_rush::CrowdRush::new(seed, active, field)),
            Mini::StarStack => Box::new(star_stack::StarStack::new(seed, active, field)),
        }
    }
}

/// Level discs of each game's size: the arenas without game data (the board core's own headless games, unit tests).
pub fn stand_in_fields() -> Vec<Arc<Field>> {
    ALL_MINIS.iter().map(|m| Arc::new(stand_in_field(*m))).collect()
}

/// One game's stand-in arena: a level disc (the side-on lane is a strip through its middle).
pub fn stand_in_field(m: Mini) -> Field {
    match m {
        Mini::FlatOut => Field::from_heights([0.0, 0.0], m.radius(), 50.0, |_, z| (z.abs() <= 30.0).then_some(0.0)),
        _ => Field::flat([0.0; 3], m.radius()),
    }
}

/// The side-on lane every Mario of a flat game is held to: a point on it and its direction (x, z), which is screen-right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub origin: [f64; 3],
    pub dir: [f64; 2],
}

impl Lane {
    /// Signed distance along the lane.
    pub fn along(&self, p: [f64; 3]) -> f64 {
        (p[0] - self.origin[0]) * self.dir[0] + (p[2] - self.origin[2]) * self.dir[1]
    }
    /// The lane point `s` along it, at height `y`.
    pub fn at(&self, s: f64, y: f64) -> [f64; 3] {
        [self.origin[0] + self.dir[0] * s, y, self.origin[2] + self.dir[1] * s]
    }
    /// `p` moved onto the lane (height kept).
    pub fn snap(&self, p: [f64; 3]) -> [f64; 3] {
        self.at(self.along(p), p[1])
    }
    /// A run direction pressed onto the lane: the lane's direction or its reverse, with the stick scaled by how much of it
    /// points along the lane.
    pub fn press(&self, d: Drive) -> Drive {
        let Some(v) = d.dir else { return d };
        let dot = v[0] * self.dir[0] + v[1] * self.dir[1];
        if dot.abs() < 0.08 {
            return Drive { dir: None, mag: 0.0, ..d };
        }
        let s = dot.signum();
        Drive { dir: Some([self.dir[0] * s, self.dir[1] * s]), mag: d.mag * dot.abs().clamp(0.6, 1.0), ..d }
    }
}

/// A solid block a game put on the course (Star Stack's falling blocks once they have landed): an axis-aligned box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub center: [f64; 3],
    pub size: [f64; 3],
}

impl Block {
    pub fn top(&self) -> f64 {
        self.center[1] + self.size[1] / 2.0
    }
    pub fn bottom(&self) -> f64 {
        self.center[1] - self.size[1] / 2.0
    }
    /// Whether (x, z) is over the block (grown by `pad`).
    pub fn over(&self, x: f64, z: f64, pad: f64) -> bool {
        (x - self.center[0]).abs() <= self.size[0] / 2.0 + pad && (z - self.center[2]).abs() <= self.size[2] / 2.0 + pad
    }
}

/// How the camera shows a game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// From behind the arena, framing every Mario (most games).
    Arena,
    /// A flat side-on view of the lane, everything between the camera and the lane cut away.
    Side(Lane),
    /// Behind one runner, looking up the course (the races): see [`MiniGame::chase`].
    Chase,
}

/// Fixed simulation step of every mini-game: one SM64 frame.
pub const DT: f32 = 1.0 / 30.0;

/// Where one player's Mario is this step (from the physics body, or from [`Kin`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub pos: [f64; 3],
    /// Facing, SM64 angle units.
    pub yaw: f64,
    pub grounded: bool,
    /// Rising fast or falling fast (stomps need a falling body).
    pub vy: f64,
    /// Punching, kicking or diving: the moves that hit.
    pub attack: bool,
}

/// What a player (person or bot) asks of their Mario this step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    /// World direction (x, z) to run toward; None lets go of the stick.
    pub dir: Option<[f64; 2]>,
    /// Stick magnitude 0..1.
    pub mag: f64,
    /// A pressed this step.
    pub jump: bool,
    /// A held (a higher jump).
    pub hold: bool,
    /// B pressed this step: punch on the ground, dive in the air.
    pub punch: bool,
}

/// What a game asks of the bodies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MiniEv {
    /// Knock player `p` away from `from` (a real knockback on the physics body).
    Knock { p: usize, from: [f64; 3], power: f64 },
    /// Put player `p` here (a fall off the arena, a start position).
    Place { p: usize, pos: [f64; 3] },
    /// Bounce player `p` up off something they stomped.
    Bounce { p: usize },
    /// A sound at a place (`SfxCue::Effect` kind).
    Cue { kind: &'static str, pos: [f64; 3] },
}

/// The mini-game contract: a deterministic core stepped once per SM64 frame.
pub trait MiniGame: Send + Sync {
    /// Where player `p` starts.
    fn start(&self, p: usize) -> [f64; 3];
    fn step(&mut self, dt: f32, bodies: &[Body; 4], drives: &[Drive; 4]);
    /// The CPU policy for player `p`, called once per step before [`MiniGame::step`].
    fn bot(&mut self, p: usize, lvl: Level, bodies: &[Body; 4]) -> Drive;
    /// Requests since the last call.
    fn events(&mut self) -> Vec<MiniEv>;
    fn done(&self) -> bool;
    fn time_left(&self) -> f32;
    /// Higher is better; inactive players report `f32::NEG_INFINITY`.
    fn scores(&self) -> [f32; 4];
    fn scene(&self, out: &mut Stage);
    /// Speed factor for a player (the star holder runs a little slower).
    fn speed(&self, _p: usize) -> f64 {
        1.0
    }
    /// Players who are out of the game (their Mario is hidden).
    fn out(&self, _p: usize) -> bool {
        false
    }
    /// This game's twist, when it has one (shown on the intro card): the same place played a different way.
    fn twist(&self) -> Option<&'static str> {
        None
    }
    /// How the camera shows the game.
    fn view(&self) -> View {
        View::Arena
    }
    /// For [`View::Chase`]: who to follow when no person plays (the leader) and the way the course runs at `pos` (x, z).
    fn chase(&self, _pos: [f64; 3]) -> Option<(usize, [f64; 2])> {
        None
    }
    /// Blocks the game has put on the course (they are solid for every Mario); `blocks_rev` changes whenever they do.
    fn blocks(&self) -> &[Block] {
        &[]
    }
    fn blocks_rev(&self) -> u32 {
        0
    }
    /// A crowd of extra full-physics Marios the game runs itself (Crowd Rush).
    fn crowd_mut(&mut self) -> Option<&mut crate::experiments::mario_crowd::MarioCrowd> {
        None
    }
}

// -- shared helpers ---------------------------------------------------------------------------

pub fn hdist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Unit direction (x, z) from `a` to `b`, None when they are on top of each other.
pub fn toward(a: [f64; 3], b: [f64; 3]) -> Option<[f64; 2]> {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let d = dx.hypot(dz);
    (d > 1.0).then(|| [dx / d, dz / d])
}

/// SM64 yaw (0 = +z, 0x4000 = +x) as a unit (x, z) vector.
pub fn yaw_dir(yaw: f64) -> [f64; 2] {
    let r = yaw / 32768.0 * std::f64::consts::PI;
    [r.sin(), r.cos()]
}

/// Whether `a` (facing `yaw`) has `b` roughly in front of it.
pub fn facing(a: &Body, b: [f64; 3], cos_limit: f64) -> bool {
    let Some(d) = toward(a.pos, b) else { return true };
    let f = yaw_dir(a.yaw);
    d[0] * f[0] + d[1] * f[1] >= cos_limit
}

/// The standard hit test: `a` attacks and `v` is close, at about the same height and in front of `a`.
pub fn hits(a: &Body, v: &Body, reach: f64) -> bool {
    a.attack && hdist(a.pos, v.pos) < reach && (a.pos[1] - v.pos[1]).abs() < 170.0 && facing(a, v.pos, 0.2)
}

/// The seats in the order they get first claim this step: rotating every step, so when two Marios reach a coin (or
/// each other) on the same frame no seat always wins the tie.
pub fn seat_order(t: f32) -> [usize; 4] {
    let s = (t * 30.0).round() as usize % 4;
    [s, (s + 1) % 4, (s + 2) % 4, (s + 3) % 4]
}

/// Rotate a direction by `turn` radians.
pub fn rotate(d: [f64; 2], turn: f64) -> [f64; 2] {
    let (s, c) = turn.sin_cos();
    [d[0] * c - d[1] * s, d[0] * s + d[1] * c]
}

/// A drive running toward `to` (stopping inside `stop`).
pub fn run_to(from: [f64; 3], to: [f64; 3], stop: f64) -> Drive {
    let d = hdist(from, to);
    match toward(from, to) {
        Some(dir) if d > stop => Drive { dir: Some(dir), mag: if d > 220.0 { 1.0 } else { (d / 220.0).max(0.45) }, ..Default::default() },
        _ => Drive::default(),
    }
}

// -- the session --------------------------------------------------------------------------------

/// Seconds a bot must fail to make headway before it jumps to get unstuck.
const STUCK_SECS: f32 = 0.7;

/// A running mini-game with its players: people bring their own [`Drive`], bots fill in the rest. The headless path
/// ([`Session::step_kin`]) moves [`Kin`] bodies; the app reads physics bodies and calls [`Session::plan`] and
/// [`Session::advance`] itself.
pub struct Session {
    pub kind: Mini,
    pub game: Box<dyn MiniGame>,
    pub active: [bool; 4],
    pub human: [bool; 4],
    pub levels: [Level; 4],
    pub steps: u32,
    pub field: Arc<Field>,
    pub kin: Kin,
    kin_blocks: u32,
    /// The physics side: the collision the bodies ran on before any block was added, and the blocks it has taken in.
    pub base_world: Option<Arc<jumpman_sim::collision::CollisionWorld>>,
    pub blocks_applied: u32,
    stuck: [(f32, [f64; 3]); 4],
    rng: Rng,
}

impl Session {
    pub fn new(kind: Mini, seed: u64, active: [bool; 4], human: [bool; 4], levels: [Level; 4], field: Arc<Field>) -> Self {
        let game = kind.make(seed, active, field.clone());
        let kin = Kin::new(field.clone(), std::array::from_fn(|p| game.start(p)));
        let stuck = std::array::from_fn(|p| (0.0, game.start(p)));
        Session { kind, game, active, human, levels, steps: 0, field, kin, kin_blocks: 0, base_world: None, blocks_applied: 0, stuck, rng: Rng::new(seed ^ 0x5eed) }
    }

    /// Every seat's drive: people's from `human_in`, bots' from the game's policy (with a jump when they are stuck),
    /// scaled by the game's speed factor; nothing for inactive or knocked-out seats.
    pub fn plan(&mut self, bodies: &[Body; 4], human_in: &[Drive; 4]) -> [Drive; 4] {
        let mut out = [Drive::default(); 4];
        for p in 0..4 {
            if !self.active[p] || self.game.out(p) {
                continue;
            }
            let mut d = if self.human[p] { human_in[p] } else { self.game.bot(p, self.levels[p], bodies) };
            if !self.human[p] {
                d.dir = d.dir.map(|v| steer_around(&self.field.solids, bodies[p].pos, v));
                let (t, at) = &mut self.stuck[p];
                if d.dir.is_some() && d.mag > 0.5 {
                    if hdist(*at, bodies[p].pos) > 60.0 {
                        *t = 0.0;
                        *at = bodies[p].pos;
                    } else {
                        *t += DT;
                        if *t > STUCK_SECS {
                            *t = 0.0;
                            d.jump = true;
                            d.hold = true;
                            let turn = if self.rng.chance(0.5) { 0.7 } else { -0.7 };
                            d.dir = d.dir.map(|v| rotate(v, turn));
                        }
                    }
                } else {
                    *t = 0.0;
                    *at = bodies[p].pos;
                }
            }
            d.mag *= self.game.speed(p);
            if let View::Side(lane) = self.game.view() {
                d = lane.press(d);
            }
            out[p] = d;
        }
        out
    }

    /// One rules step with these bodies and drives; returns the game's requests.
    pub fn advance(&mut self, bodies: &[Body; 4], drives: &[Drive; 4]) -> Vec<MiniEv> {
        self.game.step(DT, bodies, drives);
        self.steps += 1;
        self.game.events()
    }

    /// One whole headless step on the kinematic bodies (tests, the board's autoplay).
    pub fn step_kin(&mut self, human_in: &[Drive; 4]) {
        if self.kin_blocks != self.game.blocks_rev() {
            self.kin_blocks = self.game.blocks_rev();
            self.kin.blocks = self.game.blocks().to_vec();
        }
        let bodies = self.kin.bodies();
        let drives = self.plan(&bodies, human_in);
        self.kin.step(&drives);
        if let View::Side(lane) = self.game.view() {
            for b in &mut self.kin.b {
                b.pos = lane.snap(b.pos);
            }
            // Snapping undoes a sideways push apart, so on a lane bodies part along it instead.
            for _ in 0..3 {
                for x in 0..4 {
                    for y in x + 1..4 {
                        let (px, py) = (self.kin.b[x].pos, self.kin.b[y].pos);
                        if (px[1] - py[1]).abs() >= 100.0 {
                            continue;
                        }
                        let (sx, sy) = (lane.along(px), lane.along(py));
                        let gap = (sy - sx).abs();
                        if gap >= 2.0 * BODY_R {
                            continue;
                        }
                        let sign = if sy > sx || (sy == sx && y > x) { 1.0 } else { -1.0 };
                        let push = (2.0 * BODY_R - gap) / 2.0 + 0.5;
                        self.kin.b[x].pos = lane.at(sx - sign * push, px[1]);
                        self.kin.b[y].pos = lane.at(sy + sign * push, py[1]);
                    }
                }
            }
        }
        let bodies = self.kin.bodies();
        for ev in self.advance(&bodies, &drives) {
            self.kin.apply(&ev);
        }
    }

    pub fn done(&self) -> bool {
        self.game.done()
    }

    pub fn ranks(&self) -> [u8; 4] {
        ranks(&self.game.scores(), &self.active)
    }
}

/// Play a game to the end with bots in every active seat on the kinematic bodies (tests, balance runs, the board's
/// headless mode).
pub fn run_bots(kind: Mini, seed: u64, active: [bool; 4], levels: [Level; 4], field: &Arc<Field>) -> ([f32; 4], f32) {
    let mut s = Session::new(kind, seed, active, [false; 4], levels, field.clone());
    let none = [Drive::default(); 4];
    // Every game lasts well under a minute; the cap guards against a stuck core.
    while !s.done() && s.steps < 30 * 90 {
        s.step_kin(&none);
    }
    assert!(s.done(), "{:?} did not terminate", kind);
    (s.game.scores(), s.steps as f32 * DT)
}

#[cfg(test)]
mod tests;
