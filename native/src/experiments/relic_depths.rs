//! Optional urn puzzle, pressure plates and the two gate guardians.
use super::*;

pub fn guardian(floor: u32) -> bool {
    matches!(floor, 2 | 4)
}

pub fn boss_name(floor: u32) -> &'static str {
    match floor {
        2 => "ROOT WARDEN",
        4 => "PRISM EYE",
        _ => "BOMB KING",
    }
}
pub fn theme_name(floor: u32) -> &'static str {
    match floor {
        1 => "MOSS GALLERY",
        2 => "TWISTED ROOTS",
        3 => "EMBER HALLS",
        4 => "PRISM COURT",
        _ => "ASHEN THRONE",
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Seal {
    #[default]
    Start,
    First,
    Solved,
}

#[derive(Default)]
pub struct Secrets {
    pub urns: [Option<[f32; 2]>; 2],
    pub seal: Seal,
    pub in_vault: bool,
    pub plates: Vec<([f32; 2], u16)>,
}
impl Secrets {
    pub fn for_floor(d: &Dungeon, floor: u32, seed: u64) -> Self {
        let mut s = Self::default();
        let start = d.rooms[d.start].center();
        if floor < FLOORS {
            // Two open spots in sight of the entrance. Never hide a pot behind a corner.
            let first = ((seed ^ floor as u64) % 2) as usize;
            let mut best = 0.;
            let mut candidates = Vec::new();
            for i in 0..24 {
                let (x, z) = (i as f32 * std::f32::consts::TAU / 24.).sin_cos();
                for radius in [460., 320., 210.] {
                    let p = [start[0] + x * radius, start[1] + z * radius];
                    if (1..=6).any(|j| {
                        let q = [
                            start[0] + x * radius * j as f32 / 6.,
                            start[1] + z * radius * j as f32 / 6.,
                        ];
                        !d.circle_free(q, 70.)
                            || d.room_at(q) != Some(d.start)
                            || (d.height_at(q) - d.height_at(start)).abs() > 160.
                    }) {
                        continue;
                    }
                    for &other in &candidates {
                        let separation = dist(p, other);
                        if separation > best + 0.1 && separation > 300. {
                            best = separation;
                            s.urns[first] = Some(other);
                            s.urns[1 - first] = Some(p);
                        }
                    }
                    candidates.push(p);
                    break;
                }
            }
        }
        // Mark the approach to a coffer, then combat rooms on deeper floors.
        for r in &d.rooms {
            if r.kind != RoomKind::Treasure && !(floor >= 3 && r.kind == RoomKind::Combat) {
                continue;
            }
            let path = d.path(start, r.center());
            if let Some(&p) = path.iter().rev().find(|&&p| {
                dist(p, r.center()) >= 390.
                    && d.circle_free(p, 90.)
                    && d.room_at(p) == d.room_at(r.center())
            }) {
                s.plates.push((p, 0));
            }
        }
        s
    }
}

impl Relic {
    pub(super) fn break_urn(&mut self, p: [f32; 2], face: f32, half: f32, reach: f32) {
        let s = &mut self.secrets;
        if s.seal == Seal::Solved {
            return;
        }
        // Even a slam spanning both can strike only one seal at a time.
        let hit = s
            .urns
            .iter()
            .enumerate()
            .filter_map(|(i, q)| {
                if i == 0 && s.seal == Seal::First {
                    return None;
                }
                let q = (*q)?;
                let d = dist(p, q);
                let to = (q[0] - p[0]).atan2(q[1] - p[1]);
                (d <= reach + 62.
                    && (d < 95. || angle_diff(to, face).abs() <= half)
                    && (1..=5).all(|step| {
                        self.dungeon.walkable([
                            p[0] + (q[0] - p[0]) * step as f32 / 5.,
                            p[1] + (q[1] - p[1]) * step as f32 / 5.,
                        ])
                    }))
                .then_some((i, q, d))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let Some((i, q, _)) = hit else { return };
        s.seal = match (s.seal, i) {
            (Seal::Start, 0) => Seal::First,
            (Seal::First, 1) => Seal::Solved,
            _ => Seal::Start,
        };
        self.ev.urn = Some((q, s.seal));
        if s.seal != Seal::Start {
            self.drop_gold(q, 12 * self.floor);
        }
    }

    pub(super) fn check_traps(&mut self) {
        for i in 0..self.secrets.plates.len() {
            let (p, cd) = self.secrets.plates[i];
            if cd > 0 {
                self.secrets.plates[i].1 -= 1;
            } else if self.player.height <= 70. && dist(self.player.pos, p) < 140. {
                self.secrets.plates[i].1 = 135;
                self.add_hazard(p, 245., 30, 9. + 2. * self.floor as f32);
                self.ev.trap = true;
            }
        }
    }

    /// Warden sends a line of eruptions down a fixed heading. Prism Eye fires a spreading fan
    /// from a committed pose. Both leave a recovery window even when enraged.
    pub(super) fn guardian_attack(&mut self, i: usize, me: [f32; 2], dir: [f32; 2], d: f32) {
        let e = self.enemies[i];
        match e.state {
            EState::Chase => {
                if d > 360. {
                    self.step_enemy(i, dir, e.speed);
                }
                if e.cd > 0 || d > 1200. {
                    return;
                }
                let en = &mut self.enemies[i];
                en.dir = dir;
                en.state = EState::Windup;
                en.timer = 32;
                if self.floor == 2 {
                    for k in 0..(3 + e.phase) {
                        let off = (k as f32 - 1.) * 290.;
                        let p = [me[0] + dir[0] * off, me[1] + dir[1] * off];
                        if self.dungeon.walkable(p) {
                            self.add_hazard(p, 205., 32 + k as u16 * 5, e.dmg);
                        }
                    }
                }
            }
            EState::Windup => {
                self.enemies[i].timer = e.timer.saturating_sub(1);
                if e.timer > 1 {
                    return;
                }
                if self.floor == 4 {
                    let n = 2 + e.phase as i32;
                    let face = e.dir[0].atan2(e.dir[1]);
                    for k in -n..=n {
                        let (x, z) = (face + k as f32 * 0.34).sin_cos();
                        self.spawn_shot(
                            false,
                            e.pos,
                            [x * 19., z * 19.],
                            e.dmg,
                            48.,
                            70,
                            false,
                            false,
                        );
                    }
                }
                self.enemies[i].state = EState::Recover;
                self.enemies[i].timer = 32;
            }
            _ => {
                let en = &mut self.enemies[i];
                en.timer = en.timer.saturating_sub(1);
                if en.timer == 0 {
                    en.state = EState::Chase;
                    en.cd = 34 - 9 * en.phase as u16;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missed_seal_can_be_retried_and_vault_is_a_one_time_detour() {
        for seed in 1..=24 {
            let mut r = Relic::new(seed, Hero::Mario, 1, 0);
            let [a, b] = r.secrets.urns.map(Option::unwrap);
            for (pos, seal) in [(b, Seal::Start), (a, Seal::First), (b, Seal::Solved)] {
                r.player.pos = pos;
                r.swing();
                assert_eq!(r.secrets.seal, seal);
            }
            let gold = r.drops.iter().filter(|d| d.alive).count();
            r.swing();
            assert_eq!(gold, r.drops.iter().filter(|d| d.alive).count());
            r.descend();
            assert!(r.secrets.in_vault && r.floor == 1);
            assert_eq!(r.chests.iter().flatten().count(), 2);
            for ch in r.chests.iter().flatten() {
                assert!(!r.dungeon.path(r.start_pos(), ch.pos).is_empty());
            }
            let pos = r.stairs_pos().unwrap();
            for _ in 0..24 {
                r.player.pos = pos;
                r.update_stairs();
            }
            assert_eq!(r.floor, 2);
            assert!(!r.secrets.in_vault);
        }
    }

    #[test]
    fn guardians_lock_exit_without_ending_run_and_commit_to_aim() {
        for floor in [2, 4] {
            let mut r = Relic::new(19, Hero::Mario, floor, 0);
            r.player.pos = r.stairs_pos().unwrap();
            r.update_rooms();
            for _ in 0..35 {
                r.update_stairs();
            }
            assert_eq!(r.floor, floor);
            let i = r.boss.unwrap();
            r.enemies[i].cd = 0;
            let me = r.player.pos;
            r.guardian_attack(i, me, [1., 0.], 200.);
            assert_eq!(r.enemies[i].state, EState::Windup);
            for _ in 0..32 {
                r.guardian_attack(i, me, [-1., 0.], 200.);
            }
            if floor == 4 {
                assert_eq!(
                    r.shots.iter().filter(|s| s.alive && s.vel[0] > 0.).count(),
                    5
                );
            } else {
                assert!(r.hazards.iter().any(|h| h.alive && h.delay >= 30));
            }
            r.damage_enemy(i, 1e6, me, false, 0.);
            assert!(r.ev.boss_killed && r.boss_dead_at.is_none() && !r.over);
            for _ in 0..24 {
                r.update_stairs();
            }
            assert_eq!(r.floor, floor + 1);
        }
    }

    #[test]
    fn plate_warns_before_damage_and_a_dive_only_rewards_once() {
        let mut r = Relic::new(6, Hero::Mario, 3, 0);
        r.player.pos = r.secrets.plates[0].0;
        let hp = r.player.hp;
        r.check_traps();
        assert!(r.ev.trap);
        for _ in 0..30 {
            r.update_hazards();
        }
        assert_eq!(r.player.hp, hp);
        for slot in [Slot::Boots, Slot::Charm, Slot::Weapon, Slot::Armor] {
            let id = r.new_item_id();
            r.equipment
                .equip(roll_item(&mut r.rng, id, slot, Rarity::Rare, 3));
        }
        r.player.spark = 0.;
        r.try_dodge();
        r.update_hazards();
        r.hurt_player(20.);
        assert_eq!(r.player.spark, 16.);
        assert_eq!(r.player.hp, hp);
        let i = r.spawn_enemy(EnemyKind::Scamp, r.player.pos, 0, 0).unwrap();
        r.damage_enemy(i, 1e6, r.player.pos, true, 0.);
        assert_eq!(r.player.shield, 18.);
        assert!(r.ev.finisher.is_some());
        r.equipment.slots[0] = None;
        assert!(!r.equipment.forge());
    }
}
