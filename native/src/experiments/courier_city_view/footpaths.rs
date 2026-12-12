//! Pedestrian clearance. A sidewalk is a suggestion, never permission to
//! cross a wall. Include scenery that is deliberately soft for the kart.
use super::*;
use cc::Obb;
use std::collections::HashMap;
use std::sync::OnceLock;

const RADIUS: f64 = 78.;
const CELL: f64 = 500.;
#[derive(Clone, Copy)]
struct Block {
    footprint: Obb,
    bottom: f64,
    top: f64,
}
#[derive(Default)]
pub(super) struct Space {
    cells: HashMap<(i32, i32), Vec<Block>>,
}

fn cell(x: f64) -> i32 {
    (x / CELL).floor() as i32
}
fn strip(a: [f64; 2], b: [f64; 2], r: f64) -> Obb {
    let diff = DVec2::from(b) - DVec2::from(a);
    Obb {
        c: [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
        u: diff.try_normalize().unwrap_or(DVec2::X).to_array(),
        hu: diff.length() * 0.5,
        hv: r,
    }
}

pub(super) fn space() -> &'static Space {
    static DATA: OnceLock<Space> = OnceLock::new();
    DATA.get_or_init(|| Space::build(cc::city()))
}

impl Space {
    fn add(&mut self, o: Obb, bottom: f64, top: f64) {
        let [x, z] = o.c;
        let rx = o.hu * o.u[0].abs() + o.hv * o.u[1].abs() + RADIUS + 2.;
        let rz = o.hu * o.u[1].abs() + o.hv * o.u[0].abs() + RADIUS + 2.;
        let b = Block {
            footprint: o,
            bottom,
            top,
        };
        for i in cell(x - rx)..=cell(x + rx) {
            for j in cell(z - rz)..=cell(z + rz) {
                self.cells.entry((i, j)).or_default().push(b);
            }
        }
    }

    fn build(city: &City) -> Self {
        let mut out = Self::default();
        for s in &city.solids {
            // Bound each convex prism in its own orientation. Long, diagonal
            // storefronts must not close off their adjacent sidewalks.
            let u = (DVec2::from(s.ring[1]) - DVec2::from(s.ring[0]))
                .try_normalize()
                .unwrap_or(DVec2::X);
            let v = u.perp();
            let mut lo = DVec2::splat(f64::INFINITY);
            let mut hi = -lo;
            for &p in &s.ring {
                let p = DVec2::from(p);
                let q = DVec2::new(p.dot(u), p.dot(v));
                lo = lo.min(q);
                hi = hi.max(q);
            }
            let c = (lo + hi) * 0.5;
            out.add(
                Obb {
                    c: (u * c.x + v * c.y).to_array(),
                    u: u.to_array(),
                    hu: (hi.x - lo.x) * 0.5,
                    hv: (hi.y - lo.y) * 0.5,
                },
                s.y0,
                s.y1,
            );
        }
        for (walls, r) in [(&city.walls, 80.), (&city.rails, 20.)] {
            for wall in walls {
                out.add(strip(wall.a, wall.b, r), wall.y0, wall.y1);
            }
        }
        for r in &city.ramps {
            out.add(
                Obb {
                    c: r.at,
                    u: r.dir,
                    hu: r.length / 2.,
                    hv: r.width / 2.,
                },
                r.base - 20.,
                r.base + r.height,
            );
        }
        let mut prop = |[x, y, z]: V3, r: f64| {
            out.add(
                Obb {
                    c: [x, z],
                    u: [1., 0.],
                    hu: r,
                    hv: r,
                },
                y - 60.,
                y + 380.,
            )
        };
        for &p in &city.lamps {
            prop(p, 28.);
        }
        for &(p, _) in &city.trees {
            prop(p, 64.);
        }
        for &(p, _) in &city.umbrellas {
            prop(p, 38.);
        }
        for p in &city.decor {
            if p.model.contains("signpost") {
                prop(p.pos, 62.);
            }
        }
        for l in &city.landmarks {
            let [x, z] = [l.stop[0] - 420., l.stop[1]];
            prop([x, city.floor(x, z), z], 20.);
        }
        for [x, z] in streets::CAFE_TABLES {
            prop([x, city.road_y(x, z), z], 95.);
            for h in [-145., 145.] {
                prop([x + h, city.road_y(x + h, z), z], 40.);
            }
        }
        for [x, z] in streets::bus_stops(&cc::Traffic::new(city)) {
            prop([x, city.road_y(x, z), z], 20.);
        }
        for cut in &cc::SHORTCUTS {
            let axis = (DVec2::from(cut.end) - DVec2::from(cut.start))
                .normalize()
                .perp();
            for end in [cut.start, cut.end] {
                for side in [-1., 1.] {
                    let [x, z] = (DVec2::from(end) + axis * cut.half_width * side).to_array();
                    prop([x, city.road_y(x, z), z], 16.);
                }
            }
        }
        for i in [1, 3] {
            let r = &cc::SHORTCUTS[i];
            for n in 0..5 {
                let x = r.start[0] + (r.end[0] - r.start[0]) * n as f64 / 4.;
                for sign in [-1., 1.] {
                    let z = r.start[1] + sign * (r.half_width + 42.);
                    prop([x, city.road_y(x, z), z], 13.);
                }
            }
        }
        out
    }

    fn push(&self, p: DVec2, y: f64) -> Option<DVec2> {
        for b in self.cells.get(&(cell(p.x), cell(p.y)))? {
            if y >= b.top - 3. || y + 215. < b.bottom {
                continue;
            }
            let o = b.footprint;
            let [u, v] = o.local(p.x, p.y);
            let (a, d) = (o.hu + RADIUS - u.abs(), o.hv + RADIUS - v.abs());
            if a > 0. && d > 0. {
                return Some(if a < d {
                    DVec2::from(o.u) * (a + 0.2).copysign(u)
                } else {
                    DVec2::from(o.v()) * (d + 0.2).copysign(v)
                });
            }
        }
        None
    }

    pub(super) fn clear(&self, [x, y, z]: V3) -> bool {
        self.push(DVec2::new(x, z), y).is_none()
    }

    fn fit(&self, city: &City, mut p: DVec2) -> Option<DVec2> {
        for _ in 0..8 {
            let y = city.road_y(p.x, p.y);
            if y <= cc::SEA_LEVEL + 10. {
                return None;
            }
            let Some(d) = self.push(p, y) else {
                return Some(p);
            };
            p += d;
        }
        None
    }

    // A short detour when a lamp, railing or a dodge separates someone from
    // the sidewalk. Use a bounded A* search and join farther down the same path.
    // The stack is consumed from the back as the pedestrian reaches each point.
    pub(super) fn detour(&self, city: &City, from: DVec2, to: DVec2) -> Vec<DVec2> {
        use std::collections::BinaryHeap;
        let mut queue = BinaryHeap::new();
        let mut paths = HashMap::new();
        let origin = (0i32, 0i32);
        let at = |(i, j): (i32, i32)| from + DVec2::new(i as f64, j as f64) * 48.;
        paths.insert(origin, (0, origin));
        queue.push((0, 0, origin));
        let mut best = origin;
        let mut dist = from.distance(to);
        while let Some((_, cost, k)) = queue.pop() {
            if paths[&k].0 < cost {
                continue;
            }
            let p = at(k);
            let d = p.distance(to);
            if d < dist {
                best = k;
                dist = d;
            }
            if d < 55. || paths.len() > 600 {
                break;
            }
            for (i, j) in [
                (-1, -1),
                (-1, 1),
                (1, -1),
                (1, 1),
                (1, 0),
                (-1, 0),
                (0, -1),
                (0, 1),
            ] {
                let next = (k.0 + i, k.1 + j);
                let g = cost + if i == 0 || j == 0 { 48 } else { 68 };
                if paths.get(&next).is_some_and(|&(old, _)| old <= g) {
                    continue;
                }
                let q = at(next);
                if self.slide(city, p, q).distance(q) > 0.1 {
                    continue;
                }
                paths.insert(next, (g, k));
                queue.push((-(g + q.distance(to) as i32), g, next));
            }
        }
        let mut points = Vec::new();
        while best != origin {
            points.push(at(best));
            best = paths[&best].1;
        }
        points
    }

    // Test the entire movement, including crowd separation and kart avoidance.
    // A blocked step slides along the face or stops on the last clear point.
    pub(super) fn slide(&self, city: &City, from: DVec2, to: DVec2) -> DVec2 {
        let delta = (to - from).clamp_length_max(240.);
        let n = (delta.length() / 24.).ceil().max(1.);
        let mut p = from;
        for _ in 0..n as usize {
            let Some(next) = self.fit(city, p + delta / n) else {
                break;
            };
            if p.distance(next) > 30.
                || (city.road_y(next.x, next.y) - city.road_y(p.x, p.y)).abs() > 32.
            {
                break;
            }
            p = next;
        }
        p
    }
}

pub(crate) fn clear(p: V3) -> bool {
    space().clear(p)
}

// Choose a safe side at the kart's elevation. Omit the exit animation if both
// sides are blocked rather than teleporting someone through a shop front.
pub(crate) fn exit(at: V3, yaw: f64, traffic: &cc::Traffic) -> Option<V3> {
    let city = cc::city();
    for angle in [PI / 2., -PI / 2., 2.25, -2.25, PI, 0.] {
        let (dx, dz) = (yaw + angle).sin_cos();
        let mut last = at;
        let ok = (1..=5).all(|i| {
            let x = at[0] + dx * 40. * i as f64;
            let z = at[2] + dz * 40. * i as f64;
            let y = city.floor_near(x, z, at[1]);
            last = [x, y, z];
            (at[1] - y).abs() < 85. && y > cc::SEA_LEVEL + 10. && clear(last)
        });
        if ok
            && !traffic.cars.iter().any(|c| {
                let p = c.pose.pos;
                (p[1] - last[1]).abs() < 220.
                    && (p[0] - last[0]).hypot(p[2] - last[2]) < if c.bus() { 430. } else { 310. }
            })
        {
            return Some(last);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn props_and_walls_block_walkers_and_passenger_exits() {
        let city = cc::city();
        let t = cc::Traffic::new(city);
        for &p in &city.lamps {
            assert!(!clear(p));
        }
        for &(p, _) in &city.trees {
            assert!(!clear(p));
        }
        for &p in &city.lamps {
            let at = [p[0] - 200., p[1], p[2]];
            if !clear(at) {
                continue;
            }
            if let Some(exit) = exit(at, 0., &t) {
                assert!(clear(exit));
                assert!((exit[0] - p[0]).hypot(exit[2] - p[2]) > 100.);
            }
        }
        assert!(exit(city.spawn, 0., &t).is_some());
    }
}
