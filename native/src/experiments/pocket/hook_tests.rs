use super::*;
#[test]
fn gold_releases_win_with_every_perk_on_moving_and_fixed_courses() {
    for site in 0..4 {
        for perk in 0..6 {
            let mut g = Skyhook::run(site, 0, Book::default());
            g.player.perk = perk;
            let mut fx = Fx::default();
            for _ in 0..15000 {
                let goal = if g.course.spring(g.player.next) { 0.60 } else { 0.47 };
                g.held = g.player.rope.is_none_or(|r| r.angle < goal);
                g.step(&mut fx);
                if fx.end.is_some() {
                    break;
                }
            }
            assert_eq!(fx.end, Some(true), "site {site} with perk {perk}");
            assert_eq!(g.player.fall_count, 0);
            assert!(g.player.shortcuts > 3 && g.player.points > TARGET[site]);
            assert!(g.bots.iter().all(|b| b.next > g.player.next / 2));
        }
    }
}

#[test]
fn holding_forever_or_never_reconnecting_uses_all_three_attempts() {
    for held in [true, false] {
        let mut g = Skyhook::new();
        let mut fx = Fx::default();
        for _ in 0..1500 {
            g.held = held;
            g.step(&mut fx);
            if fx.end.is_some() {
                break;
            }
        }
        assert_eq!(g.player.fall_count, 3);
        assert_eq!(fx.end, Some(false));
    }
}

#[test]
fn trial_replays_only_a_faster_finish_and_retains_it_on_retry() {
    let mut g = Skyhook::run(0, 1, Book::default());
    let mut fx = Fx::default();
    for _ in 0..5000 {
        let goal = if g.course.spring(g.player.next) { 0.6 } else { 0.47 };
        let held = g.player.rope.is_none_or(|r| r.angle < goal);
        g.tick(1. / 60., Input { held, ..Input::default() }, &mut fx);
        if fx.end.is_some() {
            break;
        }
    }
    assert_eq!(fx.end, Some(true));
    let time = g.book.time[0];
    let ghost = g.book.ghost[0].clone();
    assert!((ghost.len() as f32 - time * 10.).abs() < 1.);
    g.restart();
    assert_eq!(g.event, 1);
    g.frames = (time * 120.) as usize + 500;
    g.complete(&mut Fx::default(), true);
    assert_eq!(g.book.ghost[0], ghost);
    assert_eq!(g.book.time[0], time);
}
