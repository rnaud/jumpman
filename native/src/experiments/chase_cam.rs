//! A collision-aware chase camera for modes played on a real course (Summit Race, Last Star Standing): it sits behind
//! the player along the way ahead, and when the course's collision is between the player and that spot (Bob-omb
//! Battlefield's cliff walls, the mountain) it tries a few other spots (higher, nearer, swung to a side) and takes the
//! first one with a clear line to the player, else pulls in to just before the hit. The picture never shows the inside
//! of a wall: after smoothing, the line from the player to the eye is checked again and the eye is pulled in to it.
//!
//! Yaws are SM64 angles in radians: the eye sits at `head + (sin yaw, cos yaw) * distance`, so [`ChaseCam::yaw_s16`] is
//! the camera yaw the player's stick is relative to (`StepOverride::camera_yaw`).
use super::CamPose;
use crate::camera::rig::camera_ray;
use bevy::math::DVec3;
use jumpman_sim::collision::CollisionWorld;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug)]
pub struct ChaseParams {
    /// Distance behind and height above the player's head (the head is 120 over the feet).
    pub distance: f64,
    pub height: f64,
    /// The look point: this far ahead of the player along the heading, this high above his feet.
    pub look_ahead: f64,
    pub look_height: f64,
    pub fov: f64,
    /// How fast the yaw swings round to the heading (1/s).
    pub turn: f64,
}

impl Default for ChaseParams {
    fn default() -> Self {
        Self { distance: 820.0, height: 300.0, look_ahead: 420.0, look_height: 110.0, fov: 58.0, turn: 3.0 }
    }
}

/// How far the eye stays off any surface on the line of sight.
const SKIN: f64 = 45.0;

/// Spots tried in order when the preferred one is blocked: (distance scale, extra height, yaw swing in radians).
const SPOTS: [(f64, f64, f64); 8] = [(1.0, 0.0, 0.0), (0.85, 260.0, 0.0), (1.0, 120.0, 0.5), (1.0, 120.0, -0.5), (0.7, 520.0, 0.0), (0.8, 200.0, 1.0), (0.8, 200.0, -1.0), (0.45, 650.0, 0.0)];

fn dir(yaw: f64) -> DVec3 {
    DVec3::new(yaw.sin(), 0.0, yaw.cos())
}

/// Shortest signed difference `b - a` of two angles.
pub fn angle_delta(a: f64, b: f64) -> f64 {
    (b - a + PI).rem_euclid(TAU) - PI
}

/// The clear length of the line from `from` to `to` (the whole length when nothing is in the way).
pub fn clear_length(world: &CollisionWorld, from: DVec3, to: DVec3) -> f64 {
    let d = to - from;
    let len = d.length();
    if len < 1.0 {
        return len;
    }
    camera_ray(world, from, d / len, len).unwrap_or(len)
}

/// The eye for a player whose head is at `head`, camera yaw `yaw`: the first of [`SPOTS`] the player can be seen from,
/// else the one that lets the camera stay furthest out, pulled in to just before the hit.
pub fn clear_spot(world: &CollisionWorld, head: DVec3, yaw: f64, p: &ChaseParams) -> DVec3 {
    let mut best = (f64::NEG_INFINITY, head + DVec3::Y * 200.0);
    for (k, lift, swing) in SPOTS {
        let want = head + dir(yaw + swing) * p.distance * k + DVec3::Y * (p.height + lift);
        let len = want.distance(head);
        let clear = clear_length(world, head, want);
        if clear >= len - 1.0 {
            return lift_off_floor(world, want);
        }
        // Score how much of the preferred framing survives: distance kept, minus a little for height and swing.
        let kept = (clear - SKIN).max(0.0);
        let score = kept - lift * 0.3 - swing.abs() * 150.0;
        if score > best.0 {
            best = (score, head + (want - head) / len * kept.max(60.0));
        }
    }
    lift_off_floor(world, best.1)
}

/// Keep the eye above the ground under it (a slope rising behind the player).
fn lift_off_floor(world: &CollisionWorld, eye: DVec3) -> DVec3 {
    let floor = world.find_floor(eye.x, eye.y + 120.0, eye.z);
    if floor.surface.is_some() && floor.height > eye.y - 60.0 {
        DVec3::new(eye.x, floor.height + 60.0, eye.z)
    } else {
        eye
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ChaseCam {
    pub eye: DVec3,
    pub look: DVec3,
    /// Camera yaw (radians, see the module doc).
    pub yaw: f64,
    ready: bool,
}

impl ChaseCam {
    /// Cut next frame (a respawn, a new race).
    pub fn reset(&mut self) {
        self.ready = false;
    }

    pub fn yaw_s16(&self) -> i32 {
        let s = ((self.yaw / TAU) * 65536.0).round() as i64;
        (s.rem_euclid(65536)) as i32
    }

    /// One frame. `feet` is the player's (interpolated) position, `heading` the SM64 yaw (radians) of the way ahead;
    /// `turn_scale` scales the swing (0 holds the yaw, for a player who is standing still).
    pub fn update(&mut self, world: &CollisionWorld, feet: DVec3, heading: f64, dt: f64, p: &ChaseParams, turn_scale: f64) -> CamPose {
        let head = feet + DVec3::Y * 120.0;
        let behind = heading + PI;
        if !self.ready {
            self.yaw = behind;
        } else {
            let k = 1.0 - (-dt * p.turn * turn_scale).exp();
            self.yaw += angle_delta(self.yaw, behind) * k;
        }
        let want = clear_spot(world, head, self.yaw, p);
        let look = feet + dir(heading) * p.look_ahead + DVec3::Y * p.look_height;
        if !self.ready || self.eye.distance(want) > 4000.0 {
            self.eye = want;
            self.look = look;
            self.ready = true;
        } else {
            // In fast (nothing may hide the player), out gently.
            let nearer = want.distance(head) < self.eye.distance(head) - 1.0;
            let k = 1.0 - (-dt * if nearer { 14.0 } else { 4.0 }).exp();
            self.eye = self.eye.lerp(want, k);
            self.look = self.look.lerp(look, 1.0 - (-dt * 8.0).exp());
        }
        // The smoothed eye must still see the player.
        let len = self.eye.distance(head);
        let clear = clear_length(world, head, self.eye);
        if clear < len - 1.0 {
            self.eye = head + (self.eye - head) / len * (clear - SKIN).max(40.0);
        }
        CamPose { eye: self.eye, look: self.look, up: DVec3::Y, fov: p.fov, near: 10.0, far: 80000.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jumpman_sim::collision::SurfaceOptions;

    /// A floor and a wall 400 units behind the player (south of him, facing north).
    fn walled() -> CollisionWorld {
        let mut w = CollisionWorld::default();
        let o = SurfaceOptions::default();
        w.add_quad([-5000., 0., -5000.], [-5000., 0., 5000.], [5000., 0., 5000.], [5000., 0., -5000.], &o);
        // Wall across z = -400 from the ground to 3000 high, both faces.
        w.add_quad([-5000., 0., -400.], [5000., 0., -400.], [5000., 3000., -400.], [-5000., 3000., -400.], &o);
        w.add_quad([-5000., 0., -400.], [-5000., 3000., -400.], [5000., 3000., -400.], [5000., 0., -400.], &o);
        w.finalize();
        w
    }

    #[test]
    fn an_open_field_keeps_the_preferred_spot() {
        let mut w = CollisionWorld::default();
        w.add_quad([-5000., 0., -5000.], [-5000., 0., 5000.], [5000., 0., 5000.], [5000., 0., -5000.], &SurfaceOptions::default());
        w.finalize();
        let p = ChaseParams::default();
        // Heading north (+z): the camera sits south of the player.
        let eye = clear_spot(&w, DVec3::new(0.0, 120.0, 0.0), PI, &p);
        assert!((eye.z + p.distance).abs() < 1.0 && (eye.y - (120.0 + p.height)).abs() < 1.0, "{eye:?}");
    }

    #[test]
    fn a_wall_behind_the_player_never_hides_him() {
        let w = walled();
        let p = ChaseParams::default();
        let head = DVec3::new(0.0, 120.0, 0.0);
        let eye = clear_spot(&w, head, PI, &p);
        assert!(eye.z > -400.0, "the eye stays in front of the wall: {eye:?}");
        assert!(clear_length(&w, head, eye) >= eye.distance(head) - 1.0, "and sees the player");
        // The smoothed camera, too, frame after frame while it settles.
        let mut cam = ChaseCam::default();
        for _ in 0..60 {
            let pose = cam.update(&w, DVec3::ZERO, 0.0, 1.0 / 60.0, &p, 1.0);
            assert!(pose.eye.z > -400.0, "{:?}", pose.eye);
            assert!(clear_length(&w, head, pose.eye) >= pose.eye.distance(head) - 1.0);
        }
    }

    #[test]
    fn the_stick_yaw_matches_the_view() {
        let mut cam = ChaseCam::default();
        let mut w = CollisionWorld::default();
        w.add_quad([-5000., 0., -5000.], [-5000., 0., 5000.], [5000., 0., 5000.], [5000., 0., -5000.], &SurfaceOptions::default());
        w.finalize();
        // Heading along +x (SM64 yaw 0x4000): the camera sits on -x, its yaw is 0xC000.
        cam.update(&w, DVec3::ZERO, PI / 2.0, 0.016, &ChaseParams::default(), 1.0);
        assert_eq!(cam.yaw_s16(), 0xC000);
        assert!(cam.eye.x < -500.0);
        assert!((angle_delta(0.1, TAU - 0.1) + 0.2).abs() < 1e-9);
    }
}
