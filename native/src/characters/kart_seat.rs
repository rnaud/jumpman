//! The driving pose in the summoned kart (`kart_anywhere`, Kart Courier) for skeletons that have no sitting clip of
//! their own. Before it, the Smash fighters played their crouch (a squat on the seat; Kirby, Pikachu and Jigglypuff
//! turned side on), Bowser stood up through the kart and both Links rode it like Epona (hunched over the wheel, legs
//! through the floor). Mario keeps SM64's own sitting slide and Banjo his `slideBack`: both already sit.
//!
//! The pose is laid over the character's idle clip (so the head and chest still breathe), after it is sampled and
//! before the bones are drawn:
//! 1. the root joint is turned square to the kart (Smash idles stand three-quarters on to the camera), then the chest,
//!    which is also pitched to sit up under the head;
//! 2. each leg is laid forward along the floor pan, knees a little up, feet tipped back toward the pedals;
//! 3. each arm reaches forward and in, to the wheel;
//! 4. the root joint is moved so the hips sit on the seat, at the model's origin (which the kart view puts on the
//!    seat pan, `kart_anywhere::view::seat_driver`).
//!
//! The limbs are listed per rig in [`SeatRig`] tables (the Smash export numbers its joints, `joint_NN`, differently for
//! every fighter). Each limb lists the joints that end its segments: segment `k` is turned by rotating the parent of
//! `joints[k]` so that `parent -> joints[k]` points along the pose's direction. Directions are in the model's own frame
//! (+z forward, +y up), with x mirrored to each side, so one pose fits every size and shape of driver. Skeletons come
//! in two kinds ([`Skeleton`]): glb scenes as Bevy entities (Smash, Bowser) and Link's limb array.
use bevy::math::Affine3A;
use bevy::prelude::*;

/// One arm or leg: the joints at the far end of each segment, hip / shoulder outward.
#[derive(Clone, Copy, Debug)]
pub struct Limb<'a, J>(pub &'a [J]);

/// The joints a seated pose moves on one skeleton.
#[derive(Clone, Copy, Debug)]
pub struct SeatRig<'a, J> {
    /// Turned square to the kart and moved so the hips sit on the seat (the skeleton's top joint).
    pub root: J,
    /// Holds the arms: turned square to the kart after the root (None: the arms hang off the root).
    pub chest: Option<J>,
    /// A joint in the head: the chest is pitched so the head sits over it, leaning a little into the wheel (None: the
    /// lean is the body's own, as the round fighters').
    pub head: Option<J>,
    pub legs: [Limb<'a, J>; 2],
    pub arms: [Limb<'a, J>; 2],
    /// Hip joint height above the seat as a share of the thigh's length (the seat of the trousers). Round fighters
    /// whose legs hang off the middle of the body (Kirby, Jigglypuff) sit their whole body above it.
    pub cushion: f32,
    /// How far forward of the kart's middle the hips sit, as a share of the thigh (Bowser's shell needs the room).
    pub forward: f32,
}

/// Thigh then shin: knees a little up and out, shins down toward the pedals (x is outward).
const LEG: [Vec3; 2] = [Vec3::new(0.12, 0.3, 1.0), Vec3::new(0.04, -0.5, 1.0)];
/// Upper arm then forearm: forward and down from the shoulder, then in to the wheel (x is outward).
const ARM: [Vec3; 2] = [Vec3::new(0.05, -0.6, 1.0), Vec3::new(-0.4, -0.05, 1.0)];
/// A one-segment arm (Kirby, Pikachu, Jigglypuff): a stub held forward.
const STUB: Vec3 = Vec3::new(0.25, -0.3, 1.0);
/// How far the chest leans toward the wheel (radians from upright), and the most it is pitched to get there.
const LEAN: f32 = 0.15;
const LEAN_MAX: f32 = 1.2;
/// The feet, tipped back from the shin's swing toward the pedals (radians, toes up).
const FOOT_TIP: f32 = 0.45;

/// A skeleton the pose can bend: joints with parents and model-space transforms.
pub trait Skeleton {
    type J: Copy;
    /// The joint whose transform carries `j` (None at the top).
    fn parent(&self, j: Self::J) -> Option<Self::J>;
    /// `j`'s transform in the model's frame.
    fn model(&self, j: Self::J) -> Option<Affine3A>;
    /// `j`'s local transform, rotation and translation only.
    fn local_mut(&mut self, j: Self::J) -> Option<(&mut Quat, &mut Vec3)>;
    /// The model-space transform of `j`'s parent space (identity at the top).
    fn parent_model(&self, j: Self::J) -> Option<Affine3A> {
        match self.parent(j) {
            Some(p) => self.model(p),
            None => Some(Affine3A::IDENTITY),
        }
    }
}

/// Rotate joint `j` by `turn` (a rotation in model space) about its own origin.
fn turn_joint<S: Skeleton>(s: &mut S, j: S::J, turn: Quat) -> Option<()> {
    let (_, prot, _) = s.parent_model(j)?.to_scale_rotation_translation();
    let (rot, _) = s.local_mut(j)?;
    *rot = (prot.inverse() * turn * prot * *rot).normalize();
    Some(())
}

fn pos<S: Skeleton>(s: &S, j: S::J) -> Option<Vec3> {
    s.model(j).map(|a| Vec3::from(a.translation))
}

/// The model-space turn that takes the yaw out of `axis` (a left-right line across the body), never turning it round.
fn square(axis: Vec3) -> Quat {
    let a = if axis.x < 0.0 { -axis } else { axis };
    if a.x.abs() + a.z.abs() < 1e-6 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_y(a.z.atan2(a.x))
}

/// Lay one limb along `dirs` (x outward on `side`). Returns the model-space swing given to the last segment.
fn lay<S: Skeleton>(s: &mut S, limb: &Limb<'_, S::J>, dirs: &[Vec3], side: f32) -> Option<Quat> {
    let mut swing = Quat::IDENTITY;
    for (&end, dir) in limb.0.iter().zip(dirs) {
        let pivot = s.parent(end)?;
        let from = pos(s, end)? - pos(s, pivot)?;
        if from.length_squared() < 1e-10 {
            continue;
        }
        let turn = Quat::from_rotation_arc(from.normalize(), Vec3::new(dir.x * side, dir.y, dir.z).normalize());
        turn_joint(s, pivot, turn)?;
        swing = turn * swing;
    }
    Some(swing)
}

/// Pose a skeleton seated (see the module notes).
pub fn pose<S: Skeleton>(s: &mut S, rig: &SeatRig<'_, S::J>) -> Option<()> {
    let pivot = |s: &S, l: &Limb<'_, S::J>| pos(s, s.parent(*l.0.first()?)?);
    let end = |s: &S, l: &Limb<'_, S::J>| pos(s, *l.0.first()?);
    // The line across a pair of limbs: through their roots, or their first joints where both hang off one point.
    let across = |s: &S, pair: &[Limb<'_, S::J>; 2]| -> Option<Vec3> {
        let roots = pivot(s, &pair[0])? - pivot(s, &pair[1])?;
        let ends = end(s, &pair[0])? - end(s, &pair[1])?;
        Some(if roots.length() < 0.25 * ends.length() { ends } else { roots })
    };
    // Which side a limb is on: its root's, or its first joint's where the roots meet in the middle.
    let side = |s: &S, l: &Limb<'_, S::J>| -> Option<f32> {
        let (r, e) = (pivot(s, l)?, end(s, l)?);
        let x = if r.x.abs() > 0.25 * (e - r).length() { r.x } else { e.x };
        Some(if x < 0.0 { -1.0 } else { 1.0 })
    };
    // 1. Square to the kart: the hips, then the shoulders; sit up.
    let hips = across(s, &rig.legs)?;
    turn_joint(s, rig.root, square(hips))?;
    if let Some(chest) = rig.chest {
        let shoulders = across(s, &rig.arms)?;
        turn_joint(s, chest, square(shoulders))?;
        if let Some(head) = rig.head {
            let up = pos(s, head)? - pos(s, chest)?;
            if up.y.abs() + up.z.abs() > 1e-6 {
                let pitch = (LEAN - up.z.atan2(up.y)).clamp(-LEAN_MAX, LEAN_MAX);
                turn_joint(s, chest, Quat::from_rotation_x(pitch))?;
            }
        }
    }
    // 2-3. The limbs, each to its own side.
    let mut thigh = 0.0;
    for leg in &rig.legs {
        let side = side(s, leg)?;
        thigh += (end(s, leg)? - pivot(s, leg)?).length() * 0.5;
        let swing = lay(s, leg, &LEG, side)?;
        // The foot: back out of the legs' swing, then tipped toes up.
        if let Some(&ankle) = leg.0.last() {
            turn_joint(s, ankle, Quat::from_rotation_x(-FOOT_TIP) * swing.inverse())?;
        }
    }
    for arm in &rig.arms {
        let side = side(s, arm)?;
        let dirs: &[Vec3] = if arm.0.len() == 1 { &[STUB] } else { &ARM };
        lay(s, arm, dirs, side)?;
    }
    // 4. Hips onto the seat: the hip joints' midpoint over the origin (or ahead of it), a cushion up.
    let mid = (pivot(s, &rig.legs[0])? + pivot(s, &rig.legs[1])?) * 0.5;
    let shift = Vec3::new(0.0, thigh * rig.cushion, thigh * rig.forward) - mid;
    let local = s.parent_model(rig.root)?.inverse().transform_vector3(shift);
    *s.local_mut(rig.root)?.1 += local;
    Some(())
}

/// A glb scene's joints as Bevy entities, in the frame of the scene's root entity `body`.
pub struct Entities<'a, 'w, 's, 'w2, 's2> {
    pub body: Entity,
    pub parents: &'a Query<'w, 's, &'static ChildOf>,
    pub tfs: &'a mut Query<'w2, 's2, &'static mut Transform>,
}

impl Skeleton for Entities<'_, '_, '_, '_, '_> {
    type J = Entity;
    fn parent(&self, j: Entity) -> Option<Entity> {
        self.parents.get(j).ok().map(|p| p.parent()).filter(|p| *p != self.body)
    }
    fn model(&self, j: Entity) -> Option<Affine3A> {
        let mut out = Affine3A::IDENTITY;
        let mut at = j;
        for _ in 0..64 {
            if at == self.body {
                return Some(out);
            }
            out = self.tfs.get(at).ok()?.compute_affine() * out;
            at = self.parents.get(at).ok()?.parent();
        }
        None
    }
    fn local_mut(&mut self, j: Entity) -> Option<(&mut Quat, &mut Vec3)> {
        let tf = self.tfs.get_mut(j).ok()?.into_inner();
        Some((&mut tf.rotation, &mut tf.translation))
    }
}

/// Pose a glb scene's skeleton seated: `rig` names its joints, `joint` finds them under `body`. `wrote` holds what the
/// last call wrote, so a frame the animation did not rewrite (the game is paused) is left alone, not bent twice.
pub fn pose_entities(rig: &SeatRig<'static, &'static str>, body: Entity, joint: impl Fn(&str) -> Option<Entity>, parents: &Query<&'static ChildOf>, tfs: &mut Query<&'static mut Transform>, wrote: &mut Vec<(Entity, Transform)>) -> Option<()> {
    if !wrote.is_empty() && wrote.iter().all(|(e, t)| tfs.get(*e).is_ok_and(|now| now == t)) {
        return Some(());
    }
    let find = |l: &Limb<'static, &'static str>| -> Option<Vec<Entity>> { l.0.iter().map(|n| joint(n)).collect() };
    let (legs, arms) = ([find(&rig.legs[0])?, find(&rig.legs[1])?], [find(&rig.arms[0])?, find(&rig.arms[1])?]);
    let opt = |n: Option<&'static str>| -> Option<Option<Entity>> { n.map_or(Some(None), |n| joint(n).map(Some)) };
    let resolved = SeatRig {
        root: joint(rig.root)?,
        chest: opt(rig.chest)?,
        head: opt(rig.head)?,
        legs: [Limb(&legs[0]), Limb(&legs[1])],
        arms: [Limb(&arms[0]), Limb(&arms[1])],
        cushion: rig.cushion,
        forward: rig.forward,
    };
    pose(&mut Entities { body, parents, tfs }, &resolved)?;
    let mut touched = vec![resolved.root];
    touched.extend(resolved.chest);
    for &e in legs.iter().chain(&arms).flatten() {
        touched.push(e);
        touched.extend(parents.get(e).ok().map(|p| p.parent()));
    }
    wrote.clear();
    wrote.extend(touched.into_iter().filter_map(|e| tfs.get(e).ok().map(|t| (e, *t))));
    Some(())
}

/// Link's limb array (`link_pose::pose_limbs`): local rotation and translation per limb, and each limb's parent.
pub struct Limbs<'a> {
    pub local: &'a mut [(Quat, Vec3)],
    pub parent: &'a [Option<usize>],
}

impl Skeleton for Limbs<'_> {
    type J = usize;
    fn parent(&self, j: usize) -> Option<usize> {
        self.parent.get(j).copied().flatten()
    }
    fn model(&self, j: usize) -> Option<Affine3A> {
        let (r, t) = *self.local.get(j)?;
        let own = Affine3A::from_rotation_translation(r, t);
        Some(match self.parent(j) {
            Some(p) => self.model(p)? * own,
            None => own,
        })
    }
    fn local_mut(&mut self, j: usize) -> Option<(&mut Quat, &mut Vec3)> {
        self.local.get_mut(j).map(|(r, t)| (r, t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squaring_takes_the_yaw_out_of_a_body_line_without_turning_it_round() {
        for axis in [Vec3::new(48.0, 0.0, 41.0), Vec3::new(-48.0, 3.0, -41.0), Vec3::new(1.0, 0.0, -0.2), Vec3::X] {
            let a = square(axis) * axis;
            assert!(a.z.abs() < 1e-4 && a.x.abs() > 0.5 * axis.length(), "{axis} -> {a}");
        }
        assert!(square(Vec3::X).angle_between(Quat::IDENTITY) < 1e-6);
        assert!(square(-Vec3::X).angle_between(Quat::IDENTITY) < 1e-6);
    }

    /// A stick figure standing three-quarters on, hunched, arms hanging: the pose sits it in the kart.
    #[test]
    fn a_standing_figure_ends_up_seated_facing_forward() {
        // 0 root (hips height 10), 1 chest, 2 head; legs 3 hip -> 4 knee -> 5 ankle (right), 6 -> 7 -> 8 (left);
        // arms 9 shoulder -> 10 elbow -> 11 wrist (right), 12 -> 13 -> 14 (left). Model +z forward, +x the figure's left.
        let t = |x: f32, y: f32, z: f32| (Quat::IDENTITY, Vec3::new(x, y, z));
        let mut local = vec![
            t(0.0, 10.0, 0.0),
            t(0.0, 2.0, 1.0),
            t(0.0, 4.0, 2.0),
            t(-1.5, 0.0, 0.0),
            t(0.0, -5.0, 0.0),
            t(0.0, -5.0, 0.0),
            t(1.5, 0.0, 0.0),
            t(0.0, -5.0, 0.0),
            t(0.0, -5.0, 0.0),
            t(-2.0, 2.0, 0.0),
            t(0.0, -3.0, 0.0),
            t(0.0, -3.0, 0.0),
            t(2.0, 2.0, 0.0),
            t(0.0, -3.0, 0.0),
            t(0.0, -3.0, 0.0),
        ];
        // Three-quarters on: the whole figure yawed 40 degrees.
        local[0].0 = Quat::from_rotation_y(0.7);
        let parent = [None, Some(0), Some(1), Some(0), Some(3), Some(4), Some(0), Some(6), Some(7), Some(1), Some(9), Some(10), Some(1), Some(12), Some(13)];
        let rig = SeatRig { root: 0, chest: Some(1), head: Some(2), legs: [Limb(&[4, 5]), Limb(&[7, 8])], arms: [Limb(&[10, 11]), Limb(&[13, 14])], cushion: 0.3, forward: 0.0 };
        let mut s = Limbs { local: &mut local, parent: &parent };
        pose(&mut s, &rig).expect("posed");
        let p = |j: usize| pos(&s, j).unwrap();
        // Square: the hips straight across, and the hips on the seat (a cushion up, over the origin).
        let hips = p(6) - p(3);
        assert!(hips.z.abs() < 1e-3 && hips.x > 0.0, "hips {hips}");
        let mid = (p(3) + p(6)) * 0.5;
        assert!((mid - Vec3::new(0.0, 1.5, 0.0)).length() < 1e-3, "hips at {mid}");
        // Legs forward along the floor: knees ahead of the hips and a little up, ankles further ahead, above the floor.
        for (hip, knee, ankle) in [(3, 4, 5), (6, 7, 8)] {
            assert!(p(knee).z > p(hip).z + 4.0 && p(knee).y > p(hip).y, "knee {}", p(knee));
            assert!(p(ankle).z > p(knee).z + 3.0 && p(ankle).y < p(knee).y && p(ankle).y > -1.0, "ankle {}", p(ankle));
            // Each leg on its own side.
            assert_eq!(p(knee).x.signum(), p(hip).x.signum());
        }
        // Sat up: the head over the chest, leaning a little forward. Hands ahead of the shoulders, toward the middle.
        let up = p(2) - p(1);
        assert!((up.z.atan2(up.y) - LEAN).abs() < 1e-3, "lean {up}");
        for (shoulder, wrist) in [(9, 11), (12, 14)] {
            assert!(p(wrist).z > p(shoulder).z + 3.0 && p(wrist).x.abs() < p(shoulder).x.abs(), "wrist {}", p(wrist));
        }
        // Posing again changes nothing (the joints are bent toward fixed directions, not by fixed amounts)
        // except the feet, which are only tipped once per sampled frame.
        let before: Vec<Vec3> = (0..15).filter(|j| *j != 5 && *j != 8).map(p).collect();
        pose(&mut s, &rig).expect("posed again");
        let after: Vec<Vec3> = (0..15).filter(|j| *j != 5 && *j != 8).map(|j| pos(&s, j).unwrap()).collect();
        for (a, b) in before.iter().zip(&after) {
            assert!((*a - *b).length() < 1e-3, "{a} -> {b}");
        }
    }
}
