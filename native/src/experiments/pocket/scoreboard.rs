use super::*;
impl Run {
    pub(super) fn hud(&self, f: &mut Fb, fx: &Fx, deck: Rgba) {
        let r = &self.race;
        let m = r.m;
        let me = &r.riders[0];
        if self.phase == Phase::Choose {
            rect(f, 0, 0, 640, 149, with_alpha(INK, 168));
            label(f, 320, 10, "AVALANCHE", 3, PAPER);
            for (j, name) in MODE_NAMES.iter().enumerate() {
                let active = MODES[j] == r.mode;
                button(f, tab(j), name, if active { GOLD } else { PAPER });
                if active {
                    rect(f, tab(j).x + 7, 80, 90, 3, GOLD);
                }
            }
            button(f, LEFT, "<", ICE);
            button(f, RIGHT, ">", ICE);
            label(f, 320, 96, if r.mode == Mode::Cup { CUP_NAMES[self.cup] } else { NAMES[m] }, 3, GOLD);
            let goal = match r.mode {
                Mode::Race => format!("{}M   /   FINISH FIRST", LENGTH[m]),
                Mode::Trial => format!("BEAT  {} S", PAR[m]),
                Mode::Knockout => "LAST PLACE OUT AT EACH CUT".into(),
                Mode::Style => format!("SCORE  {}  STYLE", TARGET[m]),
                Mode::Cup => if self.cup == 0 { "ICE   /   FOREST   /   LAVA" } else { "LAVA   /   GHOST   /   SKY" }.into(),
            };
            label(f, 320, 125, &goal, 2, PAPER);
            button(f, BOARD, &format!("< {} >", BOARDS[self.board]), deck);
            label(f, 116, 210, ["FAST TURNS", "FAST / SLIPPERY", "LONG AIR", "STABLE LANDINGS"][self.board], 1, PAPER);
            label(
                f,
                116,
                225,
                ["", "FINISH 1 PEAK FOR JET", "FINISH 2 FOR CLOUD", "WIN A CUP OR DO 3 TASKS", "ALL BOARDS OPEN"]
                    [self.records.unlocked()],
                1,
                GOLD,
            );
            panel(f, R::new(436, 156, 171, 83), ICE);
            if r.mode == Mode::Cup {
                label(f, 521, 166, "3 RACES", 2, GOLD);
                label(f, 521, 191, "9 / 6 / 3 / 0 POINTS", 1, PAPER);
                label(f, 521, 215, if self.records.cups & (1 << self.cup) > 0 { "CUP WON" } else { "MOST POINTS WINS" }, 1, ICE);
            } else {
                label(f, 521, 167, if self.records.quests & (1 << m) > 0 { "TASK DONE" } else { "CHALLENGE" }, 2, GOLD);
                label(f, 521, 190, TASKS[m], 1, PAPER);
                let best = if r.mode == Mode::Style {
                    format!("BEST   {}", self.records.style[m])
                } else if self.records.best[m] > 0. {
                    format!("BEST   {:.2} S", self.records.best[m])
                } else {
                    format!("{}M", LENGTH[m])
                };
                label(f, 521, 209, &best, 1, ICE);
                if self.records.wins[m] & (1 << r.mode as usize) > 0 {
                    label(f, 521, 224, "GOLD", 1, GOLD);
                }
            }
            rect(f, 0, 251, 640, 69, with_alpha(INK, 217));
            label(f, 320, 261, &format!("{}   /   HOLD A SIDE TO START", TALENT[hero(fx.hero)]), 2, GOLD);
            hint(f, "HOLD BOTH TO TUCK   /   RELEASE TO JUMP");
            return;
        }
        if self.phase == Phase::Podium {
            panel(f, R::new(121, 37, 398, 242), GOLD);
            label(f, 320, 54, CUP_NAMES[self.cup], 3, GOLD);
            label(f, 320, 87, &format!("LEG {}   /   {}", self.leg + 1, NAMES[m]), 2, ICE);
            let mut order = r.standings();
            order.sort_by_key(|&i| std::cmp::Reverse(self.scores[i]));
            for (j, &i) in order.iter().enumerate() {
                label(
                    f,
                    320,
                    119 + j as i32 * 25,
                    &format!("{}   {:<8}  {:>2} PTS", j + 1, RIDERS[i], self.scores[i]),
                    2,
                    if i == 0 { GOLD } else { PAPER },
                );
            }
            label(f, 320, 226, self.notice, 1, ICE);
            label(f, 320, 248, &format!("NEXT  /  {}", NAMES[CUPS[self.cup][self.leg + 1]]), 2, GOLD);
            hint(f, "TAP TO CONTINUE");
            return;
        }
        if m == 0 {
            let storm = me.z % 300. > 179.;
            for j in 0..if storm { 82 } else { 22 } {
                let x = (j as f32 * 97. + fx.time * if storm { 185. } else { 26. }) % 640.;
                let y = (j as f32 * 37. + fx.time * (83. + (j % 4) as f32 * 17.)) % 320.;
                f.line((x, y), (x + if storm { 3. } else { 1. }, y + 2.), PAPER);
            }
        }
        if r.gap < 28. {
            for j in 0..28 {
                f.disc(j as f32 * 25., 287. + r.gap * 1.2 + (fx.time * 9. + j as f32).sin() * 7., 23., rgb(0x9ac5f5));
            }
        }
        bar(f, NAMES[m], fx.score, 0);
        label(f, 522, 10, &format!("{}M", (LENGTH[m] - me.z).max(0.) as u32), 2, ICE);
        rect(f, 0, 32, (640. * me.z / LENGTH[m]) as i32, 4, GOLD);
        if r.mode == Mode::Knockout {
            for v in &CUTS[r.cut..] {
                rect(f, (*v * 640.) as i32, 32, 4, 10, ROSE);
            }
        }
        rect(f, 0, 281, 640, 39, with_alpha(INK, 216));
        let field = match r.mode {
            Mode::Trial => format!("PAR {}S", PAR[m]),
            Mode::Style => format!("GOAL {}", TARGET[m]),
            Mode::Cup => format!("R{}  {}/4", self.leg + 1, r.rank(0)),
            _ => format!("{} / {}", r.rank(0), 4 - r.cut),
        };
        label(f, 108, 293, &field, 2, GOLD);
        label(f, 320, 293, &format!("SNOW  {}M", r.gap.max(0.) as i32), 2, if r.gap < 24. { ROSE } else { PAPER });
        label(f, 508, 293, &format!("{:.1} S", r.time), 2, ICE);
        if self.phase == Phase::Finish {
            label(
                f,
                320,
                73,
                if r.caught {
                    "CAUGHT!"
                } else if me.out {
                    "ELIMINATED"
                } else if r.won() {
                    "GOLD!"
                } else {
                    "FINISH"
                },
                4,
                GOLD,
            );
            if r.won() {
                for n in 0..60 {
                    let y = ((n * 41) as f32 + fx.time * 133.) % 270.;
                    rect(f, n * 107 % 640, y as i32 + 36, 3, 6, [GOLD, ROSE, ICE][n as usize % 3]);
                }
            }
            return;
        }
        let impending = r
            .features
            .iter()
            .find(|a| a.jump() && (0.0..me.speed * 1.28).contains(&(a.z - me.z)) && (a.x == 0. || a.x * me.x > 0.));
        let remaining = impending.map_or(100., |p| (p.z - me.z) / me.speed.max(1.));
        let prompt = if me.stun > 0. {
            "WIPEOUT"
        } else if me.air > 0. {
            if (me.spin.abs() - me.spin.abs().round()).abs() < 0.21 && me.spin.abs() > 0.5 {
                "LET GO TO BALANCE"
            } else {
                "HOLD SIDE TO SPIN"
            }
        } else if remaining < 0.57 && me.tuck > 0.08 {
            "RELEASE NOW"
        } else if impending.is_some() {
            if me.tuck > 0.08 {
                "HOLD TUCK"
            } else {
                "TUCK BOTH   /   JUMP"
            }
        } else if (78.0..111.).contains(&(me.z % 300.)) {
            if express(me.z, m) < 0. {
                "LEFT CUT  /  RIGHT RAIL"
            } else {
                "LEFT RAIL  /  RIGHT CUT"
            }
        } else if r.time < self.until {
            self.notice
        } else if me.tuck > 0.08 && r.time > 2.4 {
            "RELEASE TO JUMP"
        } else if r.time < 2.4 {
            ["AIM FOR THE FLAGS", "DODGE THE VENTS", "GRIND THE ROOTS", "DODGE THE GHOSTS", "AIM FOR THE RAMPS"][m]
        } else {
            ""
        };
        if !prompt.is_empty() {
            label(f, 320, 54, prompt, 2, if remaining < 0.57 { ICE } else { GOLD });
        }
        if me.air > 0. {
            let turns = me.spin.abs();
            let ready = turns >= 0.5 && (turns - turns.round()).abs() <= Style::new(self.board, hero(fx.hero)).grace;
            rect(f, 234, 250, 172, 16, INK);
            for j in 1..=2 {
                rect(f, 229 + j * 76, 253, 21, 10, ICE);
            }
            rect(f, 237 + (turns.min(2.15) * 76.) as i32, 251, 5, 14, if ready { GOLD } else { ROSE });
        } else if me.combo >= 2 {
            label(f, 74, 54, &format!("X{}", me.combo), 2, ICE);
        }
        if r.mode == Mode::Knockout && r.cut < 3 {
            let leader = r.riders.iter().map(|p| p.z).fold(0., f32::max);
            label(
                f,
                320,
                81,
                &format!("CUT  {}M", (LENGTH[m] * CUTS[r.cut] - leader) as u32),
                2,
                if r.rank(0) == 4 - r.cut { ROSE } else { PAPER },
            );
        }
        label(f, 91, 257, &format!("{} KM/H", (me.speed * 3.6) as u32), 1, PAPER);
        label(
            f,
            541,
            257,
            &format!("{}   {}/{}", ["RAILS", "RIVERS", "ROOTS", "CUTS", "SPINS"][m], me.task(m), GOALS[m]),
            1,
            if me.task(m) >= GOALS[m] { GOLD } else { PAPER },
        );
    }
}
