//! Local geometry follows the same height field, crossing windows and moving
//! obstacles as the race. Only presentation uses the menu/finish clocks.
use super::*;
use std::f32::consts::{PI, TAU};
#[path = "piste.rs"]
mod piste;
#[path = "scoreboard.rs"]
mod scoreboard;
impl Run {
    pub(super) fn scene(&self, f: &mut Fb, fx: &Fx, s: &mut Scene) {
        let race = &self.race;
        let m = race.m;
        let me = &race.riders[0];
        let z = me.z;
        let base = self.at(me.x, z);
        let lift = me.height();
        let finish = if self.phase == Phase::Finish && race.cleared { (1. - self.celebration / 1.35).clamp(0., 1.) } else { 0. };
        gradient(f, 0, 320, rgb(0x174d94), PAPER);
        s.sky(f, ["ccm", "bitfs", "water", "bbh", "clouds"][m], 0, 320, 160 + (self.camera_x * 32. + z * 0.13) as i32);
        let snow = [rgb(0xddeeff), rgb(0xb27360), rgb(0xffdea0), rgb(0x958cc9), rgb(0xfff7d5)][m];
        let edge = [rgb(0x6591ce), rgb(0x49243c), rgb(0x286452), rgb(0x292443), rgb(0x74c5ee)][m];
        // Look into bends. Keep rising jumps in frame without copying every bump.
        let eye =
            vec3(self.at(self.camera_x, z).x * 0.83 + finish * 3.5, 4.65 + lift * 0.55 + finish, 7.7 + self.pass - finish * 2.);
        let look = self.at(me.x * 0.63, z + 12.) - Vec3::Y * (1.2 - lift * 0.42);
        let aim = look.lerp(base + Vec3::Y * 0.85, finish);
        let roll = if self.phase == Phase::Riding { me.v * 0.028 } else { 0. };
        let mut pose = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
        pose.rotate_local_z(roll);
        s.world.view =
            Some((pose, Projection::Perspective(PerspectiveProjection { fov: self.fov, near: 0.15, far: 200., ..default() })));
        self.piste(s, fx, snow, edge);
        self.obstacles(s, fx);
        for (j, r) in race.riders.iter().enumerate().skip(1) {
            if r.out || !(-1.0..108.).contains(&(r.z - z)) {
                continue;
            }
            let p = self.at(r.x, r.z) + Vec3::Y * (r.height() + 0.16);
            if p.distance(base) < 1.7 {
                continue;
            }
            let spin = if r.air > 0. { TAU * r.spin } else { 0. };
            let yaw = PI + spin + r.v * 0.24;
            s.object([Prop::Penguin, Prop::Goomba, Prop::Boo][j - 1], p + Vec3::Y, 1.9, yaw);
            s.world.solid(
                p,
                vec3(2.1, 0.17, 0.58),
                Quat::from_rotation_y(yaw),
                if r.stun > 0. { ROSE } else { [ROSE, GOLD, ICE][j - 1] },
                "",
            );
        }
        if let Some(&[x, g, h]) = self.ghost.get((race.time * 10.) as usize) {
            let p = self.at(x, g) + Vec3::Y * (0.18 + h);
            if p.distance(base) > 1.8 && (-1.0..100.).contains(&(g - z)) {
                s.object(Prop::Penguin, p + Vec3::Y, 1.6, PI);
                s.world.block(p, vec3(2., 0.2, 0.6), VIOLET);
            }
        }
        let p = base + Vec3::Y * (0.18 + lift);
        let yaw = me.v * 0.2 + if me.air > 0. { TAU * me.spin } else { 0. };
        let rot = Quat::from_rotation_x(-grade(z, m) * 0.72)
            * Quat::from_rotation_y(yaw)
            * Quat::from_rotation_z(-me.v * 0.14 + me.stun * 1.1);
        let deck = if me.stun > 0. { ROSE } else { [GOLD, ICE, VIOLET, rgb(0x98fa52)][self.board] };
        s.world.solid(p, vec3(2.45, 0.17, 0.68), rot, deck, "");
        for side in [-1., 1.] {
            s.world.solid(
                p + rot * vec3(side * 1.26, 0.09, 0.),
                vec3(0.38, 0.16, 0.63),
                rot * Quat::from_rotation_z(side * 0.36),
                INK,
                "",
            );
            s.world.solid(p + rot * vec3(side * 0.92, 0.09, 0.), vec3(0.17, 0.02, 0.66), rot, INK, "");
        }
        if !self.over_gap(z) {
            s.world.block(base + Vec3::Y * 0.046, vec3(1.75, 0.024, 0.42), edge);
        }
        s.actor(
            p + Vec3::Y * 0.075,
            if me.tuck > 0. && me.air == 0. { 1.47 } else { 1.96 },
            rot * Quat::from_rotation_y(2.6),
            if me.air > 0. { 1. - me.air / me.duration } else { 0. },
        );
        // Reproject grounded samples in course space so the grooves stay put through turns.
        let mut last = [me.x, z, lift];
        for &a in self.line.iter().rev().take(64) {
            if last[2] < 0.1 && a[2] < 0.1 && last[1] - a[1] < 5. && !self.over_gap(a[1]) {
                for side in [-0.63, 0.63] {
                    let l = self.at(last[0], last[1]) + vec3(side, 0.045, 0.);
                    let b = self.at(a[0], a[1]) + vec3(side, 0.045, 0.);
                    let dx = Vec3::X * 0.085;
                    s.world.face([l - dx, l + dx, b + dx, b - dx], mix(snow, edge, 0.56), "");
                }
            }
            last = a;
        }
        if self.phase == Phase::Riding && lift < 0.08 && me.speed > 12. {
            for n in 0..if me.v.abs() > 0.42 { 24 } else { 10 } {
                let a = (race.time * 2.9 + n as f32 * 0.385).fract();
                let side = if n % 2 == 0 { 1. } else { -1. };
                let offset = vec3(side * (0.78 + a * 1.6) - me.v * a, 4. * a * (1. - a) * (0.32 + me.v.abs() * 0.5), a * 3.2);
                s.world.block(p + offset, Vec3::splat(0.11 * (1. - a) + 0.035), mix(snow, PAPER, 0.55));
            }
        }
        self.hud(s.world.front(), fx, deck);
    }
}
