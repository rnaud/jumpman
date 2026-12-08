//! The moves and round events from `brawl_moves.rs`: dodge, finisher, wall-jump, poles, the Power Star and the creeping
//! edge, on the fixture region (a real-world arena) and the built-in arenas. A child of `brawl_region_tests.rs`.
use super::*;

fn press(i: usize, f: impl Fn(&mut Input)) -> [Input; MAXF] {
    let mut inp = idle();
    f(&mut inp[i]);
    inp
}

fn ticks(b: &mut Brawl, n: usize) {
    for _ in 0..n {
        b.tick(&idle());
    }
}

/// Fast-forward the round clock to `secs` after the bell.
fn at_secs(b: &mut Brawl, secs: f32) {
    b.round_t = ROUND_SECS - secs;
}

#[test]
fn a_dodge_sidesteps_lets_blows_through_and_waits_before_the_next() {
    let mut b = duel_on(wide_region(0), 3);
    put(&mut b, 0, -200.0, 0.0);
    put(&mut b, 1, 200.0, 0.0);
    b.tick(&press(0, |i| {
        i.dodge = true;
        i.mv = [0.0, 1.0];
    }));
    assert_eq!(b.f[0].act, Act::Dodge);
    assert!(b.ev.iter().any(|e| matches!(e, Ev::Dodge(0))));
    let hp = b.f[0].hp;
    assert!(!b.hit(0, 1, 10.0, [1.0, 0.0], 300.0, 0.0), "a blow during the dodge passes through");
    assert_eq!(b.f[0].hp, hp);
    let z0 = b.f[0].pos[2];
    ticks(&mut b, 6);
    assert!(b.f[0].pos[2] > z0 + 60.0, "moves along the stick: {} -> {}", z0, b.f[0].pos[2]);
    ticks(&mut b, 10);
    assert_ne!(b.f[0].act, Act::Dodge, "the dodge ends");
    b.tick(&press(0, |i| i.dodge = true));
    assert_ne!(b.f[0].act, Act::Dodge, "not again straight away");
    ticks(&mut b, (DODGE_CD + DODGE_TICKS) as usize);
    b.f[0].act = Act::Idle;
    b.tick(&press(0, |i| i.dodge = true));
    assert_eq!(b.f[0].act, Act::Dodge, "again after the wait");
}

#[test]
fn the_finisher_spends_the_power_form_on_one_wide_blast() {
    let mut b = duel_on(wide_region(0), 3);
    put(&mut b, 0, -200.0, 0.0);
    put(&mut b, 1, 200.0, 0.0);
    b.f[0].power = 8.0;
    b.tick(&press(0, |i| i.dodge = true));
    assert_eq!(b.f[0].act, Act::Finisher);
    assert!(b.warnings().iter().any(|w| w.owner == 0 && w.radius >= FINISH_RADIUS), "the wind-up is warned");
    let mut blast = false;
    for _ in 0..FINISH_WIND + 4 {
        b.tick(&idle());
        blast |= b.ev.iter().any(|e| matches!(e, Ev::Finisher { id: 0, .. }));
    }
    assert!(blast);
    assert!(!b.f[0].powered(), "the form is spent");
    assert!(b.f[1].hp < 100.0 - FINISH_DMG * 0.7, "a foe 400 away is hit hard: {}", b.f[1].hp);
}

#[test]
fn no_finisher_on_the_last_dregs_of_the_form() {
    let mut b = duel_on(wide_region(0), 3);
    put(&mut b, 0, -200.0, 0.0);
    b.f[0].power = FINISH_MIN_POWER * 0.5;
    b.tick(&press(0, |i| i.dodge = true));
    assert_ne!(b.f[0].act, Act::Finisher);
}

#[test]
fn jumping_against_a_wall_in_the_air_kicks_off_it() {
    // The fixture's wall stands across x = 500, facing -x.
    let mut b = duel_on(wide_region(0), 3);
    put(&mut b, 1, -600.0, 400.0);
    put(&mut b, 0, 455.0, 0.0);
    b.tick(&press(0, |i| {
        i.jump = true;
        i.mv = [1.0, 0.0];
    }));
    let mut touched = false;
    for _ in 0..4 {
        b.tick(&press(0, |i| i.mv = [1.0, 0.0]));
        touched |= b.f[0].wall_t > 0 && !b.f[0].grounded;
        if touched {
            break;
        }
    }
    assert!(touched, "runs into the wall in the air: x {}", b.f[0].pos[0]);
    b.f[0].jumps = 2;
    b.tick(&press(0, |i| i.jump = true));
    assert!(b.ev.iter().any(|e| matches!(e, Ev::WallJump(0))), "a wall-jump even with no jumps left");
    assert!(b.f[0].vel[0] < -300.0 && b.f[0].vel[1] > 400.0, "up and away from the wall: {:?}", b.f[0].vel);
}

#[test]
fn a_pole_swings_kicks_a_fighter_and_launches() {
    let mut b = duel_on(wide_region(0), 3);
    assert!(!b.poles.is_empty(), "a real-world arena gets poles");
    let p = b.poles[0];
    put(&mut b, 0, p[0] + 60.0, p[2]);
    put(&mut b, 1, p[0], p[2] + 60.0);
    b.tick(&press(0, |i| i.grab = true));
    assert_eq!(b.f[0].act, Act::Pole);
    assert!(b.ev.iter().any(|e| matches!(e, Ev::PoleGrab(0))));
    let mut kicked = false;
    let mut left = false;
    for _ in 0..POLE_TICKS + 12 {
        b.tick(&idle());
        kicked |= b.f[1].hp < 100.0;
        if b.f[0].act != Act::Pole {
            left = true;
            break;
        }
    }
    assert!(kicked, "the swing kicks whoever is beside the post");
    assert!(left, "the swing ends");
    let v = b.f[0].vel;
    assert!((v[0] * v[0] + v[2] * v[2]).sqrt() > 500.0, "and flings the swinger off: {v:?}");
}

#[test]
fn poles_stars_and_the_edge_are_for_real_world_arenas_only() {
    let cfg = Config { seed: 3, humans: 2, bots: 0, arena: ArenaKind::Bumpers, ..Default::default() };
    let mut b = Brawl::new(cfg);
    ticks(&mut b, INTRO_TICKS as usize + 2);
    assert!(b.poles.is_empty());
    at_secs(&mut b, EDGE_AT + EDGE_GROW);
    ticks(&mut b, STAR_FALL as usize + 5);
    assert!(!b.edge_on && b.edge_safe().is_none());
    assert!(b.items.iter().all(|it| !it.alive || it.kind != ItemKind::Star));
}

#[test]
fn the_power_star_is_announced_lands_on_its_spot_and_gives_the_form() {
    let mut b = duel_on(wide_region(0), 3);
    put(&mut b, 0, -300.0, -500.0);
    put(&mut b, 1, 300.0, 500.0);
    at_secs(&mut b, STAR_AT - 0.1);
    let mut warned = None;
    for _ in 0..5 {
        b.tick(&idle());
        for e in &b.ev {
            if let Ev::StarWarn(p) = e {
                warned = Some(*p);
            }
        }
    }
    let spot = warned.expect("the star is announced");
    assert!(b.warnings().iter().any(|w| w.owner == MAXF), "its landing spot is marked");
    let mut landed = false;
    for _ in 0..STAR_FALL + 2 {
        b.tick(&idle());
        landed |= b.ev.iter().any(|e| matches!(e, Ev::StarLand(_)));
    }
    assert!(landed);
    let star = b.items.iter().find(|it| it.alive && it.kind == ItemKind::Star).expect("a star item");
    assert!(((star.pos[0] - spot[0]).powi(2) + (star.pos[2] - spot[2]).powi(2)).sqrt() < 60.0);
    put(&mut b, 0, spot[0], spot[2]);
    ticks(&mut b, 4);
    assert!(b.f[0].powered() && b.f[0].power >= POWER_SECS * STAR_POWER - 1.0, "taking it gives the power form");
    assert!(b.items.iter().all(|it| !it.alive || it.kind != ItemKind::Star));
}

#[test]
fn the_creeping_edge_hurts_and_slows_only_out_there() {
    let mut b = duel_on(wide_region(0), 3);
    b.items = [Item::NONE; MAXI];
    at_secs(&mut b, EDGE_AT - EDGE_WARN - 0.05);
    ticks(&mut b, 3);
    assert!(b.edge_on, "the edge is announced");
    at_secs(&mut b, EDGE_AT + EDGE_GROW);
    let h = b.arena.half;
    put(&mut b, 0, 0.0, 0.0);
    put(&mut b, 1, h[0] * 0.92, 0.0);
    let s = b.edge_safe().expect("the band is out");
    assert!(s[0] < h[0] * 0.8 && b.in_edge([h[0] * 0.92, 0.0]) && !b.in_edge([0.0, 0.0]));
    ticks(&mut b, 60);
    assert!((b.f[0].hp - 100.0).abs() < 0.01, "the middle is safe");
    assert!(b.f[1].hp < 100.0 - EDGE_DPS * 1.5, "two seconds out there cost: {}", b.f[1].hp);
    // Slowed: a run along the band covers less ground than one in the middle.
    put(&mut b, 0, -100.0, -200.0);
    put(&mut b, 1, h[0] * 0.92, -200.0);
    let (a0, a1) = (b.f[0].pos[2], b.f[1].pos[2]);
    let mut inp = idle();
    inp[0].mv = [0.0, 1.0];
    inp[1].mv = [0.0, 1.0];
    for _ in 0..15 {
        b.tick(&inp);
    }
    let (d0, d1) = (b.f[0].pos[2] - a0, b.f[1].pos[2] - a1);
    assert!(d1 < d0 * 0.85, "in the band {d1} vs the middle {d0}");
}

#[test]
fn edge_looks_follow_the_course() {
    assert_eq!(EdgeLook::of_region("sand"), EdgeLook::Quicksand);
    assert_eq!(EdgeLook::of_region("whomp"), EdgeLook::Crumble);
    assert_eq!(EdgeLook::of_region("ccm"), EdgeLook::Snow);
    assert_eq!(EdgeLook::of_region("bob"), EdgeLook::Storm);
}
