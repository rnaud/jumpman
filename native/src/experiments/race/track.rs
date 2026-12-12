//! Race furniture. The 30 Hz simulation and interpolated meshes share the same trajectories.
use super::*;
use crate::render::to_bevy;
use jumpman_sim::mario_runtime::MarioRuntime;
use jumpman_sim::state::ACT_FLAG_AIR;

#[derive(Clone, Copy, Debug)]
pub(super) enum Feature {
    Boost,
    Rock,
    Swing,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Mark {
    pub h: RailHit,
    pub kind: Feature,
    pub offset: f64,
}
fn local(h: RailHit, along: f64, side: f64, up: f64) -> V3 {
    let [x, y, z] = h.point;
    let [a, b] = h.tangent;
    [x + a * along - b * side, y + up, z + b * along + a * side]
}
fn yaw(h: RailHit) -> f64 {
    h.tangent[0].atan2(h.tangent[1])
}
impl Mark {
    fn angle(self, t: f64) -> f64 {
        (t * 0.076 + self.h.s).sin() * 1.06
    }
    fn pos(self, t: f64) -> V3 {
        match self.kind {
            Feature::Boost => local(self.h, 0., self.offset, 10.),
            Feature::Rock => local(self.h, 0., (t * 0.056 + self.h.s).sin() * 335., 89.),
            Feature::Swing => local(self.h, 0., self.angle(t).sin() * 475., 560. - 475. * self.angle(t).cos()),
        }
    }
    fn contact(self, p: V3, tick: u32) -> bool {
        let [x, y, z] = self.pos(tick as f64);
        let (dx, dz) = (p[0] - x, p[2] - z);
        match self.kind {
            Feature::Boost => {
                let [a, b] = self.h.tangent;
                (dx * a + dz * b).abs() < 173. && (dz * a - dx * b).abs() < 186. && (p[1] - y).abs() < 115.
            }
            _ => dx.hypot(dz) < 115. && p[1] < y + 70. && p[1] + 145. > y - 70.,
        }
    }
}

#[derive(Default)]
pub(super) struct Pace {
    boost: u32,
    slow: u32,
    pub recovery: u32,
    pub last_ground: f64,
    used: u64,
    pass_start: Option<(u32, usize)>,
    cooldown: u32,
    takeoff_until: u32,
    pub missed: Option<f64>,
    pub jumps: u32,
}
impl Pace {
    /// A net gain of two places inside two seconds. A cooldown limits repeated trades.
    pub fn pass(&mut self, tick: u32, place: usize) -> bool {
        if tick < 90 || tick < self.cooldown || self.recovery > 0 {
            return false;
        }
        let (start, from) = *self.pass_start.get_or_insert((tick, place));
        if tick - start > 60 || place > from {
            self.pass_start = Some((tick, place));
        } else if place + 2 <= from {
            self.pass_start = None;
            self.cooldown = tick + 180;
            self.boost = self.boost.max(32);
            return true;
        }
        false
    }
    pub fn meter(&self) -> Option<super::super::arcade_hud::Meter> {
        let (label, frac, color) = if self.slow > 0 {
            ("STAGGER", self.slow as f32 / 24., 0xff7657)
        } else if self.boost > 0 {
            ("BOOST", self.boost as f32 / 52., 0x35fff0)
        } else {
            return None;
        };
        Some(super::super::arcade_hud::Meter {
            label: label.into(),
            frac,
            color: hex(color),
        })
    }
    // Only award the timing bonus for a takeoff over a fresh strip.
    pub fn update(&mut self, m: &mut MarioRuntime, h: RailHit, marks: &[Mark], tick: u32) -> Option<&'static str> {
        let mut call = None;
        self.slow = self.slow.saturating_sub(1);
        self.boost = self.boost.saturating_sub(1);
        let air = m.action & ACT_FLAG_AIR != 0;
        if !air {
            self.last_ground = h.s;
        }
        // A runner who took the normal boost at the centre still gets the back half of the pad to jump.
        if tick > 0 && tick <= self.takeoff_until && air && m.vel[1] > 0. {
            self.takeoff_until = 0;
            self.boost = 52;
            self.jumps += 1;
            call = Some("PERFECT JUMP!");
        }
        for (i, &mark) in marks.iter().enumerate() {
            let flag = 1u64 << i;
            if self.used & flag != 0 || (mark.h.s - h.s).abs() > 440. || !mark.contact(m.pos, tick) {
                continue;
            }
            match mark.kind {
                Feature::Boost => {
                    if m.forward_vel < 12. {
                        continue;
                    }
                    if air && m.vel[1] > 0. {
                        self.boost = 52;
                        self.jumps += 1;
                        call = Some("PERFECT JUMP!");
                    } else if h.s >= mark.h.s || air {
                        self.boost = 32;
                        if !air {
                            self.takeoff_until = tick + 4;
                        }
                        call = Some("BOOST!");
                    } else {
                        continue;
                    }
                }
                _ => {
                    self.slow = 24;
                    self.takeoff_until = 0;
                    self.boost = 0;
                    call = Some("STAGGERED!");
                }
            }
            self.used |= flag;
        }
        if self.slow > 0 {
            m.forward_vel = m.forward_vel.min(8.);
        } else if self.boost > 0 {
            if let Some(d) = super::super::runner::carry_offset(m, 1. + 0.56 * (self.boost as f64 / 10.).min(1.)) {
                m.pos[0] += d[0];
                m.pos[2] += d[2];
            }
        }
        call
    }
    pub fn boosting(&self) -> bool {
        self.boost > 0
    }
    pub fn rescue(&mut self, rail: &RailPath, sky: Option<&Skyline>, pos: V3, h: RailHit) -> Option<RailHit> {
        let loss = h.point[1] - pos[1];
        if loss < 460. || self.recovery > 0 {
            return None;
        }
        let mut s = self.last_ground.min(h.s).max(0.);
        if let Some(f) = sky.and_then(|sky| sky.cut(pos)) {
            self.missed = Some(f.x);
            s = f.begin - 580.;
        }
        self.recovery = 34;
        self.takeoff_until = 0;
        self.pass_start = None;
        self.boost = 0;
        Some(rail.at(s.max(0.)))
    }
}

#[derive(Default)]
pub(super) struct TrackView {
    entities: Vec<Entity>,
    motion: Vec<(Entity, Mark, bool)>,
    platforms: Vec<(Entity, Fork)>,
    pub marks: Vec<Mark>,
}
impl TrackView {
    pub fn clear(&mut self, host: &mut Host) {
        for e in self.entities.drain(..) {
            host.commands.entity(e).despawn();
        }
        *self = Self::default();
    }
    pub fn spawn(&mut self, host: &mut Host, stage: Stage, rail: &RailPath, sky: Option<&Skyline>, lifts: &[(f64, f64)]) {
        let dark = host.lit(hex(0x213052));
        let gold = host.unlit(hex(0xffc23c));
        let white = host.unlit(hex(0xfff9df));
        let aqua = host.unlit(hex(0x00eedc));
        let red = host.unlit(hex(0xff493d));
        let purple = host.unlit(hex(0xc056ff));
        let tile = host.lit(hex(if stage == Stage::Roofs { 0xc55b42 } else { 0x466d91 }));
        let trim = host.lit(hex(if stage == Stage::Roofs { 0xffb457 } else { 0x65d8da }));
        let cube = host.meshes.add(Cuboid::new(1., 1., 1.));
        let mut block = |host: &mut Host, p: V3, size: V3, angle: f64, mat: &Handle<StandardMaterial>| {
            let tf = Transform::from_translation(to_bevy(p))
                .with_rotation(Quat::from_rotation_y(angle as f32))
                .with_scale(Vec3::from_array(size.map(|v| v as f32 * SCALE)));
            let e = host.spawn((Mesh3d(cube.clone()), MeshMaterial3d(mat.clone()), tf));
            self.entities.push(e);
            e
        };
        if let Some(sky) = sky {
            for (i, &s) in sky.roofs.iter().enumerate() {
                let top = Y - 0.35 * i as f64;
                let cut = s.width == 660.;
                let depth = if stage == Stage::Roofs { 2400. } else { 120. };
                block(host, [s.x, top - 42., s.z], [s.length, 80., s.width], 0., &tile);
                block(host, [s.x, top - 80. - depth / 2., s.z], [s.length - 12., depth, s.width - 12.], 0., &dark);
                for side in [-1., 1.] {
                    block(
                        host,
                        [s.x, top + 1., s.z + side * (s.width / 2. - 16.)],
                        [s.length, 5., 32.],
                        0.,
                        if cut { &purple } else { &trim },
                    );
                    if stage == Stage::Roofs && s.length > 2000. {
                        for j in 0..(s.length / 400.) as i32 {
                            let x = s.x - s.length / 2. + 200. + 400. * j as f64;
                            block(host, [x, top - 350., s.z + side * (s.width / 2. - 4.)], [205., 180., 8.], 0., &gold);
                        }
                    }
                }
            }
            // Neighbouring towers with inset windows and rooftop beacons.
            for i in 0..34 {
                let x = i as f64 * 940. - 1100.;
                let z = if i % 2 == 0 { 4150. } else { -4150. };
                let top = Y + ((i * 719) % 2700) as f64 - 1700.;
                block(host, [x, top - 2350., z], [1290., 4700., 1210.], 0., &dark);
                block(host, [x, top, z], [1350., 115., 1270.], 0., &trim);
                if i % 3 == 0 {
                    block(host, [x, top + 240., z], [44., 465., 44.], 0., &dark);
                    block(host, [x, top + 490., z], [90., 76., 90.], 0., &red);
                } else {
                    block(host, [x, top + 180., z], [630., 285., 590.], 0., &tile);
                    block(host, [x, top + 345., z], [690., 68., 640.], 0., &trim);
                }
                for j in 0..4 {
                    block(
                        host,
                        [x, top - 260. - 300. * j as f64, z],
                        [1020., 108., 1220.],
                        0.,
                        if (j + i) % 3 == 0 { &gold } else { &tile },
                    );
                }
            }
            // Three chevrons on the far edge show the next turn before the camera swings around.
            for &f in &sky.forks {
                let dir = f.side;
                for (x, z, angle) in [(f.x - 1800., dir * 2840., 0.), (f.x + 2360., dir * 2250., dir * std::f64::consts::FRAC_PI_2)] {
                    for j in [-1., 0., 1.] {
                        let base = x + j * 220. * angle.cos();
                        let side = z - j * 220. * angle.sin();
                        for d in [-1., 1.] {
                            let e = block(host, [base, Y + 165. + d * 49., side], [152., 43., 36.], angle, &gold);
                            host.commands.entity(e).insert(
                                Transform::from_translation(to_bevy([base, Y + 165. + d * 49., side]))
                                    .with_rotation(Quat::from_rotation_y(angle as f32) * Quat::from_rotation_z(-d as f32 * 0.77))
                                    .with_scale(Vec3::new(152., 43., 36.) * SCALE),
                            );
                        }
                    }
                }

                if let Some((s, y)) = f.platform(0.) {
                    let e = block(
                        host,
                        [s.x, y - 42., s.z],
                        [s.length, 84., s.width],
                        0.,
                        if f.kind == Crossing::Trap { &red } else { &purple },
                    );
                    self.platforms.push((e, f));
                }
                for x in [f.x - 1660., f.x - f.gap() / 2. - 140., f.x + f.gap() / 2. + 140.] {
                    for side in [-1., 1.] {
                        block(host, [x, Y + 12., side * 94.], [44., 14., 230.], side * (-0.66), &purple);
                    }
                }
            }
        }
        let world = host.sim.mario.world.clone();
        let mut mark = |s: f64, kind: Feature, offset: f64| {
            if lifts.iter().any(|&(a, b)| s > a - 850. && s < b + 750.) {
                return;
            }
            let mut h = rail.at(s);
            let floor = world.find_floor(h.point[0], h.point[1] + 220., h.point[2]);
            if floor.surface.is_none() || (floor.height - h.point[1]).abs() > 200. {
                return;
            }
            h.point[1] = floor.height;
            self.marks.push(Mark { h, kind, offset });
        };
        if let Some(sky) = sky {
            for f in &sky.forks {
                mark(f.begin - 2100., Feature::Boost, 0.);
                mark(f.end + 1290., Feature::Swing, 0.);
            }
            mark(rail.total - 2300., Feature::Boost, 0.);
        } else {
            for s in [1750., 5200., rail.total * 0.40, rail.total * 0.62, rail.total * 0.84, rail.total - 1950.] {
                mark(s, Feature::Boost, 0.);
            }
            for t in [0.20, 0.46, 0.71, 0.91] {
                mark(t * rail.total, Feature::Rock, 0.);
            }
            if stage == Stage::Descent {
                for t in [0.075, 0.29, 0.55, 0.77] {
                    mark(t * rail.total, Feature::Rock, 0.);
                }
            }
        }
        let ball = host.meshes.add(Sphere::new(90. * SCALE).mesh().ico(1).unwrap());
        for &m in &self.marks {
            let h = m.h;
            match m.kind {
                Feature::Boost => {
                    block(host, m.pos(0.), [368., 14., 340.], yaw(h), &aqua);
                    block(host, local(h, 0., m.offset, 20.), [332., 10., 330.], yaw(h), &dark);
                    for side in [-1., 1.] {
                        for a in [-100., 0., 100.] {
                            block(host, local(h, a, m.offset + side * 72., 30.), [176., 9., 38.], yaw(h) - side * 0.55, &aqua);
                        }
                    }
                }
                Feature::Rock | Feature::Swing => {
                    let swing = matches!(m.kind, Feature::Swing);
                    for side in [-1., 1.] {
                        let height = if swing { 560. } else { 150. };
                        block(host, local(h, 0., side * 625., height / 2.), [58., height, 58.], yaw(h), &dark);
                        block(host, local(h, 0., side * 625., height), [84., 75., 84.], yaw(h), &red);
                    }
                    if swing {
                        block(host, local(h, 0., 0., 560.), [1275., 55., 55.], yaw(h), &red);
                        let rod = block(host, m.pos(0.), [28., 475., 28.], 0., &gold);
                        self.motion.push((rod, m, true));
                    }
                    let e = host.spawn((
                        Mesh3d(ball.clone()),
                        MeshMaterial3d(if swing { red.clone() } else { dark.clone() }),
                        Transform::default(),
                    ));
                    self.motion.push((e, m, false));
                }
            }
        }
        let h = rail.at(rail.total - 260.);
        for side in [-1., 1.] {
            block(host, local(h, 0., side * 590., 285.), [44., 570., 44.], yaw(h), &gold);
        }
        for i in 0..16 {
            for j in 0..2 {
                block(
                    host,
                    local(h, 0., (i as f64 - 7.5) * 75., 490. + 75. * j as f64),
                    [75., 75., 32.],
                    yaw(h),
                    if (i + j) % 2 == 0 { &white } else { &dark },
                );
            }
        }
    }
    pub fn draw(&self, host: &mut Host, t: f64) {
        for &(e, f) in &self.platforms {
            if let Some((s, y)) = f.platform(t) {
                host.commands
                    .entity(e)
                    .insert(Transform::from_translation(to_bevy([s.x, y - 42., s.z])).with_scale(Vec3::new(s.length as f32, 84., s.width as f32) * SCALE));
            }
        }
        for &(e, m, rod) in &self.motion {
            let p = to_bevy(m.pos(t));
            let tf = if rod {
                let pivot = to_bevy(local(m.h, 0., 0., 560.));
                Transform::from_translation((pivot + p) / 2.)
                    .with_rotation(Quat::from_rotation_arc(Vec3::Y, (pivot - p).normalize()))
                    .with_scale(Vec3::new(28., 475., 28.) * SCALE)
            } else {
                Transform::from_translation(p)
                    .with_rotation(Quat::from_rotation_y(yaw(m.h) as f32) * Quat::from_rotation_z((t * 0.056 + m.h.s).sin() as f32 * 4.))
            };
            host.commands.entity(e).insert(tf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jumping_on_a_pad_earns_more_speed_and_turning_back_cannot_farm_it() {
        let (s, c) = Skyline::build(Stage::Roofs);
        let rail = RailPath::new(&c.route);
        let h = rail.at(1500.);
        let marks = [Mark {
            h,
            kind: Feature::Boost,
            offset: 0.,
        }];
        let run = |jump: bool| {
            let mut body = CrowdMario::new(
                s.world(0),
                jumpman_sim::mario_runtime::SpawnPoint {
                    action: None,
                    pos: [500., Y, 0.],
                    face_yaw: 16384.,
                },
                None,
            );
            let mut pace = Pace::default();
            let mut fired = false;
            for t in 0..110 {
                let press = jump && !fired && body.pos()[0] > 1510.;
                fired |= press;
                body.drive(&DriveInput {
                    yaw: Some(16384.),
                    jump: press,
                    hold_a: fired,
                    ..Default::default()
                });
                let h = rail.nearest(&body.pos(), None, 0);
                pace.update(&mut body.runtime, h, &marks, t);
            }
            assert_eq!(pace.jumps, jump as u32);
            let end = body.pos()[0];
            body.runtime.pos = h.point;
            assert_eq!(pace.update(&mut body.runtime, h, &marks, 111), None);
            end
        };
        assert!(run(true) > run(false) + 180.);
    }
    #[test]
    fn two_quick_passes_give_a_single_burst() {
        let mut p = Pace::default();
        assert!(!p.pass(105, 5));
        assert!(!p.pass(117, 4));
        assert!(p.pass(160, 3));
        assert!(p.boosting());
        assert!(!p.pass(165, 2));
        assert!(!p.pass(166, 1));
    }
    #[test]
    fn a_swing_can_be_avoided_by_timing_the_crossing() {
        let h = RailHit {
            s: 0.,
            point: [0.; 3],
            tangent: [1., 0.],
            index: 0,
        };
        let m = Mark {
            kind: Feature::Swing,
            h,
            offset: 0.,
        };
        assert!(m.contact(h.point, 0));
        assert!(!m.contact(h.point, 20));
        assert!(!m.contact([0., 220., 0.], 0));
    }
}
