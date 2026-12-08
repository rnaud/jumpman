//! Star Swarm's foes find their way to the player round walls, fences, ponds and ledges: a flow field over the walk mask
//! (Dijkstra from the player's cell across a window of cells around him), rebuilt as he moves. Without it a foe walked a
//! straight line at him and slid along whatever stood between, so a player behind a fence, by a wall or on a crate was
//! left alone while his weapons cleared the pile-up on the far side.
use super::swarm_core::WalkMask;

/// Cells per side of the window (100-unit cells: 8,000 units, past the despawn radius on every side).
pub const FLOW_N: i32 = 80;
/// Rebuilt at most this often (ticks) while the player stays in one cell; at once when he leaves it.
const REFRESH_TICKS: u32 = 15;
pub const UNREACHED: u16 = u16::MAX;
/// When the player's own cell is not walkable (he stands on a crate, a step, a ledge or against a wall), the walkable cells
/// this many cells round him are the goal instead: foes path there, then close in as far as the ground lets them.
const PERCH_CELLS: i32 = 3;

#[derive(Clone, Debug)]
pub struct Flow {
    /// Cell of the window's first row and column.
    origin: (i32, i32),
    /// Path cost to the goal per window cell (10 straight, 14 diagonal), [`UNREACHED`] where no path leads.
    cost: Vec<u16>,
    player_cell: (i32, i32),
    built_at: u32,
    built: bool,
    /// Cells with a path to the goal.
    pub reached: usize,
    /// The goal is the walkable ground round a perch, not the player's own cell.
    pub perched: bool,
    heap: std::collections::BinaryHeap<std::cmp::Reverse<(u16, u32)>>,
}

impl Default for Flow {
    fn default() -> Self {
        Self { origin: (0, 0), cost: vec![UNREACHED; (FLOW_N * FLOW_N) as usize], player_cell: (i32::MIN, i32::MIN), built_at: 0, built: false, reached: 0, perched: false, heap: Default::default() }
    }
}

const STEPS: [(i32, i32, u16); 8] = [(1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10), (1, 1, 14), (1, -1, 14), (-1, 1, 14), (-1, -1, 14)];

impl Flow {
    fn index(&self, c: (i32, i32)) -> Option<usize> {
        let (x, z) = (c.0 - self.origin.0, c.1 - self.origin.1);
        (x >= 0 && z >= 0 && x < FLOW_N && z < FLOW_N).then(|| (z * FLOW_N + x) as usize)
    }

    /// Path cost from a cell to the goal ([`UNREACHED`] outside the window or with no path).
    pub fn cost_at(&self, c: (i32, i32)) -> u16 {
        self.index(c).map_or(UNREACHED, |i| self.cost[i])
    }

    pub fn ready(&self) -> bool {
        self.built
    }

    /// Rebuild when the player has moved to another cell or the last build is stale (chunks stream in as he walks).
    pub fn update(&mut self, mask: &WalkMask, player: [f32; 2], tick: u32) {
        let pc = mask.cell_of(player);
        if self.built && pc == self.player_cell && tick.wrapping_sub(self.built_at) < REFRESH_TICKS {
            return;
        }
        self.player_cell = pc;
        self.built_at = tick;
        self.built = true;
        self.origin = (pc.0 - FLOW_N / 2, pc.1 - FLOW_N / 2);
        self.cost.fill(UNREACHED);
        self.heap.clear();
        self.reached = 0;
        self.perched = !mask.cell_ok(pc);
        let ok = |c: (i32, i32)| mask.cell_ok(c);
        if !self.perched {
            let i = self.index(pc).unwrap();
            self.cost[i] = 0;
            self.heap.push(std::cmp::Reverse((0, i as u32)));
        } else {
            for dz in -PERCH_CELLS..=PERCH_CELLS {
                for dx in -PERCH_CELLS..=PERCH_CELLS {
                    let c = (pc.0 + dx, pc.1 + dz);
                    if ok(c) {
                        let i = self.index(c).unwrap();
                        let d = (10 * dx.abs().max(dz.abs())) as u16;
                        self.cost[i] = d;
                        self.heap.push(std::cmp::Reverse((d, i as u32)));
                    }
                }
            }
        }
        while let Some(std::cmp::Reverse((d, i))) = self.heap.pop() {
            let i = i as usize;
            if d > self.cost[i] {
                continue;
            }
            self.reached += 1;
            let c = (self.origin.0 + i as i32 % FLOW_N, self.origin.1 + i as i32 / FLOW_N);
            for (dx, dz, w) in STEPS {
                let n = (c.0 + dx, c.1 + dz);
                let Some(j) = self.index(n) else { continue };
                // No corner cutting: a diagonal needs both straight neighbours open.
                if !ok(n) || (dx != 0 && dz != 0 && (!ok((c.0 + dx, c.1)) || !ok((c.0, c.1 + dz)))) {
                    continue;
                }
                let nd = d.saturating_add(w);
                if nd < self.cost[j] {
                    self.cost[j] = nd;
                    self.heap.push(std::cmp::Reverse((nd, j as u32)));
                }
            }
        }
    }

    /// Can a foe at `p` walk to the player?
    pub fn reachable(&self, mask: &WalkMask, p: [f32; 2]) -> bool {
        self.cost_at(mask.cell_of(p)) != UNREACHED
    }

    /// The way a foe at `p` should head for the player at `player`: `None` when the straight line is as good as the path
    /// (open ground: chase directly), the path is unknown, or the foe has reached the goal; otherwise a unit vector toward the
    /// cheapest neighbouring cell.
    pub fn steer(&self, mask: &WalkMask, p: [f32; 2], player: [f32; 2]) -> Option<[f32; 2]> {
        let c = mask.cell_of(p);
        let here = self.cost_at(c);
        if here == UNREACHED || here == 0 {
            return None;
        }
        // Path nearly as short as the crow flies: the straight chase works (and looks natural, not grid-bound).
        let cell = mask.cell_size();
        let crow = ((p[0] - player[0]).powi(2) + (p[1] - player[1]).powi(2)).sqrt() / cell * 10.0;
        if (here as f32) < crow * 1.08 + 12.0 && !self.perched {
            return None;
        }
        let mut best = (here, c);
        for (dx, dz, _) in STEPS {
            let n = (c.0 + dx, c.1 + dz);
            let v = self.cost_at(n);
            if v < best.0 && (dx == 0 || dz == 0 || (mask.cell_ok((c.0 + dx, c.1)) && mask.cell_ok((c.0, c.1 + dz)))) {
                best = (v, n);
            }
        }
        if best.1 == c {
            return None;
        }
        // Look one more cell ahead along the path so the turn starts early and the walk is less jagged.
        let mut next = best.1;
        let mut nc = best.0;
        for (dx, dz, _) in STEPS {
            let n = (best.1 .0 + dx, best.1 .1 + dz);
            let v = self.cost_at(n);
            if v < nc && (dx == 0 || dz == 0 || (mask.cell_ok((best.1 .0 + dx, best.1 .1)) && mask.cell_ok((best.1 .0, best.1 .1 + dz)))) && mask.line_clear(p, mask.cell_center(n)) {
                nc = v;
                next = n;
            }
        }
        let q = mask.cell_center(next);
        let (dx, dz) = (q[0] - p[0], q[1] - p[1]);
        let l = (dx * dx + dz * dz).sqrt();
        (l > 1.0).then(|| [dx / l, dz / l])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall from z = -1500 to 1500 at x = 500..600, the player at the origin, open ground elsewhere.
    fn walled() -> WalkMask {
        WalkMask::build(3000.0, 100.0, |x, z| !((500.0..600.0).contains(&x) && z.abs() < 1500.0))
    }

    #[test]
    fn a_foe_behind_a_wall_is_led_round_its_end() {
        let m = walled();
        let mut f = Flow::default();
        f.update(&m, [0.0, 0.0], 0);
        assert!(f.reachable(&m, [1000.0, 0.0]));
        // Straight at the player would hit the wall: the path goes round one end (up or down, not toward x = 0).
        let d = f.steer(&m, [1000.0, 0.0], [0.0, 0.0]).expect("a detour");
        assert!(d[1].abs() > 0.7, "heads for an end of the wall: {d:?}");
        // On open ground in front of the wall it chases straight.
        assert!(f.steer(&m, [-800.0, 300.0], [0.0, 0.0]).is_none());
    }

    #[test]
    fn walking_the_field_reaches_the_player() {
        let m = walled();
        let mut f = Flow::default();
        f.update(&m, [0.0, 0.0], 0);
        let mut p = [1000.0f32, 200.0];
        for _ in 0..2000 {
            let to = [-p[0], -p[1]];
            let l = (to[0] * to[0] + to[1] * to[1]).sqrt();
            if l < 60.0 {
                break;
            }
            let d = f.steer(&m, p, [0.0, 0.0]).unwrap_or([to[0] / l, to[1] / l]);
            let next = [p[0] + d[0] * 15.0, p[1] + d[1] * 15.0];
            p = if m.at(next) { next } else if m.at([next[0], p[1]]) { [next[0], p[1]] } else if m.at([p[0], next[1]]) { [p[0], next[1]] } else { p };
        }
        assert!(p[0].hypot(p[1]) < 60.0, "stuck at {p:?}");
    }

    #[test]
    fn a_perch_leads_foes_to_the_ground_round_it() {
        // The player on a 3x3-cell crate: his cell is blocked, the ground round it is the goal.
        let m = WalkMask::build(3000.0, 100.0, |x, z| !(x.abs() < 150.0 && z.abs() < 150.0));
        let mut f = Flow::default();
        f.update(&m, [0.0, 0.0], 0);
        assert!(f.perched && f.reached > 1000);
        assert!(f.reachable(&m, [2000.0, 0.0]));
    }

    #[test]
    fn a_closed_yard_cuts_the_outside_off() {
        // A ring wall round the player: nothing outside it can reach him.
        let m = WalkMask::build(3000.0, 100.0, |x, z| {
            let r = x.hypot(z);
            !(800.0..900.0).contains(&r)
        });
        let mut f = Flow::default();
        f.update(&m, [0.0, 0.0], 0);
        assert!(f.reachable(&m, [300.0, 0.0]) && !f.reachable(&m, [1500.0, 0.0]));
    }
}
