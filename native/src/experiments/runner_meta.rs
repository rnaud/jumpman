//! Endless Run's scoring and goals, pure and unit-tested: the coin chain (coins in a row build a score multiplier that a
//! knock resets), the run's score, and the missions (three goals at a time, saved; finish all three to get the next set).
use serde_json::{json, Value};

/// Coins for each step of the multiplier, and its top.
pub const CHAIN_STEP: u32 = 10;
pub const MAX_MULT: u32 = 5;
/// Points per coin before the multiplier.
pub const COIN_POINTS: u32 = 5;

/// Coins in a row since the last knock: every [`CHAIN_STEP`] raises the multiplier by one, up to [`MAX_MULT`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CoinChain {
    pub streak: u32,
    /// Coin points banked this run (each coin is worth `COIN_POINTS * multiplier` when taken).
    pub points: u32,
    pub best_mult: u32,
}

impl CoinChain {
    pub fn mult(&self) -> u32 {
        (1 + self.streak / CHAIN_STEP).min(MAX_MULT)
    }
    /// Progress towards the next step (1 at the top).
    pub fn frac(&self) -> f32 {
        if self.mult() >= MAX_MULT {
            1.0
        } else {
            (self.streak % CHAIN_STEP) as f32 / CHAIN_STEP as f32
        }
    }
    /// Take a coin; true when the multiplier went up.
    pub fn collect(&mut self) -> bool {
        let before = self.mult();
        self.points += COIN_POINTS * before;
        self.streak += 1;
        self.best_mult = self.best_mult.max(self.mult());
        self.mult() > before
    }
    /// A knock (boulder, stumble at a hurdle): the chain breaks. True when there was a multiplier to lose.
    pub fn hit(&mut self) -> bool {
        let lost = self.mult() > 1;
        self.streak = 0;
        lost
    }
}

/// The run's score: whole metres plus the coin points.
pub fn run_score(metres: f64, chain: &CoinChain) -> u32 {
    metres.max(0.0).floor() as u32 + chain.points
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionKind {
    /// Run this far in one go.
    Distance,
    /// Collect this many coins in one run.
    Coins,
    /// Run this far without a knock (from the start or the last knock).
    Clean,
    /// Reach this multiplier.
    Mult,
    /// Score this much.
    Score,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mission {
    pub kind: MissionKind,
    pub target: u32,
}

impl Mission {
    pub fn text(&self) -> String {
        match self.kind {
            MissionKind::Distance => format!("Run {} m", self.target),
            MissionKind::Coins => format!("Collect {} coins in one run", self.target),
            MissionKind::Clean => format!("Run {} m without a knock", self.target),
            MissionKind::Mult => format!("Reach a x{} coin multiplier", self.target),
            MissionKind::Score => format!("Score {} points", self.target),
        }
    }
    /// Whether a run with these numbers meets it.
    pub fn met(&self, p: &RunProgress) -> bool {
        let v = match self.kind {
            MissionKind::Distance => p.metres as u32,
            MissionKind::Coins => p.coins,
            MissionKind::Clean => p.clean_metres as u32,
            MissionKind::Mult => p.best_mult,
            MissionKind::Score => p.score,
        };
        v >= self.target
    }
}

/// What a run has done so far (for the missions).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RunProgress {
    pub metres: f64,
    pub coins: u32,
    /// The longest stretch without a knock.
    pub clean_metres: f64,
    pub best_mult: u32,
    pub score: u32,
}

/// The three missions of set `level` (0-based): each set mixes three kinds and asks a little more than the last.
pub fn missions_for(level: u32) -> [Mission; 3] {
    use MissionKind::*;
    let l = level.min(30);
    let kinds: [[MissionKind; 3]; 4] = [[Distance, Coins, Clean], [Mult, Distance, Score], [Coins, Clean, Mult], [Score, Distance, Coins]];
    let set = kinds[(l % 4) as usize];
    set.map(|kind| {
        let target = match kind {
            Distance => 300 + 250 * l,
            Coins => 25 + 15 * l,
            Clean => 200 + 150 * l,
            Mult => (2 + l / 2).min(MAX_MULT),
            Score => 600 + 450 * l,
        };
        Mission { kind, target }
    })
}

/// The saved mission state: the set being worked on and which of its three are done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MissionBook {
    pub level: u32,
    pub done: [bool; 3],
}

impl MissionBook {
    pub fn missions(&self) -> [Mission; 3] {
        missions_for(self.level)
    }
    /// Mark the missions this run meets; returns the indices newly done.
    pub fn check(&mut self, p: &RunProgress) -> Vec<usize> {
        let mut new = vec![];
        for (i, m) in self.missions().iter().enumerate() {
            if !self.done[i] && m.met(p) {
                self.done[i] = true;
                new.push(i);
            }
        }
        new
    }
    /// After a run: with all three done, move on to the next set. True when it did.
    pub fn advance(&mut self) -> bool {
        if self.done.iter().all(|d| *d) {
            self.level += 1;
            self.done = [false; 3];
            true
        } else {
            false
        }
    }
    pub fn to_json(&self) -> Value {
        json!({ "level": self.level, "done": self.done })
    }
    pub fn from_json(v: Option<&Value>) -> Self {
        let Some(v) = v else { return Self::default() };
        let mut done = [false; 3];
        if let Some(a) = v.get("done").and_then(|d| d.as_array()) {
            for (i, d) in a.iter().take(3).enumerate() {
                done[i] = d.as_bool().unwrap_or(false);
            }
        }
        Self { level: v.get("level").and_then(|l| l.as_u64()).unwrap_or(0) as u32, done }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coins_in_a_row_build_the_multiplier_and_a_knock_resets_it() {
        let mut c = CoinChain::default();
        assert_eq!(c.mult(), 1);
        let mut ups = 0;
        for _ in 0..CHAIN_STEP {
            ups += c.collect() as u32;
        }
        assert_eq!((c.mult(), ups), (2, 1), "ten coins: x2");
        assert_eq!(c.points, COIN_POINTS * CHAIN_STEP, "the first ten at x1");
        c.collect();
        assert_eq!(c.points, COIN_POINTS * CHAIN_STEP + COIN_POINTS * 2, "the eleventh at x2");
        for _ in 0..100 {
            c.collect();
        }
        assert_eq!((c.mult(), c.frac()), (MAX_MULT, 1.0), "capped");
        let banked = c.points;
        assert!(c.hit(), "a knock loses the multiplier");
        assert_eq!((c.mult(), c.streak, c.points, c.best_mult), (1, 0, banked, MAX_MULT), "points and the best stay");
        assert!(!c.hit(), "nothing to lose at x1");
        assert_eq!(run_score(412.9, &c), 412 + banked);
    }

    #[test]
    fn missions_are_met_saved_and_replaced_by_a_harder_set() {
        let mut book = MissionBook::default();
        let set = book.missions();
        assert_eq!(set.map(|m| m.kind), [MissionKind::Distance, MissionKind::Coins, MissionKind::Clean]);
        let run = RunProgress { metres: 350.0, coins: 10, clean_metres: 120.0, best_mult: 1, score: 400 };
        assert_eq!(book.check(&run), vec![0], "the distance only");
        assert!(book.check(&run).is_empty(), "nothing twice");
        assert!(!book.advance(), "two to go");
        let saved = MissionBook::from_json(Some(&book.to_json()));
        assert_eq!(saved, book, "round trip");
        let good = RunProgress { metres: 900.0, coins: 60, clean_metres: 500.0, best_mult: 3, score: 1500 };
        assert_eq!(book.check(&good), vec![1, 2]);
        assert!(book.advance());
        assert_eq!((book.level, book.done), (1, [false; 3]));
        // Every later set asks at least as much of each kind as an earlier one.
        for l in 0..20 {
            for m in missions_for(l) {
                for later in (l + 1..24).flat_map(missions_for).filter(|x| x.kind == m.kind) {
                    assert!(later.target >= m.target, "{m:?} then {later:?}");
                }
            }
        }
        assert!(missions_for(40).iter().all(|m| m.kind != MissionKind::Mult || m.target <= MAX_MULT), "reachable");
        assert_eq!(MissionBook::from_json(None), MissionBook::default());
    }
}
