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
        let clear = |p: &&[f32; 3]| {
            terrain
                .ground(p[0], self.arena.top_y + DROP_HEIGHT, p[2])
                .is_some_and(|g| g.surf == Surf::Solid && (g.y - p[1]).abs() < 60.)
        };
        let crowd = |p: [f32; 3]| self.fighters.iter().skip(1).filter(|f| dist2(f.brain.landing, p) < 1200.).count();
        let Some(&hot) = self.camps.iter().filter(clear).max_by_key(|&&p| crowd(p)) else {
            return;
        };
        let quiet = self
            .camps
            .iter()
            .filter(clear)
            .filter(|&&p| dist2(p, hot) > 1500.)
            .min_by_key(|&&p| crowd(p))
            .copied()
            .unwrap_or(hot);
        self.rules.landings = Some([hot, quiet]);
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
            me.yaw = heading_to(p, [self.arena.cx, 0., self.arena.cz]);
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
        if self.alive <= 2 {
            self.rules.site = None;
            return;
        }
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
                let dmg = self.hit(i, None, [16., 24., 10.][self.rules.map], dir, [24., 12., 7.][self.rules.map], 18., p);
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
