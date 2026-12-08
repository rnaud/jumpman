use super::*;

fn idle() -> [Input; MAXF] {
    [Input::default(); MAXF]
}

fn duel_cfg(arena: ArenaKind) -> Config {
    Config { seed: 5, mode: Mode::Versus, arena, humans: 2, bots: 0, ..Default::default() }
}

/// Two human slots, past the countdown, standing 90 units apart facing each other.
fn ready(arena: ArenaKind) -> Brawl {
    let mut b = ready_with(arena);
    b.arena.bumpers.clear();
    b
}

fn ready_with(arena: ArenaKind) -> Brawl {
    let mut b = Brawl::new(duel_cfg(arena));
    for _ in 0..INTRO_TICKS + 2 {
        b.tick(&idle());
    }
    assert_eq!(b.phase, Phase::Fight);
    b.items = [Item::NONE; MAXI];
    b.item_timer = 100_000;
    for g in b.gems.iter_mut() {
        g.state = GemState::Spent;
    }
    place(&mut b, 0, [0.0, 0.0]);
    place(&mut b, 1, [95.0, 0.0]);
    b.f[0].yaw = yaw_of([1.0, 0.0]);
    b.f[1].yaw = yaw_of([-1.0, 0.0]);
    b
}

fn place(b: &mut Brawl, i: usize, xz: V2) {
    let top = b.arena.support(xz[0], xz[1], 1000.0).map_or(0.0, |t| t.0);
    let f = &mut b.f[i];
    f.pos = [xz[0], top, xz[1]];
    f.vel = [0.0; 3];
    f.grounded = true;
    f.act = Act::Idle;
    f.inv = 0;
}

fn press_attack(i: usize) -> [Input; MAXF] {
    let mut inp = idle();
    inp[i].attack = true;
    inp
}

fn run(b: &mut Brawl, n: usize) {
    for _ in 0..n {
        b.tick(&idle());
    }
}

#[test]
fn punch_damages_and_pushes_back() {
    let mut b = ready(ArenaKind::Bumpers);
    b.tick(&press_attack(0));
    run(&mut b, 10);
    assert!(b.f[1].hp < b.f[1].max_hp, "hp {}", b.f[1].hp);
    assert!((b.f[1].hp - 94.0).abs() < 0.01, "a jab does 6: {}", b.f[1].hp);
    assert!(b.f[1].pos[0] > 95.0, "knocked away from the attacker");
    assert_eq!(b.f[0].hp, 100.0);
}

#[test]
fn punch_punch_kick_chain_ends_in_a_knockdown() {
    let mut b = ready(ArenaKind::Bumpers);
    b.f[1].inv = 0;
    // Press attack three times with the right rhythm; keep the victim in reach.
    let mut downs = 0;
    for t in 0..40 {
        let x0 = b.f[0].pos[0];
        place(&mut b, 1, [x0 + 85.0, 0.0]);
        b.f[1].inv = 0;
        let mut inp = idle();
        if t == 0 || t == 5 || t == 14 {
            inp[0].attack = true;
        }
        b.tick(&inp);
        if b.f[1].act == Act::Down {
            downs += 1;
        }
    }
    assert!(downs > 0, "the kick launches the victim");
    assert!(b.f[1].hp < 100.0 - 6.0 - 6.0 - 9.0, "three hits landed: {}", b.f[1].hp);
}

#[test]
fn invulnerability_frames_stop_double_hits() {
    let mut b = ready(ArenaKind::Bumpers);
    assert!(b.hit(1, 0, 10.0, [1.0, 0.0], 100.0, 0.0));
    assert!(!b.hit(1, 0, 10.0, [1.0, 0.0], 100.0, 0.0), "the victim is briefly protected");
    assert_eq!(b.f[1].hp, 90.0);
}

#[test]
fn knockback_grows_as_health_falls() {
    let mut b = ready(ArenaKind::Bumpers);
    b.hit(1, 0, 1.0, [1.0, 0.0], 400.0, 0.0);
    let healthy = b.f[1].vel[0];
    let mut c = ready(ArenaKind::Bumpers);
    c.f[1].hp = 20.0;
    c.hit(1, 0, 1.0, [1.0, 0.0], 400.0, 0.0);
    assert!(c.f[1].vel[0] > healthy * 1.2, "{} vs {}", c.f[1].vel[0], healthy);
}

/// How a fighter's legs feel, measured on flat ground (ticks are 1/30 s).
#[derive(Debug)]
struct Legs {
    top: f32,
    ticks_to_top: u32,
    dist_in_1s: f32,
    ticks_to_reverse: u32,
    ticks_to_stop: u32,
    ticks_to_face_back: u32,
}

fn legs(hero: Hero) -> Legs {
    let fresh = || {
        let mut cfg = duel_cfg(ArenaKind::Bumpers);
        cfg.hero = hero;
        let mut b = Brawl::new(cfg);
        for _ in 0..INTRO_TICKS + 2 {
            b.tick(&idle());
        }
        b.arena.bumpers.clear();
        b.items = [Item::NONE; MAXI];
        b.item_timer = 100_000;
        for g in b.gems.iter_mut() {
            g.state = GemState::Spent;
        }
        place(&mut b, 0, [-600.0, -400.0]);
        place(&mut b, 1, [0.0, 500.0]);
        b.f[0].yaw = yaw_of([1.0, 0.0]);
        b
    };
    let stick = |x: f32| {
        let mut i = idle();
        i[0].mv = [x, 0.0];
        i
    };
    // From a standstill, full stick east.
    let mut b = fresh();
    let (mut top, mut ticks_to_top, mut dist_in_1s) = (0.0f32, 0, 0.0);
    for t in 1..=30u32 {
        b.tick(&stick(1.0));
        top = top.max(b.f[0].speed2());
        if t == 30 {
            dist_in_1s = b.f[0].pos[0] + 600.0;
        }
    }
    let mut b2 = fresh();
    for t in 1..=30u32 {
        b2.tick(&stick(1.0));
        if b2.f[0].speed2() >= top * 0.95 {
            ticks_to_top = t;
            break;
        }
    }
    // At full speed east, pull the stick west.
    let mut ticks_to_reverse = 0;
    for t in 1..=60u32 {
        b.tick(&stick(-1.0));
        if b.f[0].vel[0] <= -top * 0.95 {
            ticks_to_reverse = t;
            break;
        }
    }
    // At full speed, let go.
    let mut ticks_to_stop = 0;
    for t in 1..=60u32 {
        b.tick(&idle());
        if b.f[0].speed2() < 10.0 {
            ticks_to_stop = t;
            break;
        }
    }
    // Standing facing east, push west: how long until the fighter faces back.
    let mut c = fresh();
    let mut ticks_to_face_back = 0;
    for t in 1..=60u32 {
        c.tick(&stick(-1.0));
        if angle_diff(c.f[0].yaw, yaw_of([-1.0, 0.0])).abs() < 0.05 {
            ticks_to_face_back = t;
            break;
        }
    }
    Legs { top, ticks_to_top, dist_in_1s, ticks_to_reverse, ticks_to_stop, ticks_to_face_back }
}

/// Power Stone pace (tuned on purpose; the old walk was 520 units/s, 4 ticks to top speed, 8 to reverse, 4 to stop, 6 to face back).
#[test]
fn fighters_run_fast_start_at_once_and_turn_on_a_dime() {
    for h in HEROES {
        let l = legs(h);
        println!("LEGS {h:?}: {l:?}");
        let top = RUN * h.style().speed;
        assert!((l.top - top).abs() < 1.0, "{h:?} top speed {}", l.top);
        assert!(l.top >= 690.0, "{h:?} runs too slowly: {}", l.top);
        assert!(l.ticks_to_top <= 3, "{h:?} takes {} ticks to get going", l.ticks_to_top);
        assert!(l.dist_in_1s >= 0.9 * top, "{h:?} covers only {} in a second", l.dist_in_1s);
        assert!(l.ticks_to_reverse <= 5, "{h:?} needs {} ticks to run the other way", l.ticks_to_reverse);
        assert!(l.ticks_to_stop <= 4, "{h:?} slides {} ticks", l.ticks_to_stop);
        assert!(l.ticks_to_face_back <= 3, "{h:?} needs {} ticks to face back", l.ticks_to_face_back);
    }
}

#[test]
fn jump_and_double_jump_then_land() {
    let mut b = ready(ArenaKind::Bumpers);
    let mut inp = idle();
    inp[0].jump = true;
    inp[0].jump_held = true;
    b.tick(&inp);
    assert!(!b.f[0].grounded && b.f[0].vel[1] > 800.0);
    let mut held = idle();
    held[0].jump_held = true;
    for _ in 0..8 {
        b.tick(&held);
    }
    let mut again = idle();
    again[0].jump = true;
    again[0].jump_held = true;
    let before = b.f[0].vel[1];
    b.tick(&again);
    assert!(b.f[0].vel[1] > before, "a second jump in the air");
    let mut peak = 0.0f32;
    for _ in 0..80 {
        b.tick(&idle());
        peak = peak.max(b.f[0].pos[1]);
    }
    assert!(peak > 250.0, "double jump goes higher than one: {peak}");
    assert!(b.f[0].grounded && b.f[0].pos[1] == 0.0);
}

#[test]
fn ground_pound_shockwave_hits_nearby_not_far() {
    let mut b = ready(ArenaKind::Bumpers);
    place(&mut b, 1, [200.0, 0.0]);
    b.f[0].pos[1] = 300.0;
    b.f[0].grounded = false;
    b.f[0].act = Act::Air;
    let mut inp = idle();
    inp[0].z = true;
    b.tick(&inp);
    assert_eq!(b.f[0].act, Act::PoundWind);
    run(&mut b, 40);
    assert!(b.f[1].hp < 100.0, "inside the ring: {}", b.f[1].hp);
    let mut c = ready(ArenaKind::Bumpers);
    place(&mut c, 1, [700.0, 0.0]);
    c.f[0].pos[1] = 300.0;
    c.f[0].grounded = false;
    c.f[0].act = Act::Air;
    c.tick(&inp);
    run(&mut c, 40);
    assert_eq!(c.f[1].hp, 100.0);
}

#[test]
fn dive_attack_connects() {
    let mut b = ready(ArenaKind::Bumpers);
    place(&mut b, 1, [220.0, 0.0]);
    b.f[0].pos[1] = 150.0;
    b.f[0].grounded = false;
    b.f[0].act = Act::Air;
    b.tick(&press_attack(0));
    assert_eq!(b.f[0].act, Act::Dive);
    run(&mut b, 14);
    assert!(b.f[1].hp < 100.0, "dive hit {}", b.f[1].hp);
}

#[test]
fn grab_and_throw_a_crate_hurts_and_breaks() {
    let mut b = ready(ArenaKind::Bumpers);
    b.spawn_item(ItemKind::Crate, [40.0, 0.0, 0.0], false);
    run(&mut b, 4);
    let mut inp = idle();
    inp[0].z = true;
    b.tick(&inp);
    assert!(b.f[0].held >= 0, "picked up");
    b.f[0].cd_grab = 0;
    b.tick(&press_attack(0));
    assert!(b.f[0].held < 0);
    run(&mut b, 20);
    assert!(b.f[1].hp < 100.0, "crate hit: {}", b.f[1].hp);
    assert!(!b.items.iter().any(|i| i.alive), "the crate broke on impact");
}

/// `MINIGAMES_RESEARCH.md` Gem Clash checklist 9: a thrown prop that connects is worth at least a three-blow punch combo,
/// so grabbing the arena is a real choice (it did 11-16 against the combo's ~23). Measured in the engine: the same
/// punch-punch-kick rhythm as `punch_punch_kick_chain_ends_in_a_knockdown` against a crate throw from the same spot.
#[test]
fn a_thrown_prop_is_worth_a_three_hit_combo() {
    let mut b = ready(ArenaKind::Bumpers);
    for t in 0..40 {
        let x0 = b.f[0].pos[0];
        place(&mut b, 1, [x0 + 85.0, 0.0]);
        b.f[1].inv = 0;
        let mut inp = idle();
        if t == 0 || t == 5 || t == 14 {
            inp[0].attack = true;
        }
        b.tick(&inp);
    }
    let combo = 100.0 - b.f[1].hp;
    assert!(combo > 20.0, "three blows landed: {combo}");
    for kind in [ItemKind::Crate, ItemKind::Rock, ItemKind::Barrel] {
        let mut b = ready(ArenaKind::Bumpers);
        place(&mut b, 1, [260.0, 0.0]);
        b.spawn_item(kind, [40.0, 0.0, 0.0], false);
        run(&mut b, 4);
        let mut inp = idle();
        inp[0].z = true;
        b.tick(&inp);
        b.f[0].cd_grab = 0;
        b.tick(&press_attack(0));
        run(&mut b, 25);
        let thrown = 100.0 - b.f[1].hp;
        assert!(thrown >= combo - 0.5, "{kind:?} throw {thrown} vs combo {combo}");
    }
}

#[test]
fn bomb_fuse_explodes_in_hand() {
    let mut b = ready(ArenaKind::Bumpers);
    place(&mut b, 1, [400.0, 0.0]);
    b.spawn_item(ItemKind::Bomb, [30.0, 0.0, 0.0], false);
    run(&mut b, 3);
    let mut inp = idle();
    inp[0].z = true;
    b.tick(&inp);
    assert!(b.f[0].held >= 0);
    run(&mut b, 90);
    assert!(b.f[0].hp < 100.0, "holding a lit bomb too long hurts: {}", b.f[0].hp);
}

#[test]
fn hammer_swings_hard_and_wears_out() {
    let mut b = ready(ArenaKind::Bumpers);
    let k = b.spawn_item(ItemKind::Hammer, [30.0, 0.0, 0.0], false).unwrap();
    run(&mut b, 3);
    let mut inp = idle();
    inp[0].z = true;
    b.tick(&inp);
    assert_eq!(b.f[0].held, k as i8);
    b.tick(&press_attack(0));
    run(&mut b, 20);
    assert!(b.f[1].hp <= 80.0, "hammer does 22: {}", b.f[1].hp);
    for _ in 0..4 {
        place(&mut b, 1, [95.0, 0.0]);
        b.f[1].inv = 0;
        b.f[0].yaw = yaw_of([1.0, 0.0]);
        b.tick(&press_attack(0));
        run(&mut b, 22);
    }
    assert!(!b.items[k].alive, "four swings break it");
}

#[test]
fn blaster_fires_bullets_with_ammo() {
    let mut b = ready(ArenaKind::Bumpers);
    place(&mut b, 1, [500.0, 0.0]);
    let k = b.spawn_item(ItemKind::Blaster, [30.0, 0.0, 0.0], false).unwrap();
    run(&mut b, 3);
    let mut inp = idle();
    inp[0].z = true;
    b.tick(&inp);
    assert_eq!(b.f[0].held, k as i8);
    b.tick(&press_attack(0));
    run(&mut b, 14);
    assert!(b.f[1].hp < 100.0, "bullet hit {}", b.f[1].hp);
    assert_eq!(b.items[k].uses, 11);
}

#[test]
fn boomerang_returns_to_its_thrower() {
    let mut b = ready(ArenaKind::Bumpers);
    place(&mut b, 1, [600.0, 400.0]);
    let k = b.spawn_item(ItemKind::Boomerang, [30.0, 0.0, 0.0], false).unwrap();
    run(&mut b, 3);
    let mut inp = idle();
    inp[0].z = true;
    b.tick(&inp);
    b.tick(&press_attack(0));
    assert!(b.f[0].boom_out);
    run(&mut b, 120);
    assert!(!b.f[0].boom_out, "caught or expired");
    assert!(b.items[k].alive && b.items[k].uses == 5);
}

#[test]
fn heart_heals_on_touch() {
    let mut b = ready(ArenaKind::Bumpers);
    b.f[0].hp = 40.0;
    b.spawn_item(ItemKind::Heal, [20.0, 0.0, 0.0], false);
    run(&mut b, 5);
    assert!(b.f[0].hp > 70.0);
}

fn give_gem(b: &mut Brawl, g: usize, to: usize) {
    b.gems[g] = Gem { state: GemState::Free, pos: b.f[to].pos, vel: [0.0; 3], spot: 0, immune: -1, immune_t: 0 };
    run(b, 2);
}

#[test]
fn three_gems_transform_and_power_form_burns_down() {
    let mut b = ready(ArenaKind::Bumpers);
    for g in 0..GEMS {
        give_gem(&mut b, g, 0);
        if g < 2 {
            assert!(!b.f[0].powered());
        }
    }
    assert!(b.f[0].powered(), "all three gems make the power form");
    assert_eq!(b.f[0].gems, 0, "the gems are used up");
    assert!(b.gems.iter().all(|g| g.state == GemState::Spent));
    assert!(b.f[0].transforms == 1);
    run(&mut b, 60);
    assert!(b.f[0].size > 1.2, "grows: {}", b.f[0].size);
    let mut ended = false;
    for _ in 0..(POWER_SECS * 30.0) as usize + 10 {
        b.tick(&idle());
        ended |= b.ev.iter().any(|e| matches!(e, Ev::PowerEnd(0)));
    }
    assert!(ended && !b.f[0].powered());
    run(&mut b, 60);
    assert!(b.f[0].size < 1.2, "shrinks back");
    run(&mut b, 200);
    assert!(b.gems.iter().any(|g| matches!(g.state, GemState::Free | GemState::Pending(_))), "a new batch of gems arrives");
}

#[test]
fn power_form_hits_harder_and_takes_less() {
    let mut b = ready(ArenaKind::Bumpers);
    b.f[0].power = 10.0;
    b.hit(1, 0, 10.0, [1.0, 0.0], 0.0, 0.0);
    assert!((b.f[1].hp - (100.0 - 10.0 * POWER_HIT)).abs() < 0.01, "x{POWER_HIT} dealt: {}", b.f[1].hp);
    let mut c = ready(ArenaKind::Bumpers);
    c.f[1].power = 10.0;
    c.hit(1, 0, 10.0, [1.0, 0.0], 0.0, 0.0);
    assert!((c.f[1].hp - 93.0).abs() < 0.01, "x0.7 taken: {}", c.f[1].hp);
}

#[test]
fn nova_blast_hurts_everyone_around_and_costs_power() {
    let mut b = ready(ArenaKind::Bumpers);
    b.f[0].power = 10.0;
    b.f[0].size = POWER_SIZE;
    let mut inp = idle();
    inp[0].s1 = true;
    b.tick(&inp);
    assert_eq!(b.f[0].act, Act::Nova);
    run(&mut b, 25);
    assert!(b.f[1].hp < 80.0, "nova does big damage: {}", b.f[1].hp);
    assert!(b.f[0].power < 10.0 - NOVA_COST + 0.1 + 25.0 / 30.0 * 0.0 + 1.0);
}

#[test]
fn seeker_beam_finds_a_far_target() {
    let mut b = ready(ArenaKind::Bumpers);
    place(&mut b, 1, [-500.0, 400.0]);
    b.f[0].power = 10.0;
    let mut inp = idle();
    inp[0].s2 = true;
    b.tick(&inp);
    let mut saw = false;
    for _ in 0..20 {
        b.tick(&idle());
        saw |= b.ev.iter().any(|e| matches!(e, Ev::Beam { .. }));
    }
    assert!(saw);
    assert!(b.f[1].hp < 90.0, "{}", b.f[1].hp);
}

#[test]
fn a_hard_hit_drops_gems_which_can_be_taken() {
    let mut b = ready(ArenaKind::Bumpers);
    give_gem(&mut b, 0, 0);
    give_gem(&mut b, 1, 0);
    assert_eq!(b.f[0].gem_count(), 2);
    b.hit(0, 1, 12.0, [-1.0, 0.0], 100.0, 0.0);
    assert_eq!(b.f[0].gem_count(), 1, "one gem pops out of a solid hit");
    b.f[0].inv = 0;
    b.hit(0, 1, 5.0, [-1.0, 0.0], 800.0, 400.0);
    assert_eq!(b.f[0].gem_count(), 0, "a knock-down shakes them all loose");
    assert!(b.gems.iter().filter(|g| g.state == GemState::Free).count() >= 2);
    // The dropper cannot snap them straight back up, someone else can.
    let gp = [b.gems[0].pos[0], b.gems[0].pos[2]];
    place(&mut b, 1, gp);
    for _ in 0..40 {
        b.tick(&idle());
    }
    assert!(b.f[1].gem_count() > 0);
}

#[test]
fn ko_ends_the_round_and_best_of_three_ends_the_match() {
    let mut b = ready(ArenaKind::Bumpers);
    b.f[1].hp = 3.0;
    b.hit(1, 0, 6.0, [1.0, 0.0], 100.0, 0.0);
    assert!(!b.f[1].alive);
    b.tick(&idle());
    assert_eq!(b.phase, Phase::RoundEnd);
    assert_eq!(b.winner, 0);
    assert_eq!(b.f[0].wins, 1);
    run(&mut b, END_TICKS as usize + 2);
    assert_eq!(b.round, 2);
    assert_eq!(b.phase, Phase::Intro);
    assert!(b.f[1].alive && b.f[1].hp == 100.0 && b.f[0].wins == 1, "round reset keeps wins");
    run(&mut b, INTRO_TICKS as usize + 2);
    b.f[1].hp = 3.0;
    b.hit(1, 0, 6.0, [1.0, 0.0], 100.0, 0.0);
    run(&mut b, END_TICKS as usize + 3);
    assert_eq!(b.phase, Phase::MatchEnd);
    assert_eq!(b.match_winner, 0);
    assert_eq!(b.f[0].wins, 2);
}

#[test]
fn time_out_goes_to_the_healthier_fighter_and_ties_are_replayed() {
    let mut b = ready(ArenaKind::Bumpers);
    b.f[1].hp = 60.0;
    b.round_t = 0.01;
    run(&mut b, 2);
    assert_eq!(b.winner, 0);
    let mut c = ready(ArenaKind::Bumpers);
    c.round_t = 0.01;
    run(&mut c, 2);
    assert_eq!(c.winner, -1, "a draw awards nothing");
    run(&mut c, END_TICKS as usize + 2);
    assert_eq!(c.round, 2);
}

#[test]
fn falling_into_the_void_costs_health_and_respawns() {
    let mut b = ready(ArenaKind::Gearworks);
    b.f[0].pos = [0.0, -600.0, 2000.0];
    b.f[0].grounded = false;
    b.tick(&idle());
    assert!(b.f[0].hp < 100.0 && b.f[0].alive);
    assert!(b.f[0].pos[1] > -100.0, "put back on a spawn");
    assert!(b.f[0].inv > 30);
}

#[test]
fn lava_burns_fighters_standing_low_at_high_tide() {
    let mut b = ready(ArenaKind::Ember);
    place(&mut b, 0, [-600.0, 0.0]);
    b.arena.t = 17.0;
    let hp = b.f[0].hp;
    run(&mut b, 20);
    assert!(b.f[0].hp < hp, "burned: {}", b.f[0].hp);
    // The rocks stay safe.
    let mut c = ready(ArenaKind::Ember);
    place(&mut c, 0, [470.0, 470.0]);
    c.arena.t = 17.0;
    run(&mut c, 20);
    assert_eq!(c.f[0].hp, 100.0);
}

#[test]
fn bumper_pillars_fling_fighters() {
    let mut b = ready_with(ArenaKind::Bumpers);
    place(&mut b, 0, [150.0, 0.0]);
    let mut inp = idle();
    inp[0].mv = [-1.0, 0.0];
    for _ in 0..12 {
        b.tick(&inp);
    }
    assert!(b.f[0].hp < 100.0 || b.f[0].pos[0] > 120.0, "bounced off the centre pillar");
    assert!(dist2([b.f[0].pos[0], b.f[0].pos[2]], [0.0, 0.0]) > 100.0 + RADIUS - 1.0);
}

#[test]
fn cannon_lobs_shells_that_explode() {
    let mut b = ready(ArenaKind::Cannon);
    place(&mut b, 0, [-450.0, 450.0]);
    place(&mut b, 1, [450.0, -450.0]);
    b.arena.cannon_cd = 2;
    let mut fired = false;
    let mut boom = false;
    for _ in 0..90 {
        b.tick(&idle());
        fired |= b.ev.iter().any(|e| matches!(e, Ev::Cannon));
        boom |= b.ev.iter().any(|e| matches!(e, Ev::Boom { .. }));
    }
    assert!(fired && boom);
}

#[test]
fn wind_pushes_fighters_downwind() {
    let mut b = ready(ArenaKind::Gale);
    place(&mut b, 0, [-500.0, 500.0]);
    b.arena.t = 8.0;
    let x0 = b.f[0].pos[0];
    run(&mut b, 30);
    let dir = b.arena.wind_dir;
    assert!(b.arena.wind > 0.5);
    let moved = [(b.f[0].pos[0] - x0), 0.0];
    assert!(moved[0] * dir[0] >= -1.0, "pushed along the wind or not at all on a z gust");
}

#[test]
fn plank_bridge_drops_a_standing_fighter() {
    let mut b = ready(ArenaKind::Bridge);
    place(&mut b, 0, [0.0, 0.0]);
    place(&mut b, 1, [-700.0, 300.0]);
    let mut fell = false;
    for _ in 0..120 {
        b.f[0].inv = 99;
        b.tick(&idle());
        fell |= b.ev.iter().any(|e| matches!(e, Ev::Fell(0)));
    }
    assert!(fell, "the plank crumbled and dropped the fighter");
}

#[test]
fn riding_a_lift_carries_the_fighter() {
    let mut b = ready(ArenaKind::Gearworks);
    let i = b.arena.solids.iter().position(|s| matches!(s.mover, Mover::Lift { .. })).unwrap();
    let (x, z) = (b.arena.solids[i].x, b.arena.solids[i].z);
    place(&mut b, 0, [x, z]);
    b.f[0].inv = 0;
    let mut peak = 0.0f32;
    for _ in 0..105 {
        b.tick(&idle());
        peak = peak.max(b.f[0].pos[1]);
    }
    assert!(peak > 150.0, "rode up with the lift: {peak}");
}

#[test]
fn bot_walks_to_a_foe_and_fights() {
    let mut b = Brawl::new(Config { seed: 3, humans: 0, bots: 2, diff: Diff::Normal, arena: ArenaKind::Bumpers, ..Default::default() });
    let mut dealt = 0.0;
    for _ in 0..30 * 40 {
        b.tick(&idle());
        if b.phase != Phase::Fight && b.phase != Phase::Intro {
            break;
        }
    }
    for f in &b.f[..b.n] {
        dealt += f.dmg_dealt;
    }
    assert!(dealt > 20.0, "two bots must trade blows: {dealt}");
}

#[test]
fn bots_collect_gems_and_use_the_power_form_across_matches() {
    let mut transforms = 0;
    let mut gems = 0;
    for seed in 0..6 {
        let mut b = Brawl::new(Config { seed, humans: 0, bots: 2, diff: Diff::Hard, arena: ArenaKind::Gale, ..Default::default() });
        for _ in 0..30 * 90 {
            b.tick(&idle());
            if b.phase == Phase::MatchEnd {
                break;
            }
        }
        transforms += b.f[..b.n].iter().map(|f| f.transforms as u32).sum::<u32>();
        gems += b.f[..b.n].iter().map(|f| f.gems_got as u32).sum::<u32>();
    }
    assert!(gems >= 6, "bots go for gems: {gems}");
    assert!(transforms >= 1, "and sometimes complete the set: {transforms}");
}

#[test]
fn same_seed_same_match_different_seed_different_match() {
    let run_one = |seed: u64| {
        let mut b = Brawl::new(Config { seed, humans: 0, bots: 3, arena: ArenaKind::Cannon, ..Default::default() });
        for _ in 0..900 {
            b.tick(&idle());
        }
        b.digest()
    };
    assert_eq!(run_one(11), run_one(11));
    assert_ne!(run_one(11), run_one(12));
}

#[test]
fn bot_soak_every_arena_always_terminates_in_bounds() {
    for (k, arena) in ARENAS.into_iter().enumerate() {
        for bots in [2usize, 4] {
            let mut b = Brawl::new(Config { seed: 100 + k as u64, humans: 0, bots, diff: Diff::Normal, arena, ..Default::default() });
            let mut ticks = 0;
            while b.phase != Phase::MatchEnd {
                b.tick(&idle());
                ticks += 1;
                assert!(ticks < 30 * 60 * 14, "{arena:?} x{bots} never finished (round {}, wins {:?})", b.round, b.f.iter().map(|f| f.wins).collect::<Vec<_>>());
                for f in b.f[..b.n].iter().filter(|f| f.alive) {
                    assert!(f.pos.iter().all(|v| v.is_finite()), "{arena:?} nan");
                    assert!(f.pos[1] > b.arena.void_y - 3000.0 && f.pos[0].abs() < 4000.0 && f.pos[2].abs() < 4000.0, "{arena:?} fighter escaped {:?}", f.pos);
                }
            }
            assert!(b.match_winner >= 0);
        }
    }
}

#[test]
fn gauntlet_runs_start_to_finish_with_a_bot_in_the_hero_seat() {
    // Give the hero seat a Hard brain: the Gauntlet must reach a conclusion either way.
    let mut cleared = 0;
    for seed in 0..3u64 {
        let mut b = Brawl::new(Config { seed, mode: Mode::Gauntlet, humans: 1, bots: 0, ..Default::default() });
        b.brains[0] = Some(Brain::new(Diff::Hard, false, seed + 99));
        b.f[0].human = false;
        let mut ticks = 0;
        while b.phase != Phase::MatchEnd {
            // The bot hero must keep its brain across stages.
            if b.brains[0].is_none() {
                b.brains[0] = Some(Brain::new(Diff::Hard, false, seed + 5));
                b.f[0].human = false;
            }
            b.tick(&idle());
            ticks += 1;
            assert!(ticks < 30 * 60 * 40, "gauntlet never ended at stage {}", b.stage);
        }
        cleared += b.stage_clears;
        assert!(b.stage_clears <= GAUNTLET_STAGES as u32);
    }
    assert!(cleared >= 3, "a Hard bot should clear several stages in total: {cleared}");
}

#[test]
fn the_gauntlet_can_be_won_and_lost() {
    // Won: a Hard bot in the hero seat clears all six stages and the boss.
    let mut b = Brawl::new(Config { seed: 7, mode: Mode::Gauntlet, humans: 1, bots: 0, ..Default::default() });
    let mut ticks = 0;
    while b.phase != Phase::MatchEnd {
        if b.brains[0].is_none() {
            b.brains[0] = Some(Brain::new(Diff::Hard, false, 123));
            b.f[0].human = false;
        }
        // Kept healthy, and every foe one hit from down: the stand-in for a good player only has to reach them.
        b.f[0].hp = b.f[0].max_hp;
        for i in 1..b.n {
            b.f[i].hp = b.f[i].hp.min(1.0);
        }
        b.tick(&idle());
        ticks += 1;
        assert!(ticks < 30 * 60 * 60, "gauntlet never ended at stage {}", b.stage);
    }
    assert_eq!(b.match_winner, 0, "the hero wins (stage {} clears {} lives {})", b.stage, b.stage_clears, b.lives);
    assert_eq!(b.stage_clears, GAUNTLET_STAGES as u32);
    // Lost: a hero who never acts runs out of lives and the match ends with someone else as the winner.
    let mut b = Brawl::new(Config { seed: 7, mode: Mode::Gauntlet, humans: 1, bots: 0, ..Default::default() });
    let mut ticks = 0;
    while b.phase != Phase::MatchEnd {
        b.tick(&idle());
        ticks += 1;
        assert!(ticks < 30 * 60 * 60, "an idle hero should lose");
    }
    assert_ne!(b.match_winner, 0);
    assert!(b.stage_clears < GAUNTLET_STAGES as u32);
}

#[test]
fn gauntlet_stages_escalate_and_end_with_the_boss() {
    let mut last_hp = 0.0;
    for s in 0..GAUNTLET_STAGES {
        let (_, bots, boss) = stage_def(s);
        let total: f32 = bots.iter().map(|(k, _)| k.stats().hp).sum();
        if s == GAUNTLET_STAGES - 1 {
            assert!(boss && bots[0].0 == Kind::KingBomb);
        } else {
            assert!(!boss);
        }
        assert!(total >= last_hp - 0.1 || s == GAUNTLET_STAGES - 1);
        last_hp = total;
    }
    let b = Brawl::new(Config { mode: Mode::Gauntlet, stage: GAUNTLET_STAGES - 1, humans: 1, bots: 0, ..Default::default() });
    assert!(b.f[1].max_hp > 300.0 && b.f[1].kind == Kind::KingBomb);
    assert!(b.f[1].team != b.f[0].team);
}

#[test]
fn allies_do_not_hurt_each_other_in_the_gauntlet() {
    let mut b = Brawl::new(Config { mode: Mode::Gauntlet, stage: 1, humans: 1, bots: 0, ..Default::default() });
    for _ in 0..INTRO_TICKS + 2 {
        b.tick(&idle());
    }
    b.f[1].inv = 0;
    assert!(!b.hit(2, 1, 10.0, [1.0, 0.0], 100.0, 0.0));
    assert!(b.hit(0, 1, 10.0, [1.0, 0.0], 100.0, 0.0));
}

#[test]
fn drops_arrive_from_the_sky_and_are_capped() {
    let mut b = ready(ArenaKind::Bumpers);
    b.item_timer = 1;
    run(&mut b, 3000);
    let live = b.items.iter().filter(|i| i.alive).count();
    assert!(live > 0 && live <= 10 + b.n, "{live}");
}

/// Balance report: Hard vs Normal vs Easy in 1v1 over every arena. `cargo test balance -- --nocapture`.
#[test]
fn balance_report_difficulty_ladder_and_mirror() {
    fn duel(a: Diff, c: Diff, seeds: u64) -> (u32, u32, u32) {
        let (mut aw, mut cw, mut draws) = (0, 0, 0);
        for seed in 0..seeds {
            for (k, arena) in ARENAS.into_iter().enumerate() {
                // Swap seats every other run so seat bias cancels out.
                let swap = (seed + k as u64) % 2 == 1;
                let (d0, d1) = if swap { (c, a) } else { (a, c) };
                let mut cfg = Config { seed: seed * 31 + k as u64, humans: 0, bots: 2, arena, same_kind: Some(Kind::Goomba), rounds_to_win: 1, ..Default::default() };
                cfg.diffs = [Some(d0), Some(d1), None, None];
                let mut b = Brawl::new(cfg);
                let mut ticks = 0;
                while b.phase != Phase::MatchEnd && ticks < 30 * 60 * 8 {
                    b.tick(&idle());
                    ticks += 1;
                }
                let w = b.match_winner;
                if w < 0 {
                    draws += 1;
                } else {
                    let a_won = (w == 0) != swap;
                    if a_won { aw += 1 } else { cw += 1 }
                }
            }
        }
        (aw, cw, draws)
    }
    let hn = duel(Diff::Hard, Diff::Normal, 10);
    let ne = duel(Diff::Normal, Diff::Easy, 10);
    let he = duel(Diff::Hard, Diff::Easy, 10);
    let nn = duel(Diff::Normal, Diff::Normal, 10);
    println!("BALANCE (60 duels each, 6 arenas x 10 seeds, one round to win, same fighter, seats swapped)");
    println!("  Hard   vs Normal: {}-{} ({} draws)", hn.0, hn.1, hn.2);
    println!("  Normal vs Easy  : {}-{} ({} draws)", ne.0, ne.1, ne.2);
    println!("  Hard   vs Easy  : {}-{} ({} draws)", he.0, he.1, he.2);
    println!("  Normal mirror   : {}-{} ({} draws) (seat A vs seat B)", nn.0, nn.1, nn.2);
    assert!(hn.0 > hn.1, "Hard must beat Normal");
    assert!(ne.0 > ne.1, "Normal must beat Easy");
    assert!(he.0 > he.1 * 2, "Hard must crush Easy");
}

/// Four Normal bots, same fighter kind: no seat should dominate. `-- --nocapture` prints the table.
#[test]
fn balance_report_four_way_seat_bias() {
    let mut wins = [0u32; 4];
    let mut matches = 0;
    for seed in 0..8u64 {
        for (k, arena) in ARENAS.into_iter().enumerate() {
            let cfg = Config { seed: seed * 17 + k as u64, humans: 0, bots: 4, arena, same_kind: Some(Kind::Goomba), rounds_to_win: 1, ..Default::default() };
            let mut b = Brawl::new(cfg);
            let mut ticks = 0;
            while b.phase != Phase::MatchEnd && ticks < 30 * 60 * 10 {
                b.tick(&idle());
                ticks += 1;
            }
            if b.match_winner >= 0 {
                wins[b.match_winner as usize] += 1;
            }
            matches += 1;
        }
    }
    println!("FFA seat wins over {matches} four-bot matches: {wins:?}");
    assert!(wins.iter().all(|&w| (w as f32) < matches as f32 * 0.5), "one seat wins too often: {wins:?}");
}

// ---------------------------------------------------------------------------------------------
// Everything that spawns or respawns stays on the playable floor (gems, items, fighters)
// ---------------------------------------------------------------------------------------------

/// Gem positions at rest or in flight must stay over the level's floor, above the void, and never below the lava.
fn assert_gems_in_bounds(b: &Brawl, ctx: &str) {
    for (g, gem) in b.gems.iter().enumerate() {
        if matches!(gem.state, GemState::Spent) {
            continue;
        }
        let p = gem.pos;
        let held = matches!(gem.state, GemState::Held(_));
        assert!(p.iter().all(|v| v.is_finite()), "{ctx}: gem {g} not finite");
        if held {
            continue;
        }
        assert!(b.arena.over_floor(p[0], p[2]), "{ctx}: gem {g} {:?} {p:?} is outside the floor", gem.state);
        assert!(p[1] > -26.0 && p[1] > b.arena.void_y, "{ctx}: gem {g} {:?} {p:?} is below the level", gem.state);
        if b.arena.kind == ArenaKind::Ember {
            assert!(p[1] >= b.arena.lava - 22.0, "{ctx}: gem {g} {p:?} is in the lava (tide {})", b.arena.lava);
        }
    }
}

#[test]
fn every_spot_gems_items_and_fighters_start_on_is_solid_ground_in_all_six_arenas() {
    for kind in ARENAS {
        let a = Arena::build(kind);
        for s in &a.gem_spots {
            assert!(a.valid_spot(*s), "{kind:?}: gem spot {s:?} is not solid ground");
        }
        for s in &a.item_spots {
            assert!(a.valid_spot(*s), "{kind:?}: item spot {s:?} is not solid ground");
        }
        for s in &a.spawns {
            assert!(a.valid_spot([s[0], a.support(s[0], s[1], 1000.0).map_or(f32::NAN, |t| t.0), s[1]]), "{kind:?}: fighter spawn {s:?} is not solid ground");
        }
        // Ember: the rocks hold the gems, so the tide can never swallow one at rest.
        if kind == ArenaKind::Ember {
            assert!(a.gem_spots.iter().all(|s| s[1] > LAVA_HIGH + 20.0), "gem spots must stay dry at high tide");
        }
    }
}

#[test]
fn random_sky_drops_land_on_floor_in_every_arena_for_many_seeds() {
    for kind in ARENAS {
        let a = Arena::build(kind);
        for seed in 0..400u64 {
            let mut rng = Rng::new(seed);
            let p = a.random_drop_spot(&mut rng);
            assert!(a.valid_spot(p), "{kind:?} seed {seed}: drop {p:?}");
            assert!(!a.in_bumper(p[0], p[2], 0.0));
        }
    }
}

#[test]
fn gems_stay_in_bounds_through_bot_matches_on_every_arena_and_seed() {
    for (k, arena) in ARENAS.into_iter().enumerate() {
        for seed in 0..12u64 {
            let mut b = Brawl::new(Config { seed: seed * 31 + k as u64, humans: 0, bots: 3, diff: Diff::Hard, arena, ..Default::default() });
            let ctx = format!("{arena:?} seed {seed}");
            for t in 0..30 * 70 {
                b.tick(&idle());
                assert_gems_in_bounds(&b, &format!("{ctx} tick {t}"));
                for it in b.items.iter().filter(|i| i.alive && i.grounded && i.state == IState::Rest) {
                    assert!(b.arena.over_floor(it.pos[0], it.pos[2]), "{ctx} tick {t}: resting item {:?} {:?} is off the floor", it.kind, it.pos);
                }
                if b.phase == Phase::MatchEnd {
                    break;
                }
            }
        }
    }
}

/// Fighters are knocked about the rim and off it while holding gems: each drop (and the gems flung out)
/// stays inside the level, and the ones that fall off come back on solid ground.
#[test]
fn gems_dropped_at_the_edge_or_off_it_come_back_inside_the_level() {
    for (k, arena) in ARENAS.into_iter().enumerate() {
        for seed in 0..25u64 {
            let mut b = ready_with(arena);
            let mut rng = Rng::new(seed * 977 + k as u64);
            // A spot right on or beyond the rim of a random solid, at a random height.
            let s = b.arena.solids[rng.below(b.arena.solids.len())];
            let (ex, ez) = (s.x + (s.hx + rng.range(-60.0, 260.0)) * if rng.chance(0.5) { 1.0 } else { -1.0 }, s.z + rng.range(-s.hz, s.hz));
            b.f[0].pos = [ex, s.top + rng.range(0.0, 200.0), ez];
            b.give_gems(0, 3 - (seed % 3) as usize);
            b.f[0].pos = [ex, s.top + rng.range(0.0, 200.0), ez];
            let ctx = format!("{arena:?} seed {seed}");
            b.drop_gems(0, seed % 2 == 0);
            for t in 0..30 * 12 {
                b.f[0].pos = [0.0, b.f[0].pos[1].max(0.0), 0.0];
                b.f[0].vel = [0.0; 3];
                b.tick(&idle());
                assert_gems_in_bounds(&b, &format!("{ctx} t{t}"));
            }
        }
    }
}

#[test]
fn a_gem_in_a_chasm_or_the_lava_is_put_back_on_solid_ground() {
    // Bridge: a gem released over the gap.
    let mut b = ready(ArenaKind::Bridge);
    b.gems[0] = Gem { state: GemState::Free, pos: [-350.0, 120.0, 0.0], vel: [0.0; 3], spot: 2, immune: -1, immune_t: 0 };
    for _ in 0..90 {
        b.tick(&idle());
        assert_gems_in_bounds(&b, "bridge gap");
    }
    assert!(b.arena.support(b.gems[0].pos[0], b.gems[0].pos[2], 1000.0).is_some());
    // Ember at high tide, a gem lying on the low floor.
    let mut b = ready(ArenaKind::Ember);
    b.arena.t = 14.0;
    b.gems[1] = Gem { state: GemState::Free, pos: [-640.0, 5.0, 0.0], vel: [0.0; 3], spot: 0, immune: -1, immune_t: 0 };
    for _ in 0..30 * 20 {
        b.tick(&idle());
        assert_gems_in_bounds(&b, "ember tide");
    }
}

// ---------------------------------------------------------------------------------------------
// A casual player against the difficulty levels
// ---------------------------------------------------------------------------------------------

/// A deliberately dumb human: walks at the nearest foe (re-aiming only about three times a second, with a
/// wobble), mashes the hit button when one is close and in front of it, jumps at random, never picks anything
/// up, never uses the power form's buttons and never looks where the edge or the lava is.
struct Novice {
    rng: Rng,
    target: Option<usize>,
    retarget: i16,
    wobble: f32,
}

impl Novice {
    fn new(seed: u64) -> Self {
        Self { rng: Rng::new(seed ^ 0xBEEF), target: None, retarget: 0, wobble: 0.0 }
    }

    fn input(&mut self, b: &Brawl) -> Input {
        let me = &b.f[0];
        let mut inp = Input::default();
        if !me.alive {
            return inp;
        }
        self.retarget -= 1;
        if self.retarget <= 0 || self.target.is_none_or(|t| !b.f[t].alive) {
            self.retarget = 10;
            self.wobble = self.rng.range(-0.5, 0.5);
            self.target = (1..b.n).filter(|&j| b.f[j].alive && b.f[j].team != me.team).min_by(|&x, &y| dist2(pos_of(me), pos_of(&b.f[x])).total_cmp(&dist2(pos_of(me), pos_of(&b.f[y]))));
        }
        let Some(t) = self.target else { return inp };
        let o = &b.f[t];
        let to = [o.pos[0] - me.pos[0], o.pos[2] - me.pos[2]];
        let d = len2(to);
        let (s, c) = self.wobble.sin_cos();
        let dir = norm2(to, [0.0, 0.0]);
        inp.mv = [dir[0] * c - dir[1] * s, dir[0] * s + dir[1] * c];
        let facing = angle_diff(me.yaw, yaw_of(dir)).abs();
        // Mash when roughly in reach and roughly facing: about one press in four.
        if d < 175.0 && facing < 0.9 && matches!(me.act, Act::Idle | Act::Air | Act::Punch(_)) && self.rng.chance(0.25) {
            inp.attack = true;
        }
        if me.grounded && self.rng.chance(0.015) {
            inp.jump = true;
        }
        inp.jump_held = inp.jump || (!me.grounded && me.vel[1] > 0.0);
        inp
    }
}

/// Matches the novice wins out of those played (best of three, one human seat against two bots).
fn novice_win_rate(diff: Diff, per_arena: u64) -> (u32, u32) {
    novice_win_rate_ex(diff, per_arena, false)
}

fn novice_win_rate_ex(diff: Diff, per_arena: u64, bodies_off: bool) -> (u32, u32) {
    let (mut won, mut played) = (0, 0);
    for (k, arena) in ARENAS.into_iter().enumerate() {
        for seed in 0..per_arena {
            let mut b = Brawl::new(Config { seed: seed * 101 + k as u64 * 7 + 1, humans: 1, bots: 2, diff, arena, ..Default::default() });
            b.bodies_off = bodies_off;
            let mut novice = Novice::new(seed * 13 + k as u64);
            let mut ticks = 0;
            while b.phase != Phase::MatchEnd && ticks < 30 * 60 * 14 {
                let mut inputs = idle();
                inputs[0] = novice.input(&b);
                b.tick(&inputs);
                ticks += 1;
            }
            played += 1;
            if b.match_winner == 0 {
                won += 1;
            }
        }
    }
    (won, played)
}

#[test]
fn a_casual_player_beats_easy_bots_most_of_the_time_normal_about_half_and_hard_rarely() {
    let (ew, en) = novice_win_rate(Diff::Easy, 14);
    let (nw, nn) = novice_win_rate(Diff::Normal, 14);
    let (hw, hn) = novice_win_rate(Diff::Hard, 14);
    if std::env::var("BODY_BASELINE").is_ok() {
        let r: Vec<_> = [Diff::Easy, Diff::Normal, Diff::Hard].into_iter().map(|d| novice_win_rate_ex(d, 14, true)).collect();
        eprintln!("NOVICE bodies off {r:?}");
    }
    let rate = |w: u32, n: u32| w as f32 / n as f32;
    println!("NOVICE vs 2 bots, best of three, {en} matches each: Easy {ew}/{en} = {:.0}%, Normal {nw}/{nn} = {:.0}%, Hard {hw}/{hn} = {:.0}%", rate(ew, en) * 100.0, rate(nw, nn) * 100.0, rate(hw, hn) * 100.0);
    // (Easy bots do not start a blow on a reeling human or right after another bot hit them, `hold_fire_on_human`: 83% before.)
    assert!((0.55..=0.96).contains(&rate(ew, en)), "Easy: a novice should win 55-96%, got {:.0}%", rate(ew, en) * 100.0);
    assert!((0.30..=0.60).contains(&rate(nw, nn)), "Normal: a novice should win 30-60%, got {:.0}%", rate(nw, nn) * 100.0);
    assert!(rate(hw, hn) < rate(nw, nn), "Hard must be harder than Normal");
}

// ---------------------------------------------------------------------------------------------
// Playable heroes: Mario, Link, Young Link, Banjo
// ---------------------------------------------------------------------------------------------

fn hero_duel(hero: Hero) -> Brawl {
    let mut cfg = duel_cfg(ArenaKind::Bumpers);
    cfg.hero = hero;
    let mut b = Brawl::new(cfg);
    for _ in 0..INTRO_TICKS + 2 {
        b.tick(&idle());
    }
    b.arena.bumpers.clear();
    b.items = [Item::NONE; MAXI];
    b.item_timer = 100_000;
    for g in b.gems.iter_mut() {
        g.state = GemState::Spent;
    }
    place(&mut b, 0, [0.0, 0.0]);
    place(&mut b, 1, [95.0, 0.0]);
    b.f[0].yaw = yaw_of([1.0, 0.0]);
    b.f[1].yaw = yaw_of([-1.0, 0.0]);
    b
}

#[test]
fn mario_hero_keeps_the_original_numbers() {
    let st = Hero::Mario.style();
    assert_eq!((st.hp, st.speed, st.power, st.weight, st.scale), (100.0, 1.0, 1.0, 1.0, 1.0));
    let blows: Vec<_> = st.combo.iter().map(|b| (b.total, b.hit_at, b.dmg, b.kb, b.up, b.reach)).collect();
    assert_eq!(blows, vec![(9, 3, 6.0, 260.0, 0.0, 105.0), (9, 3, 6.0, 300.0, 60.0, 105.0), (14, 5, 10.0, 640.0, 240.0, 130.0)]);
    assert_eq!((st.dive.speed, st.dive.dmg, st.dive.kb, st.dive.up, st.dive.reach), (1030.0, 9.0, 540.0, 220.0, 90.0));
    assert_eq!((st.pound.radius, st.pound.dmg, st.pound.kb, st.pound.up), (270.0, 13.0, 430.0, 700.0));
    // A default match is a Mario match.
    let b = Brawl::new(duel_cfg(ArenaKind::Bumpers));
    assert_eq!(b.f[0].hero, Hero::Mario);
    assert_eq!(b.f[0].stats().name, "Mario");
    assert_eq!(b.f[0].radius(), RADIUS);
}

#[test]
fn every_hero_has_its_own_body_stats_and_name() {
    let mut names = vec![];
    for h in HEROES {
        let b = hero_duel(h);
        let f = &b.f[0];
        assert_eq!(f.hero, h);
        assert_eq!(f.max_hp, h.style().hp);
        assert_eq!(f.size, h.style().scale);
        assert!((f.radius() - RADIUS * h.style().scale).abs() < 1e-3);
        assert_eq!(b.f[1].hero, Hero::Mario, "the second seat stays Mario");
        names.push(f.stats().name);
    }
    assert_eq!(names, ["Mario", "Link", "Young Link", "Banjo"]);
    // Link is the tall, heavy, slow one; Young Link the small, quick, light one.
    let (l, y, m) = (Hero::Link.style(), Hero::YoungLink.style(), Hero::Mario.style());
    assert!(l.scale > m.scale && l.speed < m.speed && l.weight > m.weight);
    assert!(y.scale < m.scale && y.speed > m.speed && y.weight < m.weight && y.hp < m.hp);
    assert!(l.combo[0].reach > m.combo[0].reach && y.combo[0].total < l.combo[0].total);
    assert!(Hero::Banjo.style().dive.dmg > m.dive.dmg && Hero::Banjo.style().dive.kb > m.dive.kb);
}

#[test]
fn a_link_sword_combo_is_slash_slash_finisher() {
    let mut b = hero_duel(Hero::Link);
    let mut seen = vec![];
    let mut hp_before = b.f[1].hp;
    for t in 0..70 {
        let x0 = b.f[0].pos[0];
        place(&mut b, 1, [x0 + 120.0, 0.0]);
        b.f[1].inv = 0;
        b.f[1].act = Act::Idle;
        let mut inp = idle();
        if t == 0 || t == 6 || t == 18 {
            inp[0].attack = true;
        }
        b.tick(&inp);
        if (b.f[1].hp - hp_before).abs() > 0.001 {
            seen.push(hp_before - b.f[1].hp);
            hp_before = b.f[1].hp;
        }
    }
    assert_eq!(seen.len(), 3, "three blows landed: {seen:?}");
    // The finisher clearly outweighs the slashes (Link's power is 1.0); each blow of the chain hits 8 % harder.
    assert!((seen[0] - 7.0).abs() < 0.01 && (seen[1] - 7.0 * 1.08).abs() < 0.01 && (seen[2] - 12.0 * 1.16).abs() < 0.01, "{seen:?}");
}

#[test]
fn holding_b_after_the_first_slash_spins_the_blade_all_around() {
    let mut b = hero_duel(Hero::Link);
    // The foe stands behind Link: the front slash cannot reach, the spin can.
    let mut spun = false;
    for t in 0..60 {
        place(&mut b, 1, [-110.0, 0.0]);
        b.f[1].inv = 0;
        b.f[1].act = Act::Idle;
        let mut inp = idle();
        inp[0].attack = t == 0;
        inp[0].attack_held = t < 20;
        b.tick(&inp);
        spun |= b.f[0].act == Act::Spin;
    }
    assert!(spun, "B held past the first blow starts the spin");
    assert!(b.f[1].hp < 100.0, "the spin hit the foe behind: {}", b.f[1].hp);
    // A plain tap never spins; Mario has no spin at all.
    let mut m = hero_duel(Hero::Mario);
    for t in 0..40 {
        let mut inp = idle();
        inp[0].attack = t == 0;
        inp[0].attack_held = t < 20;
        m.tick(&inp);
        assert_ne!(m.f[0].act, Act::Spin);
    }
}

#[test]
fn banjos_beak_barge_hits_harder_than_marios_dive() {
    let dive_damage = |h: Hero| {
        let mut b = hero_duel(h);
        place(&mut b, 1, [220.0, 0.0]);
        b.f[0].pos[1] = 150.0;
        b.f[0].grounded = false;
        b.f[0].act = Act::Air;
        b.tick(&press_attack(0));
        assert_eq!(b.f[0].act, Act::Dive);
        run(&mut b, 16);
        100.0 - b.f[1].hp
    };
    let (m, b) = (dive_damage(Hero::Mario), dive_damage(Hero::Banjo));
    assert!(b > m, "banjo {b} vs mario {m}");
    assert!(dive_damage(Hero::Link) > 0.0 && dive_damage(Hero::YoungLink) > 0.0);
}

#[test]
fn light_young_link_flies_further_than_heavy_link_from_the_same_blow() {
    let launch = |h: Hero| {
        let mut b = hero_duel(h);
        b.f[0].hp = 100.0;
        b.hit(0, 1, 5.0, [-1.0, 0.0], 400.0, 100.0);
        b.f[0].vel[0].abs()
    };
    assert!(launch(Hero::YoungLink) > launch(Hero::Mario));
    assert!(launch(Hero::Mario) > launch(Hero::Link));
}

#[test]
fn power_form_works_for_every_hero_and_grows_the_body() {
    for h in HEROES {
        let mut b = hero_duel(h);
        b.give_power(0);
        run(&mut b, 80);
        let f = &b.f[0];
        assert!(f.powered());
        assert!(f.size > h.style().scale * 1.3, "{h:?} grew to {}", f.size);
        // The Nova blast still works for the hero.
        place(&mut b, 1, [150.0, 0.0]);
        let mut inp = idle();
        inp[0].s1 = true;
        b.tick(&inp);
        assert_eq!(b.f[0].act, Act::Nova, "{h:?}");
        run(&mut b, 25);
        assert!(b.f[1].hp < 100.0, "{h:?} nova hurt the foe");
    }
}

#[test]
fn each_hero_is_deterministic_and_the_digests_differ() {
    let run_one = |h: Hero| {
        let mut b = Brawl::new(Config { seed: 21, humans: 0, bots: 3, arena: ArenaKind::Gearworks, hero: h, ..Default::default() });
        for _ in 0..900 {
            b.tick(&idle());
        }
        b.digest()
    };
    let digests: Vec<u64> = HEROES.iter().map(|h| run_one(*h)).collect();
    for h in HEROES {
        assert_eq!(run_one(h), digests[h as usize], "{h:?} is not reproducible");
    }
    for i in 0..4 {
        for j in i + 1..4 {
            assert_ne!(digests[i], digests[j], "{:?} and {:?} played the same match", HEROES[i], HEROES[j]);
        }
    }
}

/// Each hero (seat 0, a Normal bot) against Mario (seat 1, a Normal bot). Seat 0 has a small edge of its own, so the
/// yardstick is Mario in seat 0 (the mirror): a fair hero stays within 15 points of it. `-- --nocapture` prints the table.
#[test]
fn balance_report_every_hero_against_mario() {
    let seat0_rate = |h: Hero| {
        let (mut won, mut played) = (0u32, 0u32);
        for seed in 0..40u64 {
            for (k, arena) in ARENAS.into_iter().enumerate() {
                let mut cfg = Config { seed: seed * 29 + k as u64, humans: 0, bots: 2, arena, same_kind: Some(Kind::Mario), rounds_to_win: 1, hero: h, ..Default::default() };
                cfg.diffs = [Some(Diff::Normal), Some(Diff::Normal), None, None];
                let mut b = Brawl::new(cfg);
                let mut ticks = 0;
                while b.phase != Phase::MatchEnd && ticks < 30 * 60 * 8 {
                    b.tick(&idle());
                    ticks += 1;
                }
                if b.match_winner >= 0 {
                    played += 1;
                    won += (b.match_winner == 0) as u32;
                }
            }
        }
        (won as f32 / played.max(1) as f32, played)
    };
    let (base, n) = seat0_rate(Hero::Mario);
    println!("BALANCE        Mario vs Mario (seat 0 yardstick, {n} decided duels): {:.0}%", base * 100.0);
    for h in [Hero::Link, Hero::YoungLink, Hero::Banjo] {
        let (r, n) = seat0_rate(h);
        println!("BALANCE {:>10} vs Mario (Normal bots, {n} decided duels): {:.0}%", h.name(), r * 100.0);
        assert!((r - base).abs() <= 0.15 && (0.3..=0.7).contains(&r), "{h:?} wins {:.0}% against Mario (yardstick {:.0}%): not viable or dominant", r * 100.0, base * 100.0);
    }
}

#[test]
fn link_clips_follow_the_combo_and_the_spin() {
    use super::super::brawl_hero::link_hint;
    assert_eq!(link_hint(Act::Punch(0), 2).unwrap().clip, "slash");
    assert_eq!(link_hint(Act::Punch(1), 2).unwrap().clip, "slashR");
    assert_eq!(link_hint(Act::Punch(2), 2).unwrap().clip, "finish");
    // Past the swing the recovery clip plays.
    assert_eq!(link_hint(Act::Punch(0), 9).unwrap().clip, "recover");
    assert_eq!(link_hint(Act::Punch(2), 12).unwrap().clip, "finishRecover");
    assert_eq!(link_hint(Act::Spin, 3).unwrap().clip, "spin");
    assert_eq!(link_hint(Act::Dive, 3).unwrap().clip, "flipSlash");
    assert_eq!(link_hint(Act::Pound, 3).unwrap().clip, "jumpSlash");
    // Walking, standing, jumping and being hurt are left to the plain pose logic.
    for a in [Act::Idle, Act::Air, Act::Hurt, Act::Down, Act::Dead] {
        assert!(link_hint(a, 0).is_none(), "{a:?}");
    }
}

#[test]
fn gem_clash_supports_every_character_and_mario_only_modes_say_so() {
    use crate::characters::Character as C;
    use crate::experiments::ExperimentId as E;
    assert_eq!(E::Brawl.supported_characters(), &C::ALL);
    assert_eq!(&C::ALL[..5], &[C::Mario, C::Link, C::YoungLink, C::Banjo, C::Bowser]);
    assert_eq!(E::Kart.supported_characters(), &[C::Mario]);
    for h in HEROES {
        let c = match h {
            Hero::Mario => C::Mario,
            Hero::Link => C::Link,
            Hero::YoungLink => C::YoungLink,
            Hero::Banjo => C::Banjo,
        };
        assert_eq!(Hero::from_character(c), h);
    }
    // Bowser fights with Mario's moves (a skin on Mario).
    assert_eq!(Hero::from_character(C::Bowser), Hero::Mario);
    // So do the Smash fighters (their clips follow the hero's states, `characters::smash::gem_clash_clip`).
    for f in crate::characters::smash::Fighter::ALL {
        assert_eq!(Hero::from_character(C::Smash(f)), Hero::Mario);
    }
}

#[test]
fn a_ground_pound_and_a_shock_wave_warn_first() {
    let mut b = ready(ArenaKind::Bumpers);
    assert!(b.warnings().is_empty(), "nothing wound up yet");
    b.f[0].pos[1] = 300.0;
    b.f[0].grounded = false;
    b.f[0].act = Act::Air;
    let mut inp = idle();
    inp[0].z = true;
    b.tick(&inp);
    assert_eq!(b.f[0].act, Act::PoundWind);
    let w = b.warnings();
    assert_eq!(w.len(), 1);
    assert!(w[0].to.is_none() && w[0].owner == 0 && w[0].radius > 100.0);
    assert!(w[0].pos[1].abs() < 1.0, "a pound's circle lies on the floor under it: {:?}", w[0].pos);
    // The warning fills up as the pound comes down.
    let first = w[0].progress;
    run(&mut b, 6);
    let later = b.warnings();
    assert!(later.first().is_some_and(|l| l.progress > first), "{first} then {later:?}");

    let mut c = ready(ArenaKind::Bumpers);
    c.give_power(0);
    c.f[0].act = Act::Nova;
    c.f[0].act_t = 2;
    let w = c.warnings();
    assert!(w.len() == 1 && w[0].to.is_none() && w[0].radius >= 430.0, "{w:?}");
}

#[test]
fn a_swing_warns_with_a_lane_ahead() {
    let mut b = ready(ArenaKind::Bumpers);
    b.f[0].act = Act::Swing;
    b.f[0].act_t = 1;
    let w = b.warnings();
    assert_eq!(w.len(), 1);
    let to = w[0].to.expect("a lane");
    assert!(to[0] > w[0].pos[0] + 150.0, "the lane runs the way the fighter faces: {:?} -> {to:?}", w[0].pos);
}

#[test]
fn aerial_hits_build_momentum_that_adds_damage_and_fades() {
    let mut b = ready(ArenaKind::Bumpers);
    b.f[0].act = Act::Air;
    b.f[0].grounded = false;
    assert!(b.hit(1, 0, 10.0, [1.0, 0.0], 0.0, 0.0));
    assert_eq!(b.f[0].momentum, 1);
    assert!((b.f[1].hp - 90.0).abs() < 0.01, "the first aerial blow has no bonus yet: {}", b.f[1].hp);
    b.f[1].inv = 0;
    b.f[0].combo_t = 0;
    let before = b.f[1].hp;
    assert!(b.hit(1, 0, 10.0, [1.0, 0.0], 0.0, 0.0));
    assert!((before - b.f[1].hp - 11.0).abs() < 0.01, "one stack adds 10%: {}", before - b.f[1].hp);
    assert_eq!(b.f[0].momentum, 2);
    // Stacks cap, and a grounded blow adds none.
    for _ in 0..5 {
        b.f[1].inv = 0;
        b.f[1].hp = 100.0;
        b.hit(1, 0, 1.0, [1.0, 0.0], 0.0, 0.0);
    }
    assert_eq!(b.f[0].momentum, MOMENTUM_MAX);
    place(&mut b, 0, [0.0, 0.0]);
    b.f[1].inv = 0;
    b.hit(1, 0, 1.0, [1.0, 0.0], 0.0, 0.0);
    assert_eq!(b.f[0].momentum, MOMENTUM_MAX, "a grounded blow keeps the stack but adds none");
    // Three seconds without an aerial blow and it is gone.
    place(&mut b, 1, [900.0, 0.0]);
    run(&mut b, MOMENTUM_TICKS as usize + 2);
    assert_eq!(b.f[0].momentum, 0);
}

#[test]
fn damage_is_booked_by_source() {
    let mut b = ready(ArenaKind::Bumpers);
    b.tick(&press_attack(0));
    run(&mut b, 10);
    assert!(b.f[0].dmg_by[DmgSrc::Moves as usize] > 5.0, "{:?}", b.f[0].dmg_by);
    assert_eq!(b.f[0].dmg_by[DmgSrc::Items as usize], 0.0);
    let total: f32 = b.f[0].dmg_by.iter().sum();
    assert!((total - b.f[0].dmg_dealt).abs() < 0.01, "the breakdown adds up to the damage dealt: {total} vs {}", b.f[0].dmg_dealt);
    b.f[0].act = Act::Nova;
    b.f[1].inv = 0;
    b.hit(1, 0, 5.0, [1.0, 0.0], 0.0, 0.0);
    assert!(b.f[0].dmg_by[DmgSrc::Power as usize] > 0.0);
}

#[test]
fn the_default_arena_exists() {
    assert!(super::super::brawl_region::Region::parse("sand").is_some());
}
