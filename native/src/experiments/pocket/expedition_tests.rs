use super::*;
fn draw(g: &mut Dungeon, fx: &mut Fx, route: &[usize]) {
    for (j, &n) in route.iter().enumerate() {
        let (a, b) = xy(n);
        g.tick(
            0.01,
            Input { point: Some((a as f32, b as f32)), press: j == 0, lift: j + 1 == route.len(), ..Default::default() },
            fx,
        )
    }
    while g.dash {
        g.tick(0.08, Input::default(), fx)
    }
}
#[test]
fn mixing_elements_and_charged_abilities_have_distinct_effects() {
    let mut g = Dungeon::new();
    let mut fx = Fx::default();
    g.tiles.fill(b'.');
    g.tiles[17] = b'r';
    g.tiles[18] = b'b';
    draw(&mut g, &mut fx, &[16, 17]);
    draw(&mut g, &mut fx, &[17, 18]);
    assert_eq!(g.shield, 1);
    fx.hero = Character::Link;
    g.charge = 4;
    g.use_skill(&mut fx);
    assert_eq!(g.shield, 3);
    g.use_skill(&mut fx);
    assert_eq!(g.shield, 3);
    fx.hero = Character::Banjo;
    g.hp = 2;
    g.charge = 4;
    g.use_skill(&mut fx);
    assert_eq!(g.hp, 4);
}
#[test]
fn mixed_foes_require_prism_and_undo_is_free() {
    let mut g = Dungeon::new();
    let mut fx = Fx::default();
    draw(&mut g, &mut fx, &[16, 17, 16]);
    assert_eq!(g.turns, ROOMS[0].par + 5);
    draw(&mut g, &mut fx, &[16, 17, 25]);
    assert_eq!(g.pos, 17);
    g.gear |= 1;
    draw(&mut g, &mut fx, &[17, 18, 10, 2]);
    assert_eq!(g.pos, 2);
}
#[test]
fn doors_require_keys_and_every_floor_can_be_cleared() {
    let mut g = Dungeon::new();
    let mut fx = Fx::default();
    g.pos = 38;
    draw(&mut g, &mut fx, &[38, 39]);
    assert_eq!(g.pos, 38);
    g.load();
    draw(&mut g, &mut fx, &[16, 17, 18, 11, 4, 5, 6, 7]);
    draw(&mut g, &mut fx, &[7, 15, 23, 31, 39]);
    assert!(g.choice);
}

// Tile numbers are in the unreflected layout. Each group is a single trace,
// including the starting square. Walk through the real pointer sampler.
const ROUTES: [&[&[usize]]; 12] = [
    &[&[16, 24, 32, 33, 25], &[25, 16, 17, 18, 11, 4, 5, 6, 7], &[7, 15, 23, 31, 39]],
    &[&[0, 1, 2, 3, 4], &[4, 5, 6, 7, 15, 23], &[23, 31, 30, 38, 37, 36, 35, 34, 33, 24, 32]],
    &[&[16, 8, 0, 1, 2, 3], &[3, 11, 19, 27, 35], &[35, 36, 37, 38, 30], &[30, 23]],
    &[&[32, 24, 16, 8], &[8, 16, 24, 32, 33, 34, 35, 36], &[36, 37, 29], &[29, 21, 13, 5, 6, 7], &[7, 6, 5, 4, 3, 2, 1, 0]],
    &[
        &[4, 3, 2, 1, 0],
        &[0, 8, 16],
        &[16, 24, 32, 33, 34, 35, 36, 29, 21, 22, 23],
        &[23, 15, 7, 6, 14],
        &[14, 21, 29, 37, 38, 39],
    ],
    &[&[16, 8, 1, 2, 3, 11, 19, 20], &[20, 21, 13, 5, 6, 7], &[7, 15, 23], &[23, 31], &[31, 39]],
    &[&[0, 8, 16, 24, 25, 26], &[26, 25, 16, 8, 0, 1, 2, 3], &[21, 13, 5, 6, 7, 15], &[15, 23, 31, 39, 38, 37]],
    &[&[27, 36], &[0, 1, 2, 3], &[3, 2, 1, 0, 8, 16, 24], &[24, 16, 8, 0], &[36, 29, 21, 13, 5, 6, 7], &[7, 15, 23, 31, 39]],
    &[&[0, 1, 2, 3, 11, 19], &[5, 6, 7, 15, 23, 22, 21], &[21, 22, 23, 31, 39, 38], &[38, 37]],
    &[&[0, 1, 2, 3, 4], &[4, 5, 6, 7, 15], &[15, 23, 22, 30, 38, 37, 36, 35], &[35, 34, 33, 32]],
    &[&[28, 37], &[3, 2, 1, 0, 8], &[8, 16, 24], &[24, 16, 8, 0, 1, 2, 3], &[37, 29, 21, 13, 5, 6, 7], &[7, 15, 23, 31, 39]],
    &[&[16, 8, 0, 1, 2, 3, 10, 18], &[18, 19, 27, 35], &[5, 13, 6, 7, 15, 23], &[23, 22, 31, 38], &[38, 39]],
];

fn solve(g: &mut Dungeon, fx: &mut Fx) {
    let room = g.floor;
    let flip = catacombs::orientation(&mut Rng::new(g.seed.wrapping_add(3571 * room as u64)), room);
    for (t, route) in ROUTES[room].iter().enumerate() {
        let path: Vec<_> = route.iter().map(|&j| catacombs::reflect(j, flip)).collect();
        let dest = g.well(*path.last().unwrap());
        assert_eq!(g.pos, path[0]);
        draw(g, fx, &path);
        assert_eq!(g.pos, dest, "room {} trace {} seed {}: {} boss {}", room + 1, t + 1, g.seed, g.message, g.boss);
        assert_ne!(fx.end, Some(false), "died in {} seed {}", room + 1, g.seed);
    }
    assert!(g.choice || fx.end == Some(true), "room {}", room + 1);
    assert!(g.relic && g.keys() == 0 && g.boss == 0);
}

#[test]
fn every_event_allows_no_gear_star_routes_across_rotations() {
    for event in [Event::Descent, Event::Hunt, Event::Daily] {
        for seed in 0..150 {
            let mut g = Dungeon::new();
            let mut fx = Fx::default();
            g.setup(event);
            g.seed = seed;
            g.risk = true;
            g.load();
            for stage in 0..event.length() {
                if stage > 0 {
                    g.tick(0.01, Input { choice: Some(0), ..Default::default() }, &mut fx);
                }
                assert_eq!(g.stage, stage);
                solve(&mut g, &mut fx);
            }
            assert_eq!(fx.end, Some(true));
            assert_eq!(g.gear, 0);
        }
    }
}

#[test]
fn every_room_can_earn_par_without_an_item() {
    for seed in 0..24 {
        for (j, route) in ROUTES.iter().enumerate() {
            let mut g = Dungeon::new();
            g.stage = j;
            g.seed = seed;
            g.load();
            let flip = catacombs::orientation(&mut Rng::new(seed.wrapping_add(3571 * j as u64)), j);
            let short: &[&[usize]] = match j {
                0 => &[&[16, 17, 18, 11, 4, 5, 6, 7], &[7, 15, 23, 31, 39]],
                3 => &[&[32, 33, 34, 35, 36], route[2], route[3], route[4]],
                5 => &[route[0], route[1], route[2], &[23, 31, 39]],
                6 => &[&[0, 1, 2, 3], route[2], route[3]],
                _ => route,
            };
            let mut fx = Fx::default();
            for trace in short {
                let path: Vec<_> = trace.iter().map(|&m| catacombs::reflect(m, flip)).collect();
                draw(&mut g, &mut fx, &path);
            }
            assert_eq!(g.ledger.medals[j] & 5, 5, "par room {} seed {}", j + 1, seed);
        }
    }
}

#[test]
fn forecast_matches_a_chain_blast_without_granting_loot() {
    let mut g = Dungeon::new();
    let mut fx = Fx::default();
    g.tiles.fill(b'.');
    g.tiles[17] = b'!';
    g.tiles[18] = b'!';
    g.tiles[19] = b'%';
    g.tiles[10] = b'b';
    g.tiles[26] = b'r';
    g.tiles[20] = b'G';
    g.path = vec![16];
    for n in 17..=20 {
        g.extend(n, &mut fx);
    }
    assert_eq!(g.path.len(), 5);
    let (predicted, score) = g.forecast(fx.hero);
    assert_eq!((g.gold, g.combo, g.tiles[18], fx.score), (0, 0, b'!', 0));
    assert_eq!((predicted.gold, predicted.combo, predicted.pos), (6, 2, 20));
    g.cancel();
    draw(&mut g, &mut fx, &[16, 17, 18, 19, 20]);
    assert_eq!((g.tiles, g.gold, g.hp, fx.score), (predicted.tiles, predicted.gold, predicted.hp, score));
}

#[test]
fn closed_gate_risk_and_lightning_are_visible_before_commit() {
    let mut g = Dungeon::new();
    let mut fx = Fx::default();
    g.risk = true;
    g.tiles.fill(b'.');
    g.tiles[17] = b'P';
    g.tiles[18] = b'|';
    g.tiles[19] = b'^';
    g.tiles[20] = b'D';
    g.tiles[25] = b'P';
    g.tiles[26] = b'*';
    g.path = vec![16];
    g.extend(17, &mut fx);
    g.extend(18, &mut fx);
    assert_eq!(g.path.len(), 2);
    for j in [25, 18, 19, 20] {
        g.extend(j, &mut fx);
    }
    assert_eq!(g.path.last(), Some(&19));
    assert!(g.forecast(fx.hero).0.hurt);
    g.cancel();
    draw(&mut g, &mut fx, &[16, 17, 25, 26, 18]);
    assert_eq!(g.tiles[18], b'.');
    assert!(g.relic);
    draw(&mut g, &mut fx, &[18, 19, 20]);
    assert!(g.choice);
    assert_eq!((g.shield, g.gold, g.hp), (1, 8, 5));
}

#[test]
fn milestones_persist_but_daily_has_a_level_start() {
    let mut g = Dungeon::new();
    let mut fx = Fx::default();
    g.ledger.medals = [7; 12];
    assert!(g.restart());
    assert_eq!((g.shield, g.charge, g.gold), (1, 4, 6));
    g.setup(Event::Daily);
    let same = g.tiles;
    g.setup(Event::Daily);
    assert_eq!(same, g.tiles);
    assert_eq!((g.shield, g.charge, g.gold), (0, 0, 0));
    g.choice = true;
    g.tick(0.01, Input { choice: Some(2), ..Default::default() }, &mut fx);
    assert!(g.choice && g.stage == 0);
    g.tick(0.01, Input { choice: Some(1), ..Default::default() }, &mut fx);
    assert!(!g.choice && g.stage == 1 && g.risk);
    assert_eq!(g.gear.count_ones(), 1);
}
