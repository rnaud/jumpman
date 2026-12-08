//! Last Star Standing unlockables: cap colours earned by placings and wins (saved with the mode's records in
//! `lss.json`), worn by the player's Mario in the next match. The results card names what a match unlocked and what the
//! next unlock asks for; the CAP chip cycles through the ones you have.
use super::crowd::{CrowdColors, CrowdLook, NeedsTint};
use bevy::prelude::*;

/// What a cap asks for: a placing at least this good, or this many wins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Req {
    Always,
    Top(u32),
    Wins(u32),
}

pub struct Cap {
    pub name: &'static str,
    pub cap: u32,
    pub overalls: u32,
    pub req: Req,
}

pub const CAPS: [Cap; 7] = [
    Cap { name: "CLASSIC", cap: 0xff0000, overalls: 0x0000ff, req: Req::Always },
    Cap { name: "MEADOW", cap: 0x35c24a, overalls: 0x1d4f9a, req: Req::Top(15) },
    Cap { name: "OCEAN", cap: 0x2aa8f0, overalls: 0x1b2a6b, req: Req::Top(8) },
    Cap { name: "SUNSET", cap: 0xff8a1f, overalls: 0x6a2a8a, req: Req::Top(3) },
    Cap { name: "GOLDEN", cap: 0xf2c200, overalls: 0x3a2a10, req: Req::Wins(1) },
    Cap { name: "SHADOW", cap: 0x2a2a35, overalls: 0x8a1020, req: Req::Wins(3) },
    Cap { name: "STARLIGHT", cap: 0xffffff, overalls: 0xd23ad2, req: Req::Wins(10) },
];

/// Whether a cap is earned with this best placing (0 = none yet) and win count.
pub fn earned(req: Req, best_place: u32, wins: u32) -> bool {
    match req {
        Req::Always => true,
        Req::Top(n) => best_place != 0 && best_place <= n,
        Req::Wins(n) => wins >= n,
    }
}

pub fn unlocked(best_place: u32, wins: u32) -> Vec<bool> {
    CAPS.iter().map(|c| earned(c.req, best_place, wins)).collect()
}

/// The caps a result unlocked (earned now, not before).
pub fn newly_unlocked(before: (u32, u32), after: (u32, u32)) -> Vec<usize> {
    (0..CAPS.len()).filter(|&i| !earned(CAPS[i].req, before.0, before.1) && earned(CAPS[i].req, after.0, after.1)).collect()
}

pub fn req_text(req: Req) -> String {
    match req {
        Req::Always => String::new(),
        Req::Top(n) => format!("finish in the top {n}"),
        Req::Wins(1) => "win a match".to_string(),
        Req::Wins(n) => format!("win {n} matches"),
    }
}

/// The next cap still to earn, as "NAME: what it takes".
pub fn next_goal(best_place: u32, wins: u32) -> Option<String> {
    CAPS.iter().find(|c| !earned(c.req, best_place, wins)).map(|c| format!("{} CAP: {}", c.name, req_text(c.req)))
}

/// The next earned cap after `cur` (wraps), for the CAP chip.
pub fn cycle(cur: u8, best_place: u32, wins: u32) -> u8 {
    let have = unlocked(best_place, wins);
    let n = CAPS.len();
    (1..=n).map(|k| (cur as usize + k) % n).find(|&i| have[i]).unwrap_or(0) as u8
}

/// The cap to wear: the chosen one if it is still earned, else the classic.
pub fn worn(cur: u8, best_place: u32, wins: u32) -> usize {
    let i = cur as usize;
    if i < CAPS.len() && earned(CAPS[i].req, best_place, wins) { i } else { 0 }
}

/// Dress the player's model in the mode's chosen cap (`LssBridge::player_cap`, only while the mode runs), again
/// whenever the model is respawned or the choice changes.
pub fn dress_player(mut commands: Commands, bridge: Res<super::lss_view::LssBridge>, roots: Query<Entity, With<crate::render::mario_view::MarioRoot>>, added: Query<(), Added<crate::render::mario_view::MarioRoot>>, mut last: Local<Option<(u32, u32)>>) {
    let want = if bridge.active { bridge.player_cap } else { None };
    if want == *last && added.is_empty() {
        return;
    }
    // Going back to no choice puts the classic colours back on.
    let look = want.or(last.map(|_| (CAPS[0].cap, CAPS[0].overalls)));
    *last = want;
    let Some((c, o)) = look else { return };
    for e in &roots {
        commands.entity(e).insert((CrowdColors(CrowdLook { cap: c, overalls: Some(o) }), NeedsTint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_unlock_at_their_placing_and_win_thresholds() {
        // Nothing played: only the classic.
        assert_eq!(unlocked(0, 0), vec![true, false, false, false, false, false, false]);
        // 16th earns nothing, 15th the first, 8th two, a podium three.
        assert_eq!(unlocked(16, 0).iter().filter(|b| **b).count(), 1);
        assert_eq!(unlocked(15, 0).iter().filter(|b| **b).count(), 2);
        assert_eq!(unlocked(8, 0).iter().filter(|b| **b).count(), 3);
        assert_eq!(unlocked(3, 0).iter().filter(|b| **b).count(), 4);
        // A first win: best place 1 and one win.
        assert_eq!(unlocked(1, 1).iter().filter(|b| **b).count(), 5);
        assert_eq!(unlocked(1, 3).iter().filter(|b| **b).count(), 6);
        assert!(unlocked(1, 10).iter().all(|b| *b));
        // Going from 20th to a win unlocks everything up to the gold cap at once.
        assert_eq!(newly_unlocked((20, 0), (1, 1)), vec![1, 2, 3, 4]);
        assert!(newly_unlocked((1, 1), (2, 1)).is_empty());
        assert_eq!(next_goal(5, 0).unwrap(), "SUNSET CAP: finish in the top 3");
        assert_eq!(next_goal(1, 10), None);
    }

    #[test]
    fn the_cap_chip_only_cycles_through_earned_caps() {
        assert_eq!(cycle(0, 0, 0), 0);
        assert_eq!(cycle(0, 8, 0), 1);
        assert_eq!(cycle(2, 8, 0), 0);
        assert_eq!(cycle(3, 1, 3), 4);
        // A saved choice that is no longer earned (a reset save) falls back to the classic.
        assert_eq!(worn(5, 3, 0), 0);
        assert_eq!(worn(3, 3, 0), 3);
    }
}
