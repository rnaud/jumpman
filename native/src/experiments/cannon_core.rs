//! Cannon Shot's engine-free core: a small deterministic 2D rigid-body sim (rotating boxes and circles, gravity,
//! friction, restitution, warm-started sequential impulses, position correction and island sleeping), the game rules on
//! top of it (shots, foes, Bob-omb blasts, breaking blocks, scoring and stars) and the handmade levels.
//!
//! The solver follows the classic "sequential impulses with accumulated, warm-started contact impulses" recipe: box
//! contacts come from a separating-axis test plus edge clipping (two points per face, each keyed by the features that
//! made it, so its impulse carries from one step to the next), circles get one point. Resting stacks are kept still by
//! warm starting, a small penetration slop and sleeping islands: bodies that stay slow together for half a second stop
//! moving until something quick touches them or a blast reaches them.
//!
//! Units are metres, seconds and kilograms; +x is to the right (away from the cannon), +y up, the ground is y = 0.
//! Everything is `f64` and iterated in index order, so the same shots always give the same result.

use std::collections::BTreeMap;

/// One physics step (the game steps the sim twice per 30 Hz tick).
pub const DT: f64 = 1.0 / 60.0;
pub const GRAVITY: f64 = -12.0;
const ITERATIONS: usize = 10;
const ALLOWED_PENETRATION: f64 = 0.01;
const BIAS_FACTOR: f64 = 0.2;
/// Approach speed below which contacts do not bounce.
const BOUNCE_THRESHOLD: f64 = 1.0;
const SLEEP_LINEAR: f64 = 0.08;
const SLEEP_ANGULAR: f64 = 0.12;
const SLEEP_TIME: f64 = 0.5;
/// A body touching a sleeper wakes it when it moves at least this fast (m/s, rim speed included).
const WAKE_SPEED: f64 = 0.35;

/// Below this the shot is over for anything that falls.
pub const KILL_Y: f64 = -4.0;
pub const KILL_X: [f64; 2] = [-12.0, 60.0];

// -------------------------------------------------------------------------------------------------
// Vectors
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f64,
    pub y: f64,
}

pub const fn v2(x: f64, y: f64) -> V2 {
    V2 { x, y }
}

impl V2 {
    pub fn dot(self, o: V2) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: V2) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn abs(self) -> V2 {
        v2(self.x.abs(), self.y.abs())
    }
    pub fn norm(self) -> V2 {
        let l = self.len();
        if l > 1e-12 {
            self * (1.0 / l)
        } else {
            v2(0.0, 1.0)
        }
    }
}

impl std::ops::Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        v2(self.x + o.x, self.y + o.y)
    }
}
impl std::ops::Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        v2(self.x - o.x, self.y - o.y)
    }
}
impl std::ops::Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        v2(-self.x, -self.y)
    }
}
impl std::ops::Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 {
        v2(self.x * k, self.y * k)
    }
}
impl std::ops::AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        self.x += o.x;
        self.y += o.y;
    }
}
impl std::ops::SubAssign for V2 {
    fn sub_assign(&mut self, o: V2) {
        self.x -= o.x;
        self.y -= o.y;
    }
}

/// Scalar x vector (angular velocity crossed with an arm).
fn cross_sv(s: f64, v: V2) -> V2 {
    v2(-s * v.y, s * v.x)
}

/// A rotation matrix by its columns.
#[derive(Clone, Copy, Debug)]
struct Rot {
    c1: V2,
    c2: V2,
}

impl Rot {
    fn new(a: f64) -> Self {
        let (s, c) = a.sin_cos();
        Rot { c1: v2(c, s), c2: v2(-s, c) }
    }
    fn mul(self, v: V2) -> V2 {
        v2(self.c1.x * v.x + self.c2.x * v.y, self.c1.y * v.x + self.c2.y * v.y)
    }
    fn t(self) -> Rot {
        Rot { c1: v2(self.c1.x, self.c2.x), c2: v2(self.c1.y, self.c2.y) }
    }
    fn mul_m(self, o: Rot) -> Rot {
        Rot { c1: self.mul(o.c1), c2: self.mul(o.c2) }
    }
    fn abs(self) -> Rot {
        Rot { c1: self.c1.abs(), c2: self.c2.abs() }
    }
}

// -------------------------------------------------------------------------------------------------
// Bodies
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Material {
    Wood,
    Stone,
    Ice,
}

impl Material {
    pub fn density(self) -> f64 {
        match self {
            Material::Wood => 1.0,
            Material::Stone => 3.0,
            Material::Ice => 1.3,
        }
    }
    pub fn friction(self) -> f64 {
        match self {
            Material::Wood => 0.65,
            Material::Stone => 0.75,
            Material::Ice => 0.12,
        }
    }
    pub fn restitution(self) -> f64 {
        match self {
            Material::Wood => 0.08,
            Material::Stone => 0.04,
            Material::Ice => 0.12,
        }
    }
    /// The velocity change (m/s) one impact must give a block to break it.
    pub fn break_dv(self) -> f64 {
        match self {
            Material::Wood => 6.5,
            Material::Stone => 11.0,
            Material::Ice => 3.6,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Material::Wood => "wood",
            Material::Stone => "stone",
            Material::Ice => "ice",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FoeKind {
    Goomba,
    Bobomb,
}

impl FoeKind {
    pub fn radius(self) -> f64 {
        match self {
            FoeKind::Goomba => 0.42,
            FoeKind::Bobomb => 0.36,
        }
    }
    /// The velocity change (m/s) one impact must give the foe to defeat it.
    pub fn kill_dv(self) -> f64 {
        match self {
            FoeKind::Goomba => 4.0,
            FoeKind::Bobomb => 3.5,
        }
    }
    pub fn mass(self) -> f64 {
        match self {
            FoeKind::Goomba => 0.7,
            FoeKind::Bobomb => 0.8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The ground and fixed ledges.
    Static,
    /// A platform that moves on a fixed path (`Path`).
    Platform,
    Block(Material),
    Foe(FoeKind),
    Mario,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Box { hw: f64, hh: f64 },
    Circle { r: f64 },
}

impl Shape {
    /// Radius of the bounding circle.
    pub fn extent(self) -> f64 {
        match self {
            Shape::Box { hw, hh } => hw.hypot(hh),
            Shape::Circle { r } => r,
        }
    }
}

/// A moving platform's path: `centre + amp * sin(omega * t + phase)` on each axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    pub centre: V2,
    pub amp: V2,
    pub period: f64,
    pub phase: f64,
}

impl Path {
    pub fn at(&self, t: f64) -> (V2, V2) {
        let w = std::f64::consts::TAU / self.period;
        let s = (w * t + self.phase).sin();
        let c = (w * t + self.phase).cos();
        (self.centre + v2(self.amp.x * s, self.amp.y * s), v2(self.amp.x * w * c, self.amp.y * w * c))
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    pub kind: Kind,
    pub shape: Shape,
    pub pos: V2,
    pub angle: f64,
    pub vel: V2,
    pub w: f64,
    pub mass: f64,
    inv_mass: f64,
    inv_i: f64,
    pub friction: f64,
    pub restitution: f64,
    pub alive: bool,
    pub sleeping: bool,
    sleep_t: f64,
    pub path: Option<Path>,
    /// Where the level placed it (after settling), for "knocked down".
    pub home: V2,
    pub home_angle: f64,
    /// Touched something this step (rolling resistance for circles).
    touching: bool,
}

impl Body {
    fn new(kind: Kind, shape: Shape, pos: V2, angle: f64, mass: f64, friction: f64, restitution: f64) -> Self {
        let dynamic = matches!(kind, Kind::Block(_) | Kind::Foe(_) | Kind::Mario);
        let (inv_mass, inv_i) = if dynamic {
            let i = match shape {
                Shape::Box { hw, hh } => mass * ((2.0 * hw).powi(2) + (2.0 * hh).powi(2)) / 12.0,
                Shape::Circle { r } => 0.5 * mass * r * r,
            };
            (1.0 / mass, 1.0 / i)
        } else {
            (0.0, 0.0)
        };
        Body { kind, shape, pos, angle, vel: V2::default(), w: 0.0, mass, inv_mass, inv_i, friction, restitution, alive: true, sleeping: false, sleep_t: 0.0, path: None, home: pos, home_angle: angle, touching: false }
    }
    pub fn dynamic(&self) -> bool {
        self.inv_mass > 0.0
    }
    /// Inverse mass and inertia as the solver sees them (sleepers and fixed bodies do not move).
    fn eff(&self) -> (f64, f64) {
        if self.dynamic() && !self.sleeping {
            (self.inv_mass, self.inv_i)
        } else {
            (0.0, 0.0)
        }
    }
    fn speed(&self) -> f64 {
        self.vel.len() + self.w.abs() * self.shape.extent()
    }
    fn aabb(&self) -> (V2, V2) {
        match self.shape {
            Shape::Circle { r } => (self.pos - v2(r, r), self.pos + v2(r, r)),
            Shape::Box { hw, hh } => {
                let (s, c) = self.angle.sin_cos();
                let ex = (c * hw).abs() + (s * hh).abs();
                let ey = (s * hw).abs() + (c * hh).abs();
                (self.pos - v2(ex, ey), self.pos + v2(ex, ey))
            }
        }
    }
    /// The four corners of a box (or the circle's bounding square), for drawing and tests.
    pub fn corners(&self) -> [V2; 4] {
        let (hw, hh) = match self.shape {
            Shape::Box { hw, hh } => (hw, hh),
            Shape::Circle { r } => (r, r),
        };
        let r = Rot::new(self.angle);
        [v2(-hw, -hh), v2(hw, -hh), v2(hw, hh), v2(-hw, hh)].map(|p| self.pos + r.mul(p))
    }
}

// -------------------------------------------------------------------------------------------------
// Contacts
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct Contact {
    pos: V2,
    normal: V2,
    sep: f64,
    key: u32,
    pn: f64,
    pt: f64,
    mass_n: f64,
    mass_t: f64,
    bias: f64,
}

#[derive(Clone, Debug)]
struct Arbiter {
    c: [Contact; 2],
    n: usize,
    friction: f64,
    restitution: f64,
    /// Fastest approach speed over the contacts at the start of this step (impacts).
    approach: f64,
}

const NO_EDGE: u8 = 0;
const EDGE1: u8 = 1;
const EDGE2: u8 = 2;
const EDGE3: u8 = 3;
const EDGE4: u8 = 4;

#[derive(Clone, Copy, Debug, Default)]
struct Feature {
    in1: u8,
    out1: u8,
    in2: u8,
    out2: u8,
}

impl Feature {
    fn key(self) -> u32 {
        (self.in1 as u32) | (self.out1 as u32) << 8 | (self.in2 as u32) << 16 | (self.out2 as u32) << 24
    }
    fn flip(&mut self) {
        std::mem::swap(&mut self.in1, &mut self.in2);
        std::mem::swap(&mut self.out1, &mut self.out2);
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ClipV {
    v: V2,
    fp: Feature,
}

fn clip_segment(v_in: [ClipV; 2], normal: V2, offset: f64, clip_edge: u8) -> (usize, [ClipV; 2]) {
    let mut out = [ClipV::default(); 2];
    let mut n = 0;
    let d0 = normal.dot(v_in[0].v) - offset;
    let d1 = normal.dot(v_in[1].v) - offset;
    if d0 <= 0.0 {
        out[n] = v_in[0];
        n += 1;
    }
    if d1 <= 0.0 {
        out[n] = v_in[1];
        n += 1;
    }
    if d0 * d1 < 0.0 && n < 2 {
        let t = d0 / (d0 - d1);
        out[n].v = v_in[0].v + (v_in[1].v - v_in[0].v) * t;
        if d0 > 0.0 {
            out[n].fp = v_in[0].fp;
            out[n].fp.in1 = clip_edge;
            out[n].fp.in2 = NO_EDGE;
        } else {
            out[n].fp = v_in[1].fp;
            out[n].fp.out1 = clip_edge;
            out[n].fp.out2 = NO_EDGE;
        }
        n += 1;
    }
    (n, out)
}

fn incident_edge(h: V2, pos: V2, rot: Rot, normal: V2) -> [ClipV; 2] {
    let n = -(rot.t().mul(normal));
    let a = n.abs();
    let mut c = [ClipV::default(); 2];
    if a.x > a.y {
        if n.x > 0.0 {
            c[0].v = v2(h.x, -h.y);
            c[0].fp.in2 = EDGE3;
            c[0].fp.out2 = EDGE4;
            c[1].v = v2(h.x, h.y);
            c[1].fp.in2 = EDGE4;
            c[1].fp.out2 = EDGE1;
        } else {
            c[0].v = v2(-h.x, h.y);
            c[0].fp.in2 = EDGE1;
            c[0].fp.out2 = EDGE2;
            c[1].v = v2(-h.x, -h.y);
            c[1].fp.in2 = EDGE2;
            c[1].fp.out2 = EDGE3;
        }
    } else if n.y > 0.0 {
        c[0].v = v2(h.x, h.y);
        c[0].fp.in2 = EDGE4;
        c[0].fp.out2 = EDGE1;
        c[1].v = v2(-h.x, h.y);
        c[1].fp.in2 = EDGE1;
        c[1].fp.out2 = EDGE2;
    } else {
        c[0].v = v2(-h.x, -h.y);
        c[0].fp.in2 = EDGE2;
        c[0].fp.out2 = EDGE3;
        c[1].v = v2(h.x, -h.y);
        c[1].fp.in2 = EDGE3;
        c[1].fp.out2 = EDGE4;
    }
    c[0].v = pos + rot.mul(c[0].v);
    c[1].v = pos + rot.mul(c[1].v);
    c
}

/// Box-box contacts, normal from `a` to `b`.
fn collide_boxes(pa: V2, aa: f64, ha: V2, pb: V2, ab: f64, hb: V2) -> Vec<Contact> {
    let ra = Rot::new(aa);
    let rb = Rot::new(ab);
    let rat = ra.t();
    let rbt = rb.t();
    let dp = pb - pa;
    let da = rat.mul(dp);
    let db = rbt.mul(dp);
    let c = rat.mul_m(rb);
    let ac = c.abs();
    let act = ac.t();
    let face_a = da.abs() - ha - ac.mul(hb);
    if face_a.x > 0.0 || face_a.y > 0.0 {
        return vec![];
    }
    let face_b = db.abs() - act.mul(ha) - hb;
    if face_b.x > 0.0 || face_b.y > 0.0 {
        return vec![];
    }
    #[derive(PartialEq)]
    enum Axis {
        Ax,
        Ay,
        Bx,
        By,
    }
    const REL: f64 = 0.95;
    const ABS: f64 = 0.01;
    let mut axis = Axis::Ax;
    let mut sep = face_a.x;
    let mut normal = if da.x > 0.0 { ra.c1 } else { -ra.c1 };
    if face_a.y > REL * sep + ABS * ha.y {
        axis = Axis::Ay;
        sep = face_a.y;
        normal = if da.y > 0.0 { ra.c2 } else { -ra.c2 };
    }
    if face_b.x > REL * sep + ABS * hb.x {
        axis = Axis::Bx;
        sep = face_b.x;
        normal = if db.x > 0.0 { rb.c1 } else { -rb.c1 };
    }
    if face_b.y > REL * sep + ABS * hb.y {
        axis = Axis::By;
        normal = if db.y > 0.0 { rb.c2 } else { -rb.c2 };
    }
    let (front_n, front, side_n, neg_side, pos_side, neg_edge, pos_edge, inc) = match axis {
        Axis::Ax => {
            let side = pa.dot(ra.c2);
            (normal, pa.dot(normal) + ha.x, ra.c2, -side + ha.y, side + ha.y, EDGE3, EDGE1, incident_edge(hb, pb, rb, normal))
        }
        Axis::Ay => {
            let side = pa.dot(ra.c1);
            (normal, pa.dot(normal) + ha.y, ra.c1, -side + ha.x, side + ha.x, EDGE2, EDGE4, incident_edge(hb, pb, rb, normal))
        }
        Axis::Bx => {
            let fnrm = -normal;
            let side = pb.dot(rb.c2);
            (fnrm, pb.dot(fnrm) + hb.x, rb.c2, -side + hb.y, side + hb.y, EDGE3, EDGE1, incident_edge(ha, pa, ra, fnrm))
        }
        Axis::By => {
            let fnrm = -normal;
            let side = pb.dot(rb.c1);
            (fnrm, pb.dot(fnrm) + hb.y, rb.c1, -side + hb.x, side + hb.x, EDGE2, EDGE4, incident_edge(ha, pa, ra, fnrm))
        }
    };
    let (n1, cp1) = clip_segment(inc, -side_n, neg_side, neg_edge);
    if n1 < 2 {
        return vec![];
    }
    let (n2, cp2) = clip_segment(cp1, side_n, pos_side, pos_edge);
    if n2 < 2 {
        return vec![];
    }
    let mut out = vec![];
    for p in cp2.iter() {
        let s = front_n.dot(p.v) - front;
        if s <= 0.0 {
            let mut fp = p.fp;
            if axis == Axis::Bx || axis == Axis::By {
                fp.flip();
            }
            out.push(Contact { pos: p.v - front_n * s, normal, sep: s, key: fp.key(), ..Default::default() });
        }
    }
    out
}

/// Box (`a`) against circle (`b`), normal from the box to the circle.
fn collide_box_circle(pa: V2, aa: f64, ha: V2, pb: V2, r: f64) -> Vec<Contact> {
    let ra = Rot::new(aa);
    let local = ra.t().mul(pb - pa);
    let clamped = v2(local.x.clamp(-ha.x, ha.x), local.y.clamp(-ha.y, ha.y));
    let inside = (clamped - local).len() < 1e-12;
    let (n_local, point, sep) = if inside {
        let dx = ha.x - local.x.abs();
        let dy = ha.y - local.y.abs();
        if dx < dy {
            let s = if local.x >= 0.0 { 1.0 } else { -1.0 };
            (v2(s, 0.0), v2(s * ha.x, local.y), -dx - r)
        } else {
            let s = if local.y >= 0.0 { 1.0 } else { -1.0 };
            (v2(0.0, s), v2(local.x, s * ha.y), -dy - r)
        }
    } else {
        let d = local - clamped;
        let dist = d.len();
        if dist > r {
            return vec![];
        }
        (d * (1.0 / dist), clamped, dist - r)
    };
    vec![Contact { pos: pa + ra.mul(point), normal: ra.mul(n_local), sep, key: 7, ..Default::default() }]
}

fn collide_circles(pa: V2, ra: f64, pb: V2, rb: f64) -> Vec<Contact> {
    let d = pb - pa;
    let dist = d.len();
    if dist > ra + rb {
        return vec![];
    }
    let n = if dist > 1e-9 { d * (1.0 / dist) } else { v2(0.0, 1.0) };
    vec![Contact { pos: pa + n * ra, normal: n, sep: dist - ra - rb, key: 9, ..Default::default() }]
}

fn collide(a: &Body, b: &Body) -> Vec<Contact> {
    match (a.shape, b.shape) {
        (Shape::Box { hw: aw, hh: ah }, Shape::Box { hw: bw, hh: bh }) => collide_boxes(a.pos, a.angle, v2(aw, ah), b.pos, b.angle, v2(bw, bh)),
        (Shape::Box { hw, hh }, Shape::Circle { r }) => collide_box_circle(a.pos, a.angle, v2(hw, hh), b.pos, r),
        (Shape::Circle { r }, Shape::Box { hw, hh }) => {
            let mut c = collide_box_circle(b.pos, b.angle, v2(hw, hh), a.pos, r);
            for k in &mut c {
                k.normal = -k.normal;
            }
            c
        }
        (Shape::Circle { r: ra }, Shape::Circle { r: rb }) => collide_circles(a.pos, ra, b.pos, rb),
    }
}

// -------------------------------------------------------------------------------------------------
// World
// -------------------------------------------------------------------------------------------------

/// An impact between two bodies this step: the approach speed and each side's share of the velocity change.
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub a: usize,
    pub b: usize,
    pub speed: f64,
    pub pos: V2,
}

#[derive(Clone, Debug, Default)]
pub struct World {
    pub bodies: Vec<Body>,
    arbiters: BTreeMap<(usize, usize), Arbiter>,
    pub time: f64,
    pub steps: u64,
    /// Impacts faster than 0.5 m/s during the last step.
    pub impacts: Vec<Impact>,
}

impl World {
    pub fn add(&mut self, b: Body) -> usize {
        self.bodies.push(b);
        self.bodies.len() - 1
    }

    pub fn add_ground(&mut self, x0: f64, x1: f64, top: f64) -> usize {
        let hw = (x1 - x0) / 2.0;
        self.add(Body::new(Kind::Static, Shape::Box { hw, hh: 5.0 }, v2((x0 + x1) / 2.0, top - 5.0), 0.0, 0.0, 0.8, 0.0))
    }

    pub fn add_static(&mut self, cx: f64, cy: f64, w: f64, h: f64) -> usize {
        self.add(Body::new(Kind::Static, Shape::Box { hw: w / 2.0, hh: h / 2.0 }, v2(cx, cy), 0.0, 0.0, 0.8, 0.0))
    }

    pub fn add_block(&mut self, mat: Material, cx: f64, cy: f64, w: f64, h: f64, angle: f64) -> usize {
        let mass = w * h * mat.density();
        self.add(Body::new(Kind::Block(mat), Shape::Box { hw: w / 2.0, hh: h / 2.0 }, v2(cx, cy), angle, mass, mat.friction(), mat.restitution()))
    }

    pub fn add_foe(&mut self, kind: FoeKind, x: f64, y: f64) -> usize {
        self.add(Body::new(Kind::Foe(kind), Shape::Circle { r: kind.radius() }, v2(x, y), 0.0, kind.mass(), 0.8, 0.1))
    }

    pub fn add_mario(&mut self, pos: V2, vel: V2) -> usize {
        let mut b = Body::new(Kind::Mario, Shape::Circle { r: MARIO_RADIUS }, pos, 0.0, MARIO_MASS, 0.6, 0.3);
        b.vel = vel;
        self.add(b)
    }

    pub fn add_platform(&mut self, path: Path, w: f64, h: f64) -> usize {
        let mut b = Body::new(Kind::Platform, Shape::Box { hw: w / 2.0, hh: h / 2.0 }, path.at(0.0).0, 0.0, 0.0, 0.9, 0.0);
        b.path = Some(path);
        self.add(b)
    }

    /// Take a body out of the world (broken, defeated); whatever leaned on it wakes up.
    pub fn remove(&mut self, i: usize) {
        if !self.bodies[i].alive {
            return;
        }
        self.wake(i);
        self.bodies[i].alive = false;
        let gone: Vec<(usize, usize)> = self.arbiters.keys().filter(|k| k.0 == i || k.1 == i).copied().collect();
        for k in gone {
            self.arbiters.remove(&k);
        }
    }

    /// Wake a body and every sleeper it touches (transitively).
    pub fn wake(&mut self, i: usize) {
        let mut todo = vec![i];
        while let Some(j) = todo.pop() {
            let b = &mut self.bodies[j];
            if !b.dynamic() {
                continue;
            }
            let was = b.sleeping;
            b.sleeping = false;
            b.sleep_t = 0.0;
            if was || j == i {
                for k in self.arbiters.keys() {
                    let o = if k.0 == j { k.1 } else if k.1 == j { k.0 } else { continue };
                    if self.bodies[o].sleeping {
                        todo.push(o);
                    }
                }
            }
        }
    }

    pub fn sleep_all(&mut self) {
        for b in &mut self.bodies {
            if b.dynamic() {
                b.sleeping = true;
                b.vel = V2::default();
                b.w = 0.0;
            }
        }
    }

    pub fn awake_count(&self) -> usize {
        self.bodies.iter().filter(|b| b.alive && b.dynamic() && !b.sleeping).count()
    }

    /// Apply an impulse at the centre (blasts); wakes the body.
    pub fn push(&mut self, i: usize, impulse: V2, spin: f64) {
        self.wake(i);
        let b = &mut self.bodies[i];
        if b.dynamic() {
            b.vel += impulse * b.inv_mass;
            b.w += spin * b.inv_i;
        }
    }

    fn broadphase(&mut self) {
        let n = self.bodies.len();
        let boxes: Vec<(V2, V2)> = self.bodies.iter().map(|b| b.aabb()).collect();
        for i in 0..n {
            let bi = &self.bodies[i];
            if !bi.alive {
                continue;
            }
            for j in (i + 1)..n {
                let bj = &self.bodies[j];
                if !bj.alive {
                    continue;
                }
                let (mi, mj) = (bi.dynamic() && !bi.sleeping, bj.dynamic() && !bj.sleeping);
                let moving_i = mi || bi.kind == Kind::Platform;
                let moving_j = mj || bj.kind == Kind::Platform;
                if !(mi || mj) && !(moving_i && bj.dynamic()) && !(moving_j && bi.dynamic()) {
                    // Nothing in this pair moves: keep any stored contact as it is.
                    continue;
                }
                if !bi.dynamic() && !bj.dynamic() {
                    continue;
                }
                let (a0, a1) = boxes[i];
                let (b0, b1) = boxes[j];
                let m = 0.02;
                if a1.x + m < b0.x || b1.x + m < a0.x || a1.y + m < b0.y || b1.y + m < a0.y {
                    self.arbiters.remove(&(i, j));
                    continue;
                }
                let contacts = collide(bi, bj);
                if contacts.is_empty() {
                    self.arbiters.remove(&(i, j));
                    continue;
                }
                let friction = (bi.friction * bj.friction).sqrt();
                let restitution = bi.restitution.max(bj.restitution);
                let mut arb = Arbiter { c: [Contact::default(); 2], n: contacts.len().min(2), friction, restitution, approach: 0.0 };
                let old = self.arbiters.get(&(i, j));
                for (k, c) in contacts.into_iter().take(2).enumerate() {
                    let mut c = c;
                    if let Some(old) = old {
                        if let Some(o) = old.c[..old.n].iter().find(|o| o.key == c.key) {
                            c.pn = o.pn;
                            c.pt = o.pt;
                        }
                    }
                    arb.c[k] = c;
                }
                self.arbiters.insert((i, j), arb);
            }
        }
    }

    /// Sleepers touched by something quick (or pushed into deeply) wake up before the solve.
    fn wake_touched(&mut self) {
        let mut wake = vec![];
        for (&(i, j), arb) in &self.arbiters {
            let (a, b) = (&self.bodies[i], &self.bodies[j]);
            let deep = arb.c[..arb.n].iter().any(|c| c.sep < -0.04);
            for (s, o) in [(a, b), (b, a)] {
                if s.sleeping && !o.sleeping && (o.dynamic() || o.kind == Kind::Platform) && (o.speed() > WAKE_SPEED || deep || o.kind == Kind::Mario) {
                    wake.push(if std::ptr::eq(s, a) { i } else { j });
                }
            }
        }
        for i in wake {
            self.wake(i);
        }
    }

    pub fn step(&mut self, dt: f64) {
        self.time += dt;
        self.steps += 1;
        // Moving platforms follow their paths.
        let t = self.time;
        for b in &mut self.bodies {
            if let Some(p) = b.path {
                let (pos, vel) = p.at(t);
                b.vel = vel;
                // Position at the start of the step, so the contact solve sees this step's motion.
                b.pos = pos - vel * dt;
            }
        }
        self.broadphase();
        self.wake_touched();
        let inv_dt = 1.0 / dt;
        // Forces.
        for b in &mut self.bodies {
            b.touching = false;
            if b.alive && b.dynamic() && !b.sleeping {
                b.vel.y += GRAVITY * dt;
            }
        }
        // Approach speeds (impacts) before any impulse.
        self.impacts.clear();
        let keys: Vec<(usize, usize)> = self.arbiters.keys().copied().collect();
        for &(i, j) in &keys {
            let (a, b) = (&self.bodies[i], &self.bodies[j]);
            let arb = self.arbiters.get_mut(&(i, j)).unwrap();
            let mut fastest = 0.0f64;
            let mut at = V2::default();
            for c in &arb.c[..arb.n] {
                let r1 = c.pos - a.pos;
                let r2 = c.pos - b.pos;
                let dv = b.vel + cross_sv(b.w, r2) - a.vel - cross_sv(a.w, r1);
                let vn = dv.dot(c.normal);
                if -vn > fastest {
                    fastest = -vn;
                    at = c.pos;
                }
            }
            arb.approach = fastest;
            if fastest > 0.5 {
                self.impacts.push(Impact { a: i, b: j, speed: fastest, pos: at });
            }
        }
        for &(i, j) in &keys {
            self.bodies[i].touching = true;
            self.bodies[j].touching = true;
        }
        // Pre-step and warm start.
        for &(i, j) in &keys {
            let (im1, ii1) = self.bodies[i].eff();
            let (im2, ii2) = self.bodies[j].eff();
            let arb = self.arbiters.get_mut(&(i, j)).unwrap();
            let (p1, p2) = (self.bodies[i].pos, self.bodies[j].pos);
            let (v1, w1, v2_, w2) = (self.bodies[i].vel, self.bodies[i].w, self.bodies[j].vel, self.bodies[j].w);
            let mut dv1 = V2::default();
            let mut dw1 = 0.0;
            let mut dv2 = V2::default();
            let mut dw2 = 0.0;
            for c in &mut arb.c[..arb.n] {
                let r1 = c.pos - p1;
                let r2 = c.pos - p2;
                let rn1 = r1.dot(c.normal);
                let rn2 = r2.dot(c.normal);
                let kn = im1 + im2 + ii1 * (r1.dot(r1) - rn1 * rn1) + ii2 * (r2.dot(r2) - rn2 * rn2);
                c.mass_n = if kn > 0.0 { 1.0 / kn } else { 0.0 };
                let tangent = v2(c.normal.y, -c.normal.x);
                let rt1 = r1.dot(tangent);
                let rt2 = r2.dot(tangent);
                let kt = im1 + im2 + ii1 * (r1.dot(r1) - rt1 * rt1) + ii2 * (r2.dot(r2) - rt2 * rt2);
                c.mass_t = if kt > 0.0 { 1.0 / kt } else { 0.0 };
                let mut bias = -BIAS_FACTOR * inv_dt * (c.sep + ALLOWED_PENETRATION).min(0.0);
                let dv = v2_ + cross_sv(w2, r2) - v1 - cross_sv(w1, r1);
                let vn = dv.dot(c.normal);
                if vn < -BOUNCE_THRESHOLD {
                    bias = bias.max(-arb.restitution * vn);
                }
                c.bias = bias;
                let p = c.normal * c.pn + tangent * c.pt;
                dv1 -= p * im1;
                dw1 -= ii1 * r1.cross(p);
                dv2 += p * im2;
                dw2 += ii2 * r2.cross(p);
            }
            self.bodies[i].vel += dv1;
            self.bodies[i].w += dw1;
            self.bodies[j].vel += dv2;
            self.bodies[j].w += dw2;
        }
        // Iterate: friction, then the normal impulses (the two points of a face contact solved together, so a stack
        // pushes back evenly on both corners and does not lean).
        for _ in 0..ITERATIONS {
            for &(i, j) in &keys {
                let (im1, ii1) = self.bodies[i].eff();
                let (im2, ii2) = self.bodies[j].eff();
                if im1 == 0.0 && im2 == 0.0 {
                    continue;
                }
                let arb = self.arbiters.get_mut(&(i, j)).unwrap();
                let (p1, p2) = (self.bodies[i].pos, self.bodies[j].pos);
                let bodies = &mut self.bodies;
                let mut apply = |bodies: &mut Vec<Body>, r1: V2, r2: V2, p: V2| {
                    bodies[i].vel -= p * im1;
                    bodies[i].w -= ii1 * r1.cross(p);
                    bodies[j].vel += p * im2;
                    bodies[j].w += ii2 * r2.cross(p);
                };
                let rel = |bodies: &Vec<Body>, r1: V2, r2: V2| bodies[j].vel + cross_sv(bodies[j].w, r2) - bodies[i].vel - cross_sv(bodies[i].w, r1);
                for c in &mut arb.c[..arb.n] {
                    let r1 = c.pos - p1;
                    let r2 = c.pos - p2;
                    let tangent = v2(c.normal.y, -c.normal.x);
                    let vt = rel(bodies, r1, r2).dot(tangent);
                    let max_pt = arb.friction * c.pn;
                    let pt0 = c.pt;
                    c.pt = (pt0 + c.mass_t * (-vt)).clamp(-max_pt, max_pt);
                    apply(bodies, r1, r2, tangent * (c.pt - pt0));
                }
                let mut blocked = false;
                if arb.n == 2 {
                    let n = arb.c[0].normal;
                    let (ra1, rb1) = (arb.c[0].pos - p1, arb.c[0].pos - p2);
                    let (ra2, rb2) = (arb.c[1].pos - p1, arb.c[1].pos - p2);
                    let (rn1a, rn1b) = (ra1.cross(n), rb1.cross(n));
                    let (rn2a, rn2b) = (ra2.cross(n), rb2.cross(n));
                    let k11 = im1 + im2 + ii1 * rn1a * rn1a + ii2 * rn1b * rn1b;
                    let k22 = im1 + im2 + ii1 * rn2a * rn2a + ii2 * rn2b * rn2b;
                    let k12 = im1 + im2 + ii1 * rn1a * rn2a + ii2 * rn1b * rn2b;
                    let det = k11 * k22 - k12 * k12;
                    if k11 * k11 < 1000.0 * det && det > 0.0 {
                        blocked = true;
                        let a = (arb.c[0].pn, arb.c[1].pn);
                        let vn1 = rel(bodies, ra1, rb1).dot(n);
                        let vn2 = rel(bodies, ra2, rb2).dot(n);
                        let bx = vn1 - arb.c[0].bias - (k11 * a.0 + k12 * a.1);
                        let by = vn2 - arb.c[1].bias - (k12 * a.0 + k22 * a.1);
                        let inv = 1.0 / det;
                        let full = (-(k22 * bx - k12 * by) * inv, -(-k12 * bx + k11 * by) * inv);
                        let x = if full.0 >= 0.0 && full.1 >= 0.0 {
                            full
                        } else {
                            let x1 = -bx / k11;
                            if x1 >= 0.0 && k12 * x1 + by >= 0.0 {
                                (x1, 0.0)
                            } else {
                                let x2 = -by / k22;
                                if x2 >= 0.0 && k12 * x2 + bx >= 0.0 {
                                    (0.0, x2)
                                } else {
                                    (0.0, 0.0)
                                }
                            }
                        };
                        apply(bodies, ra1, rb1, n * (x.0 - a.0));
                        apply(bodies, ra2, rb2, n * (x.1 - a.1));
                        arb.c[0].pn = x.0;
                        arb.c[1].pn = x.1;
                    }
                }
                if !blocked {
                    for c in &mut arb.c[..arb.n] {
                        let r1 = c.pos - p1;
                        let r2 = c.pos - p2;
                        let vn = rel(bodies, r1, r2).dot(c.normal);
                        let pn0 = c.pn;
                        c.pn = (pn0 + c.mass_n * (-vn + c.bias)).max(0.0);
                        apply(bodies, r1, r2, c.normal * (c.pn - pn0));
                    }
                }
            }
        }
        // Integrate.
        for b in &mut self.bodies {
            if !b.alive {
                continue;
            }
            if b.path.is_some() {
                b.pos += b.vel * dt;
                continue;
            }
            if !b.dynamic() || b.sleeping {
                continue;
            }
            if let Shape::Circle { .. } = b.shape {
                // Rolling resistance: a ball on the ground slows down and stops.
                if b.touching {
                    let k = if b.kind == Kind::Mario { 0.985 } else { 0.9 };
                    b.w *= k;
                    b.vel = b.vel * if b.kind == Kind::Mario { 0.995 } else { 0.99 };
                }
            }
            b.pos += b.vel * dt;
            b.angle += b.w * dt;
        }
        self.update_sleep(dt);
    }

    fn update_sleep(&mut self, dt: f64) {
        let n = self.bodies.len();
        for b in &mut self.bodies {
            if b.alive && b.dynamic() && !b.sleeping {
                if b.vel.len() < SLEEP_LINEAR && b.w.abs() < SLEEP_ANGULAR {
                    b.sleep_t += dt;
                } else {
                    b.sleep_t = 0.0;
                }
            }
        }
        // Islands of awake bodies joined by contacts.
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        let mut riding = vec![false; n];
        for &(i, j) in self.arbiters.keys() {
            let (a, b) = (&self.bodies[i], &self.bodies[j]);
            let aw = a.dynamic() && !a.sleeping;
            let bw = b.dynamic() && !b.sleeping;
            if aw && bw {
                let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                if ri != rj {
                    parent[ri.max(rj)] = ri.min(rj);
                }
            }
            if a.kind == Kind::Platform && b.dynamic() {
                riding[j] = true;
            }
            if b.kind == Kind::Platform && a.dynamic() {
                riding[i] = true;
            }
        }
        let mut min_t: BTreeMap<usize, f64> = BTreeMap::new();
        for i in 0..n {
            let b = &self.bodies[i];
            if !(b.alive && b.dynamic() && !b.sleeping) {
                continue;
            }
            let r = find(&mut parent, i);
            let t = if riding[i] || b.kind == Kind::Mario { 0.0 } else { b.sleep_t };
            let e = min_t.entry(r).or_insert(f64::MAX);
            *e = e.min(t);
        }
        for i in 0..n {
            let b = &self.bodies[i];
            if !(b.alive && b.dynamic() && !b.sleeping) {
                continue;
            }
            let r = find(&mut parent, i);
            if min_t.get(&r).copied().unwrap_or(0.0) >= SLEEP_TIME {
                let b = &mut self.bodies[i];
                b.sleeping = true;
                b.vel = V2::default();
                b.w = 0.0;
            }
        }
    }

    /// The speed of a body relative to the platform it rides (0 for sleepers).
    pub fn rel_speed(&self, i: usize) -> f64 {
        let b = &self.bodies[i];
        if b.sleeping || !b.dynamic() {
            return 0.0;
        }
        let mut v = b.vel;
        for &(a, c) in self.arbiters.keys() {
            let o = if a == i { c } else if c == i { a } else { continue };
            if self.bodies[o].kind == Kind::Platform {
                v = b.vel - self.bodies[o].vel;
            }
        }
        v.len() + b.w.abs() * b.shape.extent() * 0.5
    }

    /// Bodies `i` touches now.
    pub fn touching(&self, i: usize) -> Vec<usize> {
        self.arbiters.keys().filter_map(|&(a, b)| if a == i { Some(b) } else if b == i { Some(a) } else { None }).collect()
    }
}

// -------------------------------------------------------------------------------------------------
// The game
// -------------------------------------------------------------------------------------------------

pub const MARIO_RADIUS: f64 = 0.4;
pub const MARIO_MASS: f64 = 2.2;
/// The cannon's pivot and barrel length.
pub const CANNON_PIVOT: V2 = v2(0.0, 1.05);
pub const BARREL: f64 = 1.3;
pub const SPEED_MIN: f64 = 7.0;
pub const SPEED_MAX: f64 = 21.0;
pub const ANGLE_MIN: f64 = -0.17;
pub const ANGLE_MAX: f64 = 1.40;
/// A shot ends at the latest this long after the cannon fired.
pub const SHOT_MAX: f64 = 6.0;
/// The shot is over once everything stayed still this long.
const SETTLE_TIME: f64 = 0.45;

pub const FOE_POINTS: u32 = 500;
pub const BLOCK_POINTS: u32 = 50;
pub const SHOT_POINTS: u32 = 1000;

pub fn launch_speed(power: f64) -> f64 {
    SPEED_MIN + power.clamp(0.0, 1.0) * (SPEED_MAX - SPEED_MIN)
}

/// Where Mario leaves the barrel for an aim angle.
pub fn muzzle(angle: f64) -> V2 {
    CANNON_PIVOT + v2(angle.cos(), angle.sin()) * BARREL
}

/// The first `secs` of the flight (no collisions): the dotted aim preview.
pub fn preview(angle: f64, power: f64, secs: f64, dots: usize) -> Vec<V2> {
    let p0 = muzzle(angle);
    let v = v2(angle.cos(), angle.sin()) * launch_speed(power);
    (1..=dots)
        .map(|k| {
            let t = secs * k as f64 / dots as f64;
            p0 + v * t + v2(0.0, 0.5 * GRAVITY * t * t)
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Aiming,
    Flying,
    Done { cleared: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cause {
    Mario,
    Crushed,
    Blast,
    Fell,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Fire { pos: V2, speed: f64 },
    Impact { pos: V2, speed: f64, mat: Option<Material> },
    Break { body: usize, pos: V2, mat: Material },
    FoeDown { body: usize, pos: V2, kind: FoeKind, cause: Cause },
    Boom { pos: V2 },
    MarioOut { pos: V2 },
    ShotOver,
    Cleared,
    Failed,
}

/// One handmade level.
#[derive(Clone, Debug)]
pub struct Level {
    pub name: &'static str,
    pub blurb: &'static str,
    pub shots: u32,
    pub build: fn(&mut World),
}

#[derive(Clone, Debug)]
pub struct Game {
    pub level: usize,
    pub world: World,
    pub phase: Phase,
    pub shots_left: u32,
    pub shots_total: u32,
    /// Seconds since the current shot fired.
    pub shot_t: f64,
    settle_t: f64,
    pub mario: Option<usize>,
    mario_slow_t: f64,
    mario_vel_before: V2,
    pub foes_total: u32,
    pub foes_down: u32,
    pub blocks_total: u32,
    knocked: Vec<bool>,
    pub events: Vec<Event>,
    /// The last aim, so the next shot starts there.
    pub aim: (f64, f64),
}

impl Game {
    pub fn new(level: usize) -> Self {
        let lv = &LEVELS[level.min(LEVELS.len() - 1)];
        let mut world = World::default();
        world.add_ground(-30.0, 70.0, 0.0);
        (lv.build)(&mut world);
        settle(&mut world);
        let n = world.bodies.len();
        let foes_total = world.bodies.iter().filter(|b| matches!(b.kind, Kind::Foe(_))).count() as u32;
        let blocks_total = world.bodies.iter().filter(|b| matches!(b.kind, Kind::Block(_))).count() as u32;
        Game { level, world, phase: Phase::Aiming, shots_left: lv.shots, shots_total: lv.shots, shot_t: 0.0, settle_t: 0.0, mario: None, mario_slow_t: 0.0, mario_vel_before: V2::default(), foes_total, foes_down: 0, blocks_total, knocked: vec![false; n], events: vec![], aim: (0.6, 0.65) }
    }

    pub fn info(&self) -> &'static Level {
        &LEVELS[self.level.min(LEVELS.len() - 1)]
    }

    pub fn foes_left(&self) -> u32 {
        self.foes_total - self.foes_down
    }

    pub fn knocked_count(&self) -> u32 {
        self.knocked.iter().filter(|k| **k).count() as u32
    }

    pub fn is_knocked(&self, i: usize) -> bool {
        self.knocked.get(i).copied().unwrap_or(false)
    }

    pub fn score(&self) -> u32 {
        let spare = if matches!(self.phase, Phase::Done { cleared: true }) { self.shots_left } else { 0 };
        self.foes_down * FOE_POINTS + self.knocked_count() * BLOCK_POINTS + spare * SHOT_POINTS
    }

    /// Score needed for 2 and 3 stars.
    pub fn star_bars(&self) -> [u32; 2] {
        star_bars(self.foes_total, self.blocks_total)
    }

    pub fn stars(&self) -> u32 {
        match self.phase {
            Phase::Done { cleared: true } => stars_for(self.score(), self.star_bars()),
            _ => 0,
        }
    }

    pub fn fire(&mut self, angle: f64, power: f64) -> bool {
        if self.phase != Phase::Aiming || self.shots_left == 0 {
            return false;
        }
        let angle = angle.clamp(ANGLE_MIN, ANGLE_MAX);
        let power = power.clamp(0.0, 1.0);
        self.aim = (angle, power);
        let speed = launch_speed(power);
        let pos = muzzle(angle);
        let i = self.world.add_mario(pos, v2(angle.cos(), angle.sin()) * speed);
        self.knocked.push(false);
        self.mario = Some(i);
        self.mario_slow_t = 0.0;
        self.shots_left -= 1;
        self.shot_t = 0.0;
        self.settle_t = 0.0;
        self.phase = Phase::Flying;
        self.events.push(Event::Fire { pos, speed });
        true
    }

    /// One physics step of play.
    pub fn step(&mut self) {
        if let Some(m) = self.mario {
            self.mario_vel_before = self.world.bodies[m].vel;
        }
        self.world.step(DT);
        self.resolve_impacts();
        self.out_of_bounds();
        if self.phase != Phase::Flying {
            return;
        }
        self.shot_t += DT;
        // Mario leaves once he stops (or flies off).
        if let Some(m) = self.mario {
            let b = &self.world.bodies[m];
            if b.vel.len() < 0.8 {
                self.mario_slow_t += DT;
            } else {
                self.mario_slow_t = 0.0;
            }
            if self.mario_slow_t > 0.6 || self.shot_t > SHOT_MAX {
                let pos = b.pos;
                self.world.remove(m);
                self.mario = None;
                self.events.push(Event::MarioOut { pos });
            }
        }
        let quiet = self.mario.is_none() && (0..self.world.bodies.len()).all(|i| !self.world.bodies[i].alive || self.world.rel_speed(i) < 0.25);
        self.settle_t = if quiet { self.settle_t + DT } else { 0.0 };
        if self.settle_t > SETTLE_TIME || self.shot_t > SHOT_MAX {
            self.end_shot();
        }
    }

    /// Fast-forward the current shot to its end (a tap while waiting).
    pub fn finish_shot(&mut self) {
        let mut guard = 0;
        while self.phase == Phase::Flying && guard < 2000 {
            self.step();
            guard += 1;
        }
    }

    fn end_shot(&mut self) {
        if let Some(m) = self.mario.take() {
            let pos = self.world.bodies[m].pos;
            self.world.remove(m);
            self.events.push(Event::MarioOut { pos });
        }
        self.mark_knocked();
        self.events.push(Event::ShotOver);
        if self.foes_left() == 0 {
            self.phase = Phase::Done { cleared: true };
            self.events.push(Event::Cleared);
        } else if self.shots_left == 0 {
            self.phase = Phase::Done { cleared: false };
            self.events.push(Event::Failed);
        } else {
            self.phase = Phase::Aiming;
        }
    }

    fn mark_knocked(&mut self) {
        for (i, b) in self.world.bodies.iter().enumerate() {
            if !matches!(b.kind, Kind::Block(_)) {
                continue;
            }
            let moved = (b.pos - b.home).len() > 0.35 || (b.angle - b.home_angle).abs() > 0.35;
            if !b.alive || moved {
                self.knocked[i] = true;
            }
        }
    }

    fn defeat(&mut self, i: usize, cause: Cause) {
        let b = &self.world.bodies[i];
        let Kind::Foe(kind) = b.kind else { return };
        if !b.alive {
            return;
        }
        let pos = b.pos;
        self.world.remove(i);
        self.foes_down += 1;
        self.events.push(Event::FoeDown { body: i, pos, kind, cause });
        if kind == FoeKind::Bobomb {
            self.blast(pos);
        }
    }

    fn break_block(&mut self, i: usize) {
        let b = &self.world.bodies[i];
        let Kind::Block(mat) = b.kind else { return };
        if !b.alive {
            return;
        }
        let pos = b.pos;
        self.world.remove(i);
        self.knocked[i] = true;
        self.events.push(Event::Break { body: i, pos, mat });
    }

    /// A Bob-omb goes off: it throws nearby bodies outward, breaks weak blocks close to it and defeats the foes it reaches.
    fn blast(&mut self, at: V2) {
        const RADIUS: f64 = 2.8;
        const PUSH: f64 = 9.0;
        self.events.push(Event::Boom { pos: at });
        let mut foes = vec![];
        let mut breaks = vec![];
        for i in 0..self.world.bodies.len() {
            let b = &self.world.bodies[i];
            if !b.alive || !b.dynamic() {
                continue;
            }
            let d = b.pos - at;
            let dist = (d.len() - b.shape.extent() * 0.5).max(0.0);
            if dist > RADIUS {
                continue;
            }
            let k = 1.0 - dist / RADIUS;
            let dir = (d + v2(0.0, 0.35)).norm();
            match b.kind {
                Kind::Foe(_) => foes.push(i),
                Kind::Block(mat) if dist < 1.0 && mat != Material::Stone => breaks.push(i),
                _ => {}
            }
            let mass = b.mass;
            let side = if d.x >= 0.0 { -1.0 } else { 1.0 };
            self.world.push(i, dir * (PUSH * k * mass.sqrt() * 1.6), side * k * 0.6 * mass);
        }
        for i in breaks {
            self.break_block(i);
        }
        for i in foes {
            self.defeat(i, Cause::Blast);
        }
    }

    fn resolve_impacts(&mut self) {
        let impacts = std::mem::take(&mut self.world.impacts);
        let mut foes: Vec<(usize, Cause)> = vec![];
        let mut breaks: Vec<(usize, bool)> = vec![];
        for imp in &impacts {
            let (a, b) = (&self.world.bodies[imp.a], &self.world.bodies[imp.b]);
            if !a.alive || !b.alive {
                continue;
            }
            for (s, o, si) in [(a, b, imp.a), (b, a, imp.b)] {
                let other_mass = if o.dynamic() { o.mass } else { f64::INFINITY };
                let share = if other_mass.is_infinite() { 1.0 } else { other_mass / (s.mass + other_mass) };
                let dv = imp.speed * share;
                match s.kind {
                    Kind::Foe(kind) => {
                        let by_mario = o.kind == Kind::Mario;
                        if dv > kind.kill_dv() || (by_mario && imp.speed > 2.0) {
                            foes.push((si, if by_mario { Cause::Mario } else { Cause::Crushed }));
                        }
                    }
                    Kind::Block(mat) if dv > mat.break_dv() => breaks.push((si, o.kind == Kind::Mario)),
                    _ => {}
                }
            }
            if imp.speed > 2.5 {
                let mat = [a, b].iter().find_map(|x| if let Kind::Block(m) = x.kind { Some(m) } else { None });
                self.events.push(Event::Impact { pos: imp.pos, speed: imp.speed, mat });
            }
        }
        let mut mario_through = false;
        for (i, by_mario) in breaks {
            if self.world.bodies[i].alive {
                mario_through |= by_mario;
                self.break_block(i);
            }
        }
        // Mario smashes through what he breaks and keeps some of his speed.
        if mario_through {
            if let Some(m) = self.mario {
                let keep = self.mario_vel_before * 0.6;
                let b = &mut self.world.bodies[m];
                if b.alive && keep.len() > b.vel.len() {
                    b.vel = keep;
                }
            }
        }
        for (i, cause) in foes {
            self.defeat(i, cause);
        }
    }

    fn out_of_bounds(&mut self) {
        for i in 0..self.world.bodies.len() {
            let b = &self.world.bodies[i];
            if !b.alive || !b.dynamic() {
                continue;
            }
            if b.pos.y < KILL_Y || b.pos.x < KILL_X[0] || b.pos.x > KILL_X[1] {
                match b.kind {
                    Kind::Foe(_) => self.defeat(i, Cause::Fell),
                    Kind::Block(_) => {
                        self.world.remove(i);
                        self.knocked[i] = true;
                    }
                    Kind::Mario => {
                        let pos = b.pos;
                        self.world.remove(i);
                        if self.mario == Some(i) {
                            self.mario = None;
                            self.events.push(Event::MarioOut { pos });
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Let a freshly built level come to rest (no damage), then send it to sleep and remember where everything stands.
pub fn settle(world: &mut World) {
    for _ in 0..90 {
        world.step(DT);
        world.impacts.clear();
    }
    world.sleep_all();
    for b in &mut world.bodies {
        b.home = b.pos;
        b.home_angle = b.angle;
    }
}

pub fn star_bars(foes: u32, blocks: u32) -> [u32; 2] {
    let base = foes * FOE_POINTS;
    [base + SHOT_POINTS + blocks * BLOCK_POINTS / 5, base + 2 * SHOT_POINTS + blocks * BLOCK_POINTS * 2 / 5]
}

pub fn stars_for(score: u32, bars: [u32; 2]) -> u32 {
    if score >= bars[1] {
        3
    } else if score >= bars[0] {
        2
    } else {
        1
    }
}

// -------------------------------------------------------------------------------------------------
// Levels
// -------------------------------------------------------------------------------------------------

use Material::{Ice, Stone, Wood};

/// A block standing on `y`: `x` is its centre, `y` its bottom.
fn b(w: &mut World, m: Material, x: f64, y: f64, bw: f64, bh: f64) -> f64 {
    w.add_block(m, x, y + bh / 2.0, bw, bh, 0.0);
    y + bh
}

/// Two posts and a beam: a little frame `width` wide whose top is returned.
fn frame(w: &mut World, m: Material, x: f64, y: f64, width: f64, post: f64) -> f64 {
    let t = 0.26;
    b(w, m, x - width / 2.0 + t / 2.0, y, t, post);
    b(w, m, x + width / 2.0 - t / 2.0, y, t, post);
    b(w, m, x, y + post, width + 0.3, 0.26)
}

fn goomba(w: &mut World, x: f64, y: f64) {
    w.add_foe(FoeKind::Goomba, x, y + FoeKind::Goomba.radius());
}

fn bobomb(w: &mut World, x: f64, y: f64) {
    w.add_foe(FoeKind::Bobomb, x, y + FoeKind::Bobomb.radius());
}

pub static LEVELS: [Level; 12] = [
    Level { name: "Meadow Hut", blurb: "A wooden hut with a Goomba inside and one on the roof.", shots: 3, build: |w| {
        let top = frame(w, Wood, 17.0, 0.0, 2.4, 1.5);
        goomba(w, 17.0, 0.0);
        goomba(w, 17.0, top);
    } },
    Level { name: "Twin Sheds", blurb: "Two sheds, a field apart.", shots: 3, build: |w| {
        let t1 = frame(w, Wood, 15.5, 0.0, 2.2, 1.4);
        goomba(w, 15.5, 0.0);
        let t2 = frame(w, Wood, 21.5, 0.0, 2.2, 1.4);
        goomba(w, 21.5, 0.0);
        b(w, Wood, 21.5, t2, 0.8, 0.8);
        goomba(w, 15.5, t1);
    } },
    Level { name: "Plank Tower", blurb: "Three floors of planks. Hit it low.", shots: 4, build: |w| {
        let mut y = 0.0;
        for _ in 0..3 {
            let top = frame(w, Wood, 19.0, y, 2.2, 1.35);
            goomba(w, 19.0, y);
            y = top;
        }
        goomba(w, 19.0, y);
    } },
    Level { name: "Fuse Shed", blurb: "A Bob-omb sleeps in the shed. Wake it.", shots: 3, build: |w| {
        frame(w, Wood, 17.0, 0.0, 2.2, 1.4);
        bobomb(w, 17.0, 0.0);
        let top = b(w, Stone, 19.6, 0.0, 0.9, 0.9);
        goomba(w, 19.6, top);
        let top = b(w, Stone, 14.6, 0.0, 0.9, 0.9);
        goomba(w, 14.6, top);
        goomba(w, 21.0, 0.0);
    } },
    Level { name: "Stone Gate", blurb: "Stone pillars hold a wooden gate. The Goombas hide behind.", shots: 4, build: |w| {
        let top = b(w, Stone, 16.0, 0.0, 0.6, 2.2);
        b(w, Stone, 18.4, 0.0, 0.6, 2.2);
        let roof = b(w, Wood, 17.2, top, 3.3, 0.3);
        b(w, Wood, 17.2, roof, 0.8, 0.8);
        goomba(w, 17.2, 0.0);
        goomba(w, 20.5, 0.0);
        let t = b(w, Wood, 22.0, 0.0, 0.8, 0.8);
        goomba(w, 22.0, t);
    } },
    Level { name: "Ice Steps", blurb: "Slippery ice steps. Nudge them and they slide.", shots: 3, build: |w| {
        let mut x = 16.0;
        for k in 0..4 {
            let h = 0.6 * (k + 1) as f64;
            let top = b(w, Ice, x, 0.0, 1.2, h);
            if k % 2 == 1 {
                goomba(w, x, top);
            }
            x += 1.2;
        }
        goomba(w, x + 0.8, 0.0);
    } },
    Level { name: "Hilltop Keep", blurb: "A keep on a hill. Knock its guards off the edge.", shots: 4, build: |w| {
        w.add_static(22.0, 1.25, 6.0, 2.5);
        let top = frame(w, Wood, 21.0, 2.5, 2.3, 1.4);
        goomba(w, 21.0, 2.5);
        let top2 = frame(w, Stone, 21.0, top, 2.0, 1.0);
        goomba(w, 21.0, top);
        goomba(w, 21.0, top2);
        goomba(w, 23.8, 2.5);
    } },
    Level { name: "The Overhang", blurb: "A long plank juts out with a Bob-omb on its tip.", shots: 4, build: |w| {
        let top = b(w, Stone, 19.0, 0.0, 1.0, 2.0);
        let beam = b(w, Wood, 18.2, top, 3.4, 0.28);
        b(w, Stone, 19.2, beam, 0.9, 0.9);
        bobomb(w, 17.0, beam);
        goomba(w, 16.8, 0.0);
        goomba(w, 21.0, 0.0);
        let t = frame(w, Wood, 21.0, 0.0, 1.8, 1.2);
        goomba(w, 21.0, t);
    } },
    Level { name: "Frost Fort", blurb: "Ice walls and a stone roof. Bob-ombs wait inside.", shots: 4, build: |w| {
        let top = b(w, Ice, 16.4, 0.0, 0.5, 1.8);
        b(w, Ice, 19.6, 0.0, 0.5, 1.8);
        let roof = b(w, Stone, 18.0, top, 3.8, 0.35);
        bobomb(w, 17.4, 0.0);
        goomba(w, 18.6, 0.0);
        let t = b(w, Ice, 18.0, roof, 0.9, 0.9);
        goomba(w, 18.0, t);
        let t = frame(w, Ice, 22.5, 0.0, 1.8, 1.3);
        bobomb(w, 22.5, 0.0);
        goomba(w, 22.5, t);
    } },
    Level { name: "Lift Lookout", blurb: "A lift rides up and down. Time your shot.", shots: 4, build: |w| {
        w.add_platform(Path { centre: v2(17.5, 3.6), amp: v2(0.0, 1.6), period: 4.0, phase: 0.0 }, 2.0, 0.3);
        goomba(w, 17.5, 3.75 + 0.01);
        let mut y = 0.0;
        for _ in 0..2 {
            y = frame(w, Wood, 22.0, y, 2.0, 1.3);
        }
        goomba(w, 22.0, 0.0);
        goomba(w, 22.0, y);
    } },
    Level { name: "Twin Spires", blurb: "Two tall spires of wood and stone.", shots: 5, build: |w| {
        for (x, m) in [(16.5, Wood), (22.5, Stone)] {
            let mut y = 0.0;
            for k in 0..3 {
                y = frame(w, if k == 2 { Wood } else { m }, x, y, 1.8, 1.2);
                goomba(w, x, y);
            }
        }
        bobomb(w, 19.5, 0.0);
    } },
    Level { name: "Summit Bastion", blurb: "The big one: stone, ice, a lift and a nest of Bob-ombs.", shots: 5, build: |w| {
        w.add_static(24.5, 1.0, 5.0, 2.0);
        let t = frame(w, Stone, 24.0, 2.0, 2.4, 1.4);
        bobomb(w, 24.0, 2.0);
        let t2 = frame(w, Wood, 24.0, t, 2.0, 1.2);
        goomba(w, 24.0, t);
        goomba(w, 24.0, t2);
        let t = frame(w, Ice, 17.0, 0.0, 2.0, 1.3);
        goomba(w, 17.0, 0.0);
        bobomb(w, 17.0, t);
        w.add_platform(Path { centre: v2(20.5, 4.0), amp: v2(1.2, 0.0), period: 5.0, phase: 1.0 }, 1.6, 0.3);
        goomba(w, 20.5, 4.15 + 0.01);
    } },
];

// -------------------------------------------------------------------------------------------------
// A bot that searches shots (tests, the demo hook)
// -------------------------------------------------------------------------------------------------

/// The best (angle, power) for the next shot by brute force: every candidate is played out on a copy of the game.
/// Ranked by foes defeated, then blocks knocked down.
pub fn bot_shot(game: &Game, angles: usize, powers: usize) -> (f64, f64) {
    let mut best = (game.aim, -1i64);
    for ai in 0..angles {
        let angle = 0.05 + (1.25 - 0.05) * ai as f64 / (angles - 1).max(1) as f64;
        for pi in 0..powers {
            let power = 0.25 + 0.75 * pi as f64 / (powers - 1).max(1) as f64;
            let mut g = game.clone();
            g.events.clear();
            if !g.fire(angle, power) {
                continue;
            }
            g.finish_shot();
            let value = g.foes_down as i64 * 1000 + g.knocked_count() as i64;
            if value > best.1 {
                best = ((angle, power), value);
            }
        }
    }
    best.0
}

/// Play a whole level with the bot; returns the finished game.
pub fn bot_play(level: usize, angles: usize, powers: usize) -> Game {
    let mut g = Game::new(level);
    while g.phase == Phase::Aiming {
        let (a, p) = bot_shot(&g, angles, powers);
        g.fire(a, p);
        g.finish_shot();
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(w: &mut World, secs: f64) {
        for _ in 0..(secs / DT) as usize {
            w.step(DT);
        }
    }

    fn max_drift(w: &World) -> f64 {
        w.bodies.iter().filter(|b| b.dynamic() && b.alive).map(|b| (b.pos - b.home).len() + (b.angle - b.home_angle).abs()).fold(0.0, f64::max)
    }

    #[test]
    fn a_box_falls_and_rests_on_the_ground() {
        let mut w = World::default();
        w.add_ground(-10.0, 10.0, 0.0);
        let i = w.add_block(Wood, 0.0, 3.0, 1.0, 1.0, 0.0);
        run(&mut w, 3.0);
        let b = &w.bodies[i];
        assert!((b.pos.y - 0.5).abs() < 0.03, "rests on the ground: y = {}", b.pos.y);
        assert!(b.angle.abs() < 0.01 && b.pos.x.abs() < 0.01);
        assert!(b.sleeping, "a resting box falls asleep");
    }

    #[test]
    fn a_tilted_box_lands_flat() {
        let mut w = World::default();
        w.add_ground(-10.0, 10.0, 0.0);
        let i = w.add_block(Stone, 0.0, 2.0, 1.0, 1.0, 0.5);
        run(&mut w, 4.0);
        let a = w.bodies[i].angle.rem_euclid(std::f64::consts::FRAC_PI_2);
        assert!(a < 0.02 || a > std::f64::consts::FRAC_PI_2 - 0.02, "lands on a face: angle {a}");
        assert!((w.bodies[i].pos.y - 0.5).abs() < 0.04);
    }

    #[test]
    fn a_stack_of_ten_stays_standing_without_sleep() {
        // The solver alone (warm starting, slop) holds a tall stack: nobody is allowed to sleep for 8 s.
        let mut w = World::default();
        w.add_ground(-10.0, 10.0, 0.0);
        let mut ids = vec![];
        for k in 0..10 {
            ids.push(w.add_block(Wood, 0.0, 0.5 + k as f64 * 1.0, 1.0, 1.0, 0.0));
        }
        for _ in 0..480 {
            w.step(DT);
            for b in &mut w.bodies {
                b.sleeping = false;
            }
        }
        let top = &w.bodies[*ids.last().unwrap()];
        assert!(top.pos.x.abs() < 0.05, "the top block stays over the base: x = {}", top.pos.x);
        assert!((top.pos.y - 9.5).abs() < 0.12, "the stack does not sink: y = {}", top.pos.y);
    }

    #[test]
    fn every_level_stands_still_once_built() {
        for (n, lv) in LEVELS.iter().enumerate() {
            let mut w = World::default();
            w.add_ground(-30.0, 70.0, 0.0);
            (lv.build)(&mut w);
            for b in &mut w.bodies {
                b.home = b.pos;
                b.home_angle = b.angle;
            }
            // The settling pass barely moves anything (the build is already at rest).
            let mut probe = w.clone();
            for _ in 0..90 {
                probe.step(DT);
            }
            for (i, b) in probe.bodies.iter().enumerate() {
                if matches!(b.kind, Kind::Block(_) | Kind::Foe(_)) {
                    let d = (b.pos - b.home).len();
                    let riding = lv.name.contains("Lift") || lv.name.contains("Summit");
                    assert!((riding && matches!(b.kind, Kind::Foe(_))) || d < 0.1, "level {} ({}): body {i} moved {d:.3} ({:?} from {:?}) while settling", n + 1, lv.name, b.pos, b.home);
                }
            }
            // After settling, three seconds of nothing leave it where it is and asleep (riders of a lift aside).
            let mut g = Game::new(n);
            for _ in 0..180 {
                g.step();
            }
            assert_eq!(g.foes_down, 0, "level {} ({}): a foe fell on its own", n + 1, lv.name);
            assert!(g.world.bodies.iter().all(|b| b.alive), "level {}: something broke on its own", n + 1);
            let drift = g.world.bodies.iter().filter(|b| matches!(b.kind, Kind::Block(_))).map(|b| (b.pos - b.home).len()).fold(0.0, f64::max);
            assert!(drift < 0.02, "level {} ({}): blocks drift {drift:.3} at rest", n + 1, lv.name);
            assert_eq!(g.foes_total, g.world.bodies.iter().filter(|b| matches!(b.kind, Kind::Foe(_))).count() as u32);
        }
    }

    #[test]
    fn a_hit_topples_a_stack() {
        let mut w = World::default();
        w.add_ground(-10.0, 30.0, 0.0);
        for k in 0..5 {
            w.add_block(Wood, 10.0, 0.4 + k as f64 * 0.8, 0.8, 0.8, 0.0);
        }
        settle(&mut w);
        assert_eq!(w.awake_count(), 0);
        let top = 5;
        w.add_mario(v2(5.0, 3.6), v2(16.0, 0.0));
        run(&mut w, 4.0);
        let t = &w.bodies[top];
        assert!((t.pos - t.home).len() > 1.0, "the top of the stack was knocked off: {:?} from {:?}", t.pos, t.home);
        assert!(w.bodies[1].alive && (w.bodies[1].pos - w.bodies[1].home).len() < 0.3, "the base block stays roughly in place");
    }

    #[test]
    fn the_sim_is_deterministic() {
        let play = || {
            let mut g = Game::new(2);
            g.fire(0.45, 0.7);
            g.finish_shot();
            g.fire(0.3, 0.8);
            g.finish_shot();
            (g.world.bodies.iter().map(|b| (b.pos.x.to_bits(), b.pos.y.to_bits(), b.angle.to_bits(), b.alive)).collect::<Vec<_>>(), g.foes_down, g.knocked_count(), g.world.steps)
        };
        assert_eq!(play(), play());
    }

    #[test]
    fn a_bobomb_blast_throws_blocks_and_defeats_foes() {
        let mut g = Game::new(3);
        let bomb = g.world.bodies.iter().position(|b| b.kind == Kind::Foe(FoeKind::Bobomb)).unwrap();
        let at = g.world.bodies[bomb].pos;
        g.defeat(bomb, Cause::Mario);
        assert!(g.events.iter().any(|e| matches!(e, Event::Boom { .. })));
        assert!(g.foes_down >= 1);
        for _ in 0..120 {
            g.step();
        }
        let thrown = g.world.bodies.iter().filter(|b| matches!(b.kind, Kind::Block(_)) && (!b.alive || (b.pos - b.home).len() > 0.5)).count();
        assert!(thrown >= 2, "the blast moved or broke {thrown} blocks around {at:?}");
    }

    #[test]
    fn mario_breaks_ice_and_bounces_off_stone() {
        let mut w = World::default();
        w.add_ground(-10.0, 40.0, 0.0);
        let ice = w.add_block(Ice, 10.0, 0.5, 1.0, 1.0, 0.0);
        let stone = w.add_block(Stone, 20.0, 0.5, 1.0, 1.0, 0.0);
        settle(&mut w);
        let mut g = Game { level: 0, world: w, phase: Phase::Aiming, shots_left: 2, shots_total: 2, shot_t: 0.0, settle_t: 0.0, mario: None, mario_slow_t: 0.0, mario_vel_before: V2::default(), foes_total: 1, foes_down: 0, blocks_total: 2, knocked: vec![false; 3], events: vec![], aim: (0.0, 1.0) };
        let m = g.world.add_mario(v2(7.0, 0.5), v2(18.0, 0.0));
        g.knocked.push(false);
        g.mario = Some(m);
        g.phase = Phase::Flying;
        for _ in 0..60 {
            g.step();
        }
        assert!(!g.world.bodies[ice].alive, "ice shatters");
        assert!(g.world.bodies[stone].alive, "stone holds");
    }

    #[test]
    fn a_foe_dies_from_a_fall_but_not_from_standing() {
        let mut g = Game::new(0);
        for _ in 0..300 {
            g.step();
        }
        assert_eq!(g.foes_down, 0);
        // Drop a Goomba from 4 m.
        let i = g.world.add_foe(FoeKind::Goomba, 30.0, 4.0);
        g.knocked.push(false);
        g.foes_total += 1;
        for _ in 0..120 {
            g.step();
        }
        assert!(!g.world.bodies[i].alive, "a 4 m fall defeats a Goomba");
    }

    #[test]
    fn shots_end_and_reload_and_the_last_one_ends_the_level() {
        let mut g = Game::new(0);
        assert_eq!(g.shots_left, 3);
        // Shots into the ground short of the hut.
        for k in 0..3 {
            assert!(g.fire(-0.1, 0.0), "shot {k} fires");
            assert!(!g.fire(0.5, 0.5), "no second shot while one flies");
            let mut steps = 0;
            while g.phase == Phase::Flying {
                g.step();
                steps += 1;
            }
            assert!(steps as f64 * DT <= SHOT_MAX + 0.05, "a shot lasts at most {SHOT_MAX} s");
        }
        assert_eq!(g.phase, Phase::Done { cleared: false });
        assert_eq!(g.stars(), 0);
    }

    #[test]
    fn preview_matches_the_real_flight() {
        let mut w = World::default();
        let (a, p) = (0.7, 0.6);
        let m = w.add_mario(muzzle(a), v2(a.cos(), a.sin()) * launch_speed(p));
        let dots = preview(a, p, 0.5, 30);
        for _ in 0..30 {
            w.step(DT);
        }
        let d = (w.bodies[m].pos - dots[29]).len();
        assert!(d < 0.15, "the dotted arc follows the real flight: {d}");
    }

    #[test]
    fn stars_need_spare_shots() {
        let bars = star_bars(2, 3);
        assert_eq!(stars_for(2 * FOE_POINTS, bars), 1);
        assert_eq!(stars_for(2 * FOE_POINTS + SHOT_POINTS + 3 * BLOCK_POINTS, bars), 2);
        assert_eq!(stars_for(2 * FOE_POINTS + 2 * SHOT_POINTS + 3 * BLOCK_POINTS, bars), 3);
    }

    /// Every level can be cleared: a bot searching angle and power for each shot earns at least one star.
    #[test]
    fn a_bot_clears_every_level() {
        let mut report = vec![];
        for n in 0..LEVELS.len() {
            let g = bot_play(n, 14, 8);
            report.push(format!("{} {}: {} stars, {}/{} foes, {} blocks, {} shots left, score {}", n + 1, LEVELS[n].name, g.stars(), g.foes_down, g.foes_total, g.knocked_count(), g.shots_left, g.score()));
            assert!(g.stars() >= 1, "the bot could not clear level {} ({}): {}", n + 1, LEVELS[n].name, report.last().unwrap());
        }
        eprintln!("{}", report.join("\n"));
    }

    /// Share of a fine grid of first shots that defeat every foe at once, per level.
    fn one_shot_share(level: usize) -> f64 {
        let base = Game::new(level);
        let (na, np) = (24, 12);
        let mut hits = 0;
        for ai in 0..na {
            for pi in 0..np {
                let mut g = base.clone();
                g.fire(0.02 + 1.3 * ai as f64 / (na - 1) as f64, 0.25 + 0.75 * pi as f64 / (np - 1) as f64);
                g.finish_shot();
                if g.foes_left() == 0 {
                    hits += 1;
                }
            }
        }
        hits as f64 / (na * np) as f64
    }

    /// The forts get harder: late ones are cleared in one shot by fewer aims than early ones.
    #[test]
    fn later_forts_are_harder_to_clear_in_one_shot() {
        let shares: Vec<f64> = (0..LEVELS.len()).map(one_shot_share).collect();
        eprintln!("one-shot clear share: {}", shares.iter().enumerate().map(|(i, s)| format!("{}:{:.3}", i + 1, s)).collect::<Vec<_>>().join(" "));
        let early = shares[..4].iter().sum::<f64>() / 4.0;
        let late = shares[8..].iter().sum::<f64>() / (shares.len() - 8) as f64;
        assert!(late < early, "early {early:.3} late {late:.3}");
    }

    #[test]
    fn a_shot_fast_forwards_to_the_same_end() {
        let mut a = Game::new(4);
        let mut b = a.clone();
        a.fire(0.5, 0.8);
        b.fire(0.5, 0.8);
        a.finish_shot();
        while b.phase == Phase::Flying {
            b.step();
        }
        assert_eq!(a.world.steps, b.world.steps);
        assert_eq!(a.foes_down, b.foes_down);
    }
}
