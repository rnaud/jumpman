//! Arena-specific rules. All timers are simulation ticks, including warning and dodge windows.
use super::*;

pub const MAPS: [(&str, &str, &str); 3] = [
    ("bob", "BATTLEFIELD", "QUAKE"),
    ("castle_grounds", "CASTLE MOAT", "LIGHTNING"),
    ("sl", "SNOWFIELD", "FROST"),
];
pub const BLAST_RADIUS: f32 = 820.;
pub const WARNING: u32 = 4 * TPS;
pub const PRIZE: u32 = 14 * TPS;

#[derive(Default, Debug)]
pub struct ArenaRules {
    pub map: usize,
    pub landings: Option<[[f32; 3]; 2]>,
    pub trail: Option<[[f32; 3]; 3]>,
    pub site: Option<[f32; 3]>,
    pub impact: u32,
    pub prizes: u32,
    pub combo: u32,
    pub best_combo: u32,
    pub combo_until: u32,
    pub dodge_ready: u32,
    pub dash: [f32; 2],
    pub dash_left: u32,
    pub lock: Option<(usize, u32)>,
}
impl Lss {
    pub fn configure(&mut self, map: usize, terrain: &dyn Terrain) {
        self.rules.map = map.min(MAPS.len() - 1);
        let sky = self.arena.top_y + DROP_HEIGHT;
        let clear = |p: [f32; 3], limit: f32| {
            terrain
                .ground(p[0], sky, p[2])
                .is_some_and(|g| g.surf == Surf::Solid && (g.y - p[1]).abs() < limit)
        };
        // A solid point on an icy lip is not enough room to land a crowd.
        // Check the approach from above and both sides of the combat area.
        let mut camps: Vec<_> = self
            .camps
            .iter()
            .copied()
            .filter(|&p| clear(p, 60.))
            .map(|p| {
                let mut room = 0;
                for radius in [180., 420.] {
                    for j in 0..12 {
                        let a = j as f32 * TAU / 12.;
                        let q = [p[0] + radius * a.sin(), p[1], p[2] + radius * a.cos()];
                        if clear(q, radius * 0.5) {
                            room += 1;
                        }
                    }
                }
                let crowd = self.fighters.iter().skip(1).filter(|f| dist2(f.brain.landing, p) < 1200.).count();
                (p, room, crowd)
            })
            .collect();
        let Some(&(hot, _, _)) = camps.iter().max_by_key(|(_, room, crowd)| (*room, *crowd)) else {
            return;
        };
        camps.sort_by_key(|(_, room, crowd)| (std::cmp::Reverse(*room), *crowd));
        let mut options = camps.iter().filter(|(p, _, _)| dist2(*p, hot) > 1500.);
        let mut quiet = options.clone().next().map_or(hot, |c| c.0);
        self.rules.trail = options.find_map(|&(p, _, _)| {
            let path = find_trail(p, hot, terrain, &self.zv.cur)?;
            quiet = p;
            Some(path)
        });
        self.rules.landings = Some([hot, quiet]);
        for f in self.fighters.iter_mut().skip(1) {
            let target = f.brain.landing;
            if !clear(target, 95.) {
                if let Some((p, _, _)) = camps.iter().min_by(|a, b| dist2(target, a.0).total_cmp(&dist2(target, b.0))) {
                    f.brain.landing = *p;
                }
            }
        }
        self.add_pickup(hot, Item::new(Kind::Flower, Rarity::Epic), PickKind::Item);
        for (n, f) in self.fighters.iter_mut().skip(1).take(3).enumerate() {
            let a = n as f32 * TAU / 3.;
            f.pos[0] = hot[0] + 480. * a.sin();
            f.pos[2] = hot[2] + 480. * a.cos();
            f.brain.landing = [hot[0] + 160. * a.sin(), hot[1], hot[2] + 160. * a.cos()];
        }
        self.choose_drop(false);
    }

    pub fn choose_drop(&mut self, quiet: bool) {
        if let Some(camps) = self.rules.landings {
            let p = camps[quiet as usize];
            let me = &mut self.fighters[0];
            me.pos = [p[0], self.arena.top_y + DROP_HEIGHT, p[2]];
            me.brain.landing = p;
            let center = [self.arena.cx, 0., self.arena.cz];
            me.yaw = heading_to(
                p,
                if quiet {
                    self.rules.trail.map_or(center, |path| path[2])
                } else {
                    center
                },
            );
        }
    }

    pub fn dash_step(&mut self, pressed: bool, yaw: f32, terrain: &dyn Terrain) -> Option<[f32; 2]> {
        let f = &mut self.fighters[0];
        if !f.alive || self.over || !f.grounded || f.mode != Mode::Ground || f.mv == Mv::Knock {
            self.rules.dash_left = 0;
            return None;
        }
        let r = &mut self.rules;
        if pressed && self.tick >= r.dodge_ready {
            r.dash = [yaw.sin() * 44., yaw.cos() * 44.];
            r.dash_left = 6;
            r.dodge_ready = self.tick + 2 * TPS;
            f.iframes = f.iframes.max(9);
        }
        if r.dash_left == 0 {
            return None;
        }
        r.dash_left -= 1;
        let p = [f.pos[0] + r.dash[0], f.pos[1] + 60., f.pos[2] + r.dash[1]];
        if dist2(terrain.wall(p), p) > 1.
            || !terrain
                .ground(p[0], p[1], p[2])
                .is_some_and(|g| g.surf == Surf::Solid && (g.y - f.pos[1]).abs() < 55.)
        {
            r.dash_left = 0;
            return None;
        }
        Some(r.dash)
    }

    pub fn assisted_aim(&self, yaw: f32, terrain: &dyn Terrain) -> (f32, Option<usize>) {
        let me = self.player();
        let mut best = (f32::MAX, yaw, None);
        for o in &self.fighters[1..] {
            let d = dist2(me.pos, o.pos);
            if !o.alive || o.mode == Mode::Drop || d > 1600. || (o.pos[1] - me.pos[1]).abs() > 300. {
                continue;
            }
            let err = wrap_pi(heading_to(me.pos, o.pos) - yaw).abs();
            let locked = self.rules.lock.is_some_and(|(i, end)| i == o.id && end > self.tick);
            if !locked && err > 0.78 {
                continue;
            }
            let score = if locked { -1. } else { d + err * 850. };
            if score >= best.0 {
                continue;
            }
            let steps = (d / 80.).ceil() as usize;
            if (1..steps).any(|j| {
                let t = j as f32 / steps as f32;
                let mut p = std::array::from_fn(|i| me.pos[i] + (o.pos[i] - me.pos[i]) * t);
                p[1] += 75.;
                dist2(terrain.wall(p), p) > 1.
            }) {
                continue;
            }
            let lead = (d / 26.).min(9.);
            let to = [o.pos[0] + lead * o.vel[0], o.pos[1], o.pos[2] + lead * o.vel[2]];
            best = (score, heading_to(me.pos, to), Some(o.id));
        }
        (best.1, best.2)
    }

    pub(super) fn arena_tick(&mut self, terrain: &dyn Terrain) {
        if self.tick >= self.rules.combo_until {
            self.rules.combo = 0;
        }
        self.reveal_cache();
        if self.alive <= 2 {
            self.rules.site = None;
            return;
        }
        self.landmark_tick();
        if self.tick % (36 * TPS) == 20 * TPS {
            // Pick a real, walkable fight location with room to escape into the next circle.
            let center = [self.zv.next.x, 0., self.zv.next.z];
            let site = self
                .fighters
                .iter()
                .filter(|f| f.alive && f.grounded && self.zv.cur.contains(f.pos))
                .filter_map(|f| {
                    let [x, y, z] = f.pos;
                    terrain.ground(x, y + 60., z).filter(|g| g.surf == Surf::Solid).map(|g| [x, g.y, z])
                })
                .min_by(|a, b| dist2(*a, center).total_cmp(&dist2(*b, center)));
            self.rules.site = site;
            self.rules.impact = self.tick + WARNING;
        }
        let Some(p) = self.rules.site else { return };
        let t = self.rules.impact;
        if self.tick < t {
            return;
        }
        if self.tick == t {
            self.add_ring([RingKind::Shock, RingKind::Blast, RingKind::Star][self.rules.map], p, BLAST_RADIUS);
            for i in 0..self.fighters.len() {
                let f = &self.fighters[i];
                if !f.alive || dist2(f.pos, p) > BLAST_RADIUS || (f.pos[1] - p[1]).abs() > 420. || (self.rules.map == 0 && !f.grounded) {
                    continue;
                }
                let dir = self.knock_dir(p, f.pos);
                let dmg = self.hit(
                    i,
                    None,
                    [16., 24., 10.][self.rules.map],
                    dir,
                    [24., 12., 7.][self.rules.map],
                    18.,
                    p,
                );
                if dmg > 0. && self.rules.map == 2 {
                    for cd in &mut self.fighters[i].cd {
                        *cd = (*cd).max(2 * TPS);
                    }
                }
            }
            self.add_pickup(p, Item::new(Kind::StarBurst, Rarity::Epic), PickKind::Item);
        } else if self.tick >= t + PRIZE {
            self.rules.site = None;
        } else if let Some(f) = self
            .fighters
            .iter_mut()
            .find(|f| f.alive && f.hp > 0. && f.grounded && dist2(f.pos, p) < 155. && (f.pos[1] - p[1]).abs() < 135.)
        {
            f.star_t = f.star_t.max(3 * TPS);
            f.boost_t = f.boost_t.max(8 * TPS);
            if f.id == 0 {
                self.rules.prizes += 1;
            }
            self.rules.site = None;
            self.add_ring(RingKind::Star, p, 330.);
        }
    }
}

pub const LANDMARKS: [&str; 3] = ["Ember Mill", "Storm Crown", "Frost Spire"];
pub const VENT_RADIUS: f32 = 490.;
pub const VENT_WARNING: u32 = 3 * TPS;

// A short, reversible detour from the quieter camp. Sample every step, including
// walls at body height, and prefer long routes away from the contested landing.
fn find_trail(start: [f32; 3], hot: [f32; 3], terrain: &dyn Terrain, circle: &Circle) -> Option<[[f32; 3]; 3]> {
    let away = heading_to(hot, start);
    for stride in [300., 220., 150.] {
        for i in 0..24 {
            let a = away + (if i % 2 == 0 { 1. } else { -1. }) * ((i + 1) / 2) as f32 * TAU / 24.;
            let mut route = [[0.; 3]; 3];
            let mut y = start[1];
            for j in 1..=18 {
                let d = stride * j as f32 / 6.;
                let (x, z) = (start[0] + d * a.sin(), start[2] + d * a.cos());
                let Some(g) = terrain.ground(x, y + 55., z) else { break };
                let body = [x, g.y + 75., z];
                if g.surf != Surf::Solid || (g.y - y).abs() > 32. || dist2(terrain.wall(body), body) > 1. || !circle.contains(body) {
                    break;
                }
                y = g.y;
                if j % 6 == 0 {
                    route[j / 6 - 1] = [x, y, z];
                }
                if j == 18 {
                    return Some(route);
                }
            }
        }
    }
    None
}

impl Lss {
    fn reveal_cache(&mut self) {
        let Some([_, _, pos]) = self.rules.trail else { return };
        let me = self.player();
        if !me.alive || me.hp <= 0. || !me.grounded || me.mode != Mode::Ground || dist2(pos, me.pos) > 138. || (pos[1] - me.pos[1]).abs() > 85.
        {
            return;
        }
        let kind = [Kind::Quake, Kind::StarBurst, Kind::OneUp][self.rules.map];
        let reward = Item::new(kind, Rarity::Epic);
        let stored = self.give(0, reward);
        if !stored && self.add_pickup(pos, reward, PickKind::Item).is_none() {
            return;
        }
        self.rules.trail = None;
        self.add_pickup(pos, Item::new(Kind::Heart, Rarity::Rare), PickKind::Chest { opened: true });
        self.events.push(Event::Cache { pos, kind, stored });
    }

    // Stagger the hot camp's pulses between the roaming arena strikes.
    pub fn vent(&self) -> Option<([f32; 3], u32)> {
        let center = self.rules.landings?[0];
        let left = (13 * TPS + 18 * TPS - self.tick % (18 * TPS)) % (18 * TPS);
        (self.alive > 2 && self.zv.cur.contains(center) && left <= VENT_WARNING).then_some((center, left))
    }

    fn landmark_tick(&mut self) {
        let Some((p, 0)) = self.vent() else { return };
        let map = self.rules.map;
        self.add_ring([RingKind::Blast, RingKind::Star, RingKind::Shock][map], p, VENT_RADIUS);
        self.events.push(Event::Eruption { pos: p });
        for i in 0..self.fighters.len() {
            let f = &self.fighters[i];
            if !f.alive
                || f.mode != Mode::Ground
                || (f.pos[1] - p[1]).abs() > 260.
                || dist2(f.pos, p) > VENT_RADIUS
                || (map == 0 && !f.grounded)
            {
                continue;
            }
            let dir = self.knock_dir(p, f.pos);
            let damage = self.hit(i, None, [9., 18., 6.][map], dir, [9., 10., 28.][map], [38., 12., 6.][map], p);
            if damage > 0. && map == 2 {
                self.fighters[i].boost_t = 0;
            }
        }
    }
}
