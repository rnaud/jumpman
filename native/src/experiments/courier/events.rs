//! Optional opportunities in Breezeport. One cycle is 90 seconds. Each 30 s
//! block has an 8 s lead-in followed by 22 s of play. A new run restarts it.
use super::*;
use cc::StreetEvent;

#[derive(Default)]
pub(super) struct Street {
    ticks: u32,
    done: bool,
    gates: usize,
    reverse: bool,
    alongside: u32,
    hit: u32,
}

impl Street {
    fn next(&self) -> StreetEvent {
        [
            StreetEvent::Works,
            StreetEvent::Parade,
            StreetEvent::Express,
        ][(self.ticks / 900 % 3) as usize]
    }
    pub fn active(&self) -> Option<StreetEvent> {
        (!self.done && self.ticks % 900 >= 240).then(|| self.next())
    }
    pub fn message(&self) -> String {
        if self.ticks == 0 || self.done {
            return String::new();
        }
        let left = 30 - self.ticks % 900 / 30;
        let what = match self.next() {
            StreetEvent::Works => "CONES",
            StreetEvent::Parade => "PARADE",
            StreetEvent::Express => "SUMMIT LINK",
        };
        if self.active().is_none() {
            return format!("{what} IN {}s", left - 22);
        }
        match self.next() {
            StreetEvent::Works => format!("SLALOM  {}/3   {left}s", self.gates),
            StreetEvent::Parade => {
                format!("PACE A BUS  {:.1}/2s  {left}s", self.alongside as f64 / HZ)
            }
            StreetEvent::Express => format!("HOP TO SUMMIT   {left}s"),
        }
    }
    pub fn markers(&self, t: &Traffic) -> Vec<[f64; 2]> {
        match self.active() {
            Some(StreetEvent::Works) => cc::SLALOM.to_vec(),
            Some(StreetEvent::Parade) => t
                .cars
                .iter()
                .filter(|c| c.bus())
                .map(|c| [c.pose.pos[0], c.pose.pos[2]])
                .collect(),
            Some(StreetEvent::Express) => vec![cc::LINK],
            None => vec![],
        }
    }
    fn advance(&mut self) {
        self.ticks += 1;
        if self.ticks % 900 == 0 {
            *self = Self {
                ticks: self.ticks,
                ..default()
            };
        }
        self.hit = self.hit.saturating_sub(1);
    }
    // Drive through all three pairs from either end. Touching a cone resets progress.
    fn slalom(&mut self, [x, y, z]: V3) -> bool {
        if y.abs() > 160. || self.hit > 0 || self.done {
            return false;
        }
        for (i, [u, v]) in cc::SLALOM.into_iter().enumerate() {
            if (v - z).abs() > 88. {
                continue;
            }
            let d = (x - u).abs();
            if (150.0..=310.).contains(&d) {
                self.gates = 0;
                self.hit = 24;
                break;
            }
            if d < 150. {
                if self.gates == 0 {
                    self.reverse = i == 2;
                }
                if i == if self.reverse {
                    2 - self.gates
                } else {
                    self.gates
                } {
                    self.gates += 1;
                    return true;
                }
            }
        }
        false
    }
}

impl KartCourierExperiment {
    pub(super) fn street_tick(&mut self, host: &mut Host, hop: bool) {
        let s = &mut self.street;
        s.advance();
        let Some(event) = s.active() else { return };
        let [x, y, z] = self.kart;
        let win = match event {
            StreetEvent::Works => {
                if s.slalom(self.kart) {
                    host.shell.cues.push(SfxCue::RedCoin(s.gates as u32));
                } else if s.hit == 24 {
                    self.run.combo = default();
                    host.shell.cues.push(SfxCue::Effect {
                        kind: "bonk",
                        pos: Some(self.kart),
                    });
                    host.courier
                        .banner("CONE HIT", "Try again from either end", RED);
                }
                s.gates == 3
            }
            StreetEvent::Parade => {
                let pacing = self.traffic.as_ref().is_some_and(|t| {
                    t.cars.iter().filter(|c| c.bus()).any(|c| {
                        let q = c.pose.pos;
                        let (sin, cos) = c.pose.yaw.sin_cos();
                        let side = ((x - q[0]) * cos - (z - q[2]) * sin).abs();
                        let along = (x - q[0]) * sin + (z - q[2]) * cos;
                        (q[1] - y).abs() < 150.
                            && along.abs() < 600.
                            && (240.0..=800.).contains(&side)
                            && self.speed > 4.
                            && c.speed > 50.
                            && (self.yaw - c.pose.yaw).cos() > 0.65
                    })
                });
                s.alongside = if pacing {
                    s.alongside + 1
                } else {
                    s.alongside.saturating_sub(2)
                };
                s.alongside >= 60
            }
            StreetEvent::Express => {
                hop && (x - cc::LINK[0]).hypot(z - cc::LINK[1]) < 330. && y.abs() < 190.
            }
        };
        if !win {
            return;
        }
        s.done = true;
        if event == StreetEvent::Express {
            let [x, z] = cc::LINK_EXIT;
            self.respawn(host, [x, cc::city().road_y(x, z) + 10., z], 16384.);
            self.bearing = None;
            host.particles.burst(
                self.kart,
                BurstOptions {
                    color: 0x55ffef,
                    count: 22,
                    speed: 310.,
                    life: 0.7,
                    gravity: 180.,
                    size: 19.,
                    upward: 230.,
                    spread: 1.,
                },
            );
        }
        let label = match event {
            StreetEvent::Works => "CLEAN SLALOM",
            StreetEvent::Parade => "PARADE PARTY",
            StreetEvent::Express => "SUMMIT EXPRESS",
        };
        let reward = if self.drive == Drive::Shift {
            self.run.score += 35;
            "+35 STREET BONUS"
        } else {
            "EVENT COMPLETE"
        };
        host.courier.banner(label, reward, [0.3, 1., 0.92]);
        host.shell.cues.push(SfxCue::Effect {
            kind: "coin",
            pos: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn event_boundaries_and_single_reward() {
        let mut s = Street::default();
        for event in [
            StreetEvent::Works,
            StreetEvent::Parade,
            StreetEvent::Express,
        ] {
            for _ in 0..239 {
                s.advance();
                assert_eq!(s.active(), None);
            }
            s.advance();
            assert_eq!(s.active(), Some(event));
            for _ in 0..659 {
                s.advance();
                assert_eq!(s.active(), Some(event));
            }
            s.done = true;
            assert_eq!(s.active(), None);
            s.advance();
            assert!(!s.done);
            assert_eq!(s.active(), None);
        }
    }
    #[test]
    fn slalom_requires_order_and_allows_both_directions() {
        for order in [[0, 1, 2], [2, 1, 0]] {
            let mut s = Street::default();
            for i in order {
                let [x, z] = cc::SLALOM[i];
                assert!(s.slalom([x, 0., z]));
            }
            assert_eq!(s.gates, 3);
        }
        let mut s = Street::default();
        let [x, z] = cc::SLALOM[0];
        assert!(s.slalom([x, 0., z]));
        assert!(!s.slalom([x + 230., 0., z]));
        assert_eq!(s.gates, 0);
    }
}
