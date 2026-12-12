use super::*;
fn go(g: &mut Dive, fx: &mut Fx, to: Vec2, hz: f32) {
    for _ in 0..(hz * 10.) as usize {
        if fx.end.is_some() || g.pos.distance(to) < 7. {
            return;
        }
        let stick = (to - g.pos).normalize_or_zero();
        g.step(1. / hz, stick, fx);
    }
    panic!("stuck at {:?} heading for {to:?}", g.pos);
}
#[test]
fn each_site_allows_an_unupgraded_round_trip_at_phone_frame_rates() {
    for site in 0..4 {
        for hz in [30., 60., 120.] {
            let mut g = Dive::site(site, Log::default());
            let mut fx = Fx::default();
            let mut path = vec![];
            for h in &g.shelves {
                path.extend([vec2(h.gap, h.y - 43.), vec2(h.gap, h.y + 43.)]);
            }
            for &to in &path {
                go(&mut g, &mut fx, to, hz);
            }
            let bottom = g.bottom();
            go(&mut g, &mut fx, vec2(320., bottom), hz);
            for &to in path.iter().rev() {
                go(&mut g, &mut fx, to, hz);
            }
            go(&mut g, &mut fx, vec2(320., 0.), hz);
            assert_eq!(fx.end, Some(true), "site {site} at {hz} Hz");
            assert!(g.idol && g.book.idols == (1 << site));
            assert_eq!(g.book.pearls, g.cargo);
            assert!(g.book.best[site] > 2000);
        }
    }
}

#[test]
fn turn_back_early_buy_an_upgrade_and_keep_it_after_drowning() {
    let mut g = Dive::site(0, Log { pearls: 9, ..Default::default() });
    let mut fx = Fx::default();
    g.tick(0.05, Input { press: true, origin: Some((200., 150.)), point: Some((200., 210.)), ..Input::default() }, &mut fx);
    go(&mut g, &mut fx, vec2(305., 110.), 60.);
    go(&mut g, &mut fx, vec2(305., 0.), 60.);
    assert_eq!(fx.end, Some(true));
    assert!(!g.idol);
    assert_eq!(g.book.pearls, 10);
    g.restart();
    let capacity = g.capacity;
    let mut fx = Fx::default();
    g.tick(0.05, Input { choice: Some(0), ..Input::default() }, &mut fx);
    assert_eq!(g.book.pearls, 0);
    assert_eq!(g.capacity, capacity + 6.);
    g.air = 0.001;
    g.cargo = 99;
    g.step(1. / 60., Vec2::ZERO, &mut fx);
    assert_eq!(fx.end, Some(false));
    assert_eq!(g.book.pearls, 0);
    assert_eq!(g.book.gear, [1, 0, 0]);
}

#[test]
fn vault_requires_both_keys_and_guardian_commits_to_the_marked_lane() {
    let mut g = Dive::site(2, Log::default());
    let mut fx = Fx::default();
    g.pos = vec2(179., g.bottom());
    for _ in 0..120 {
        g.step(DT, -Vec2::X, &mut fx);
    }
    assert_eq!(g.pos.x, 178.);
    for kind in [Loot::Key, Loot::Key, Loot::Relic, Loot::Star] {
        let item = g.loot.iter().find(|i| !i.taken && i.kind == kind).unwrap();
        g.pos = item.p;
        g.step(DT, Vec2::ZERO, &mut fx);
    }
    assert!(g.relic && g.idol);
    g.attack = 1.25;
    g.step(DT, Vec2::ZERO, &mut fx);
    let x = g.target;
    let air = g.air;
    for _ in 0..110 {
        g.step(DT, Vec2::X, &mut fx);
    }
    assert_eq!(x, g.target);
    for _ in 0..50 {
        g.step(DT, Vec2::ZERO, &mut fx);
    }
    assert_eq!(g.target, 0.);
    assert!(air - g.air < 2.);
}
const DT: f32 = 1. / 120.;
