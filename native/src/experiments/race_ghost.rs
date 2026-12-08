//! Summit Race's best-run ghost and medals, pure and unit-tested. The ghost is the player's body sampled every 30 Hz
//! race tick (position, facing, action and its timers, speeds: enough for a crowd Mario to replay the pose), saved per
//! rival class with the best time, and replayed from the start light. Medals: gold, silver and bronze for the podium
//! places, the best one kept per class.
use serde_json::{json, Value};

/// One tick: x, y, z, yaw, action, arg, state, timer, forward speed, vertical speed.
pub type GhostFrame = [f64; 10];

/// The longest run kept (four minutes: a stuck or idle race is not worth storing).
pub const MAX_FRAMES: usize = 30 * 240;

pub fn frame_of(m: &jumpman_sim::mario_runtime::MarioRuntime) -> GhostFrame {
    [m.pos[0].round(), m.pos[1].round(), m.pos[2].round(), m.face_angle[1], m.action as f64, m.action_arg, m.action_state, m.action_timer, m.forward_vel.round(), m.vel[1].round()]
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RaceGhost {
    pub frames: Vec<GhostFrame>,
}

impl RaceGhost {
    /// Record the next tick (ignored past [`MAX_FRAMES`]).
    pub fn record(&mut self, f: GhostFrame) {
        if self.frames.len() < MAX_FRAMES {
            self.frames.push(f);
        }
    }
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
    /// The frame at race tick `tick` (the ghost waits on the summit after its last one). `None` without frames.
    pub fn at(&self, tick: usize) -> Option<&GhostFrame> {
        self.frames.get(tick.min(self.frames.len().saturating_sub(1)))
    }
    /// The position at a fractional tick, interpolated between the two ticks around it.
    pub fn pos_at(&self, t: f64) -> Option<[f64; 3]> {
        let a = self.at(t.max(0.0).floor() as usize)?;
        let b = self.at(t.max(0.0).floor() as usize + 1)?;
        let k = (t - t.floor()).clamp(0.0, 1.0);
        Some([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k])
    }
    /// Whether the ghost has finished by `tick`.
    pub fn done_by(&self, tick: usize) -> bool {
        !self.frames.is_empty() && tick + 1 >= self.frames.len()
    }
    pub fn to_json(&self) -> Value {
        json!(self.frames)
    }
    pub fn from_json(v: Option<&Value>) -> Self {
        let frames = v
            .and_then(|v| v.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| {
                        let a = r.as_array()?;
                        let mut f = [0.0; 10];
                        for (i, x) in a.iter().take(10).enumerate() {
                            f[i] = x.as_f64()?;
                        }
                        Some(f)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self { frames }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Medal {
    Gold,
    Silver,
    Bronze,
}

impl Medal {
    pub fn name(self) -> &'static str {
        match self {
            Self::Gold => "GOLD",
            Self::Silver => "SILVER",
            Self::Bronze => "BRONZE",
        }
    }
    pub fn color(self) -> u32 {
        match self {
            Self::Gold => 0xf2b705,
            Self::Silver => 0x9aa6bd,
            Self::Bronze => 0xc0783a,
        }
    }
}

/// The medal for a 1-based finishing place (0 = did not finish).
pub fn medal_for(place: u8) -> Option<Medal> {
    match place {
        1 => Some(Medal::Gold),
        2 => Some(Medal::Silver),
        3 => Some(Medal::Bronze),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(x: f64) -> GhostFrame {
        let mut a = [0.0; 10];
        a[0] = x;
        a[1] = 2.0 * x;
        a
    }

    #[test]
    fn a_ghost_records_one_frame_a_tick_and_plays_back_by_race_tick() {
        let mut g = RaceGhost::default();
        assert!(g.at(0).is_none() && g.pos_at(3.0).is_none());
        for t in 0..90 {
            g.record(f(t as f64 * 10.0));
        }
        assert_eq!(g.frames.len(), 90, "three seconds at 30 Hz");
        assert_eq!(g.at(30).unwrap()[0], 300.0, "race tick 30 is one second in");
        assert_eq!(g.pos_at(30.5).unwrap(), [305.0, 610.0, 0.0], "between ticks it interpolates");
        assert_eq!(g.at(500).unwrap()[0], 890.0, "after its finish it waits on the last frame");
        assert!(!g.done_by(50) && g.done_by(89));
        let back = RaceGhost::from_json(Some(&g.to_json()));
        assert_eq!(back, g, "saved and loaded unchanged");
        assert!(RaceGhost::from_json(None).is_empty());
        let mut long = RaceGhost::default();
        for _ in 0..MAX_FRAMES + 50 {
            long.record(f(1.0));
        }
        assert_eq!(long.frames.len(), MAX_FRAMES, "bounded");
    }

    #[test]
    fn the_podium_earns_medals() {
        assert_eq!(medal_for(1), Some(Medal::Gold));
        assert_eq!(medal_for(2), Some(Medal::Silver));
        assert_eq!(medal_for(3), Some(Medal::Bronze));
        assert_eq!(medal_for(4), None);
        assert_eq!(medal_for(0), None);
        assert!(Medal::Gold < Medal::Bronze, "better sorts first");
    }
}
