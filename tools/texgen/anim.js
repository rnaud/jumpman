// Procedural animation for the figures: no keyframes. A figure is a small skeleton (root, hips, chest, head, two-bone
// arms and legs, hands, feet, plus a skirt, a tail and held props); every clip is a function of time that returns a
// pose (where the hands and feet should be, how the hips, spine and head turn), and the solver places the bones with
// two-bone IK. Springs add overlap, and clips cross-fade. See ANIMATION.md.
import * as THREE from 'three';

const TAU = Math.PI * 2, PI = Math.PI, { sin, cos, abs, min, max, sqrt, tanh } = Math;
const clamp = (v, a = 0, b = 1) => max(a, min(b, v)), lerp = (a, b, t) => a + (b - a) * t, fract = (x) => x - Math.floor(x);
const k = (t, a, b) => { const x = clamp((t - a) / (b - a)); return x * x * (3 - 2 * x); }; // eased step from a to b
const bump = (t, a, b) => sin(PI * clamp((t - a) / (b - a))); // up and back down between a and b
const V = (x = 0, y = 0, z = 0) => new THREE.Vector3(x, y, z), Qn = () => new THREE.Quaternion(), E = new THREE.Euler();
const euler = (x, y, z) => Qn().setFromEuler(E.set(x, y, z, 'YXZ'));
export const SIDES = [['R', 1], ['L', -1]]; // R is the figure's +x side, as in characters.js
export const PARENT = { root: null, hips: 'root', skirt: 'hips', chest: 'hips', head: 'chest', tail: 'chest', armR: 'chest', foreR: 'armR', handR: 'foreR', propR: 'handR', armL: 'chest', foreL: 'armL', handL: 'foreL', propL: 'handL',
  thighR: 'hips', shinR: 'thighR', footR: 'shinR', thighL: 'hips', shinL: 'thighL', footL: 'shinL' };

/** Orientation with y along dir and x along hinge. */
function basisQ(d, h) { const z = V().crossVectors(h, d).normalize(), x = V().crossVectors(d, z); return Qn().setFromRotationMatrix(new THREE.Matrix4().makeBasis(x, d, z)); }
/** Two-bone IK: from a towards c, the middle joint pushed towards pole. Returns the joint, the end, and both bones' orientations. */
function ik(a, c, pole, l1, l2) {
  const n = c.clone().sub(a); let d = n.length(); if (d < 1e-6) { n.set(0, -1, 0); d = 1e-6; } n.divideScalar(d);
  const pp = pole.clone().addScaledVector(n, -pole.dot(n)); if (pp.lengthSq() < 1e-8) pp.set(n.y, n.z, n.x).addScaledVector(n, -pp.dot(n)); pp.normalize();
  const h = V().crossVectors(pp, n).normalize();
  if (l2 < 1e-5) { const b = a.clone().addScaledVector(n, l1), q = basisQ(n, h); return { b, c: b, qa: q, qb: q.clone() }; } // a one-piece limb just points at the target
  d = clamp(d, abs(l1 - l2) + 1e-4, (l1 + l2) * 0.9995);
  const ca = clamp((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d), -1, 1), u = n.clone().multiplyScalar(ca).addScaledVector(pp, sqrt(1 - ca * ca));
  const b = a.clone().addScaledVector(u, l1), cc = a.clone().addScaledVector(n, d), f = cc.clone().sub(b).normalize();
  return { b, c: cc, qa: basisQ(u, h), qb: basisQ(f, h) };
}

/** Build the skeleton from the joints a figure's builder reports (characters.js), scaled by s. */
export function makeRig(j, s = 1) {
  if (j.nodes) return makeBeast(j, s);
  const v = (a) => V(a[0] * s, a[1] * s, a[2] * s), o = { root: V(), hips: v(j.hips), chest: v(j.chest), head: v(j.head), tail: v(j.tail || j.head) }, R = { o, s, H: j.H * s, toon: !!j.toon, real: !!j.real, stride: j.stride ?? 1, carry: j.carry || {}, arm: {}, leg: {} };
  o.skirt = o.hips.clone();
  for (const [S] of SIDES) {
    Object.assign(o, { ['arm' + S]: v(j.sh[S]), ['fore' + S]: v(j.el[S]), ['hand' + S]: v(j.wr[S]), ['prop' + S]: v((j.grip && j.grip[S]) || j.wr[S]), ['thigh' + S]: v(j.hip[S]), ['shin' + S]: v(j.kn[S]), ['foot' + S]: v(j.an[S]) });
    for (const [key, A, B, C, pole] of [['arm', 'arm', 'fore', 'hand', v(j.pole[S])], ['leg', 'thigh', 'shin', 'foot', V(0, 0, 1)]]) {
      const a = o[A + S], b = o[B + S], c = o[C + S], l1 = a.distanceTo(b), l2 = b.distanceTo(c), mid = b.clone().sub(a).addScaledVector(c.clone().sub(a).normalize(), -b.clone().sub(a).dot(c.clone().sub(a).normalize()));
      const p0 = mid.length() > l1 * 0.03 ? mid.normalize() : pole.normalize(), r = ik(a, c, p0, l1, l2);
      R[key][S] = { l1, l2, len: l1 + l2, r0: c.clone().sub(a), pole0: p0, iu: r.qa.invert(), il: r.qb.invert() };
    }
  }
  R.L = (R.leg.R.len + R.leg.L.len) / 2; R.A = (R.arm.R.len + R.arm.L.len) / 2; R.mx = abs(o.armR.x) / R.A; // mx: how far in the centre line is from a shoulder, in arm lengths
  R.blend = j.blend.map((y) => y * s); R.skirt = j.skirt && { d: (j.hips[1] - j.skirt.y) * s, top: j.skirt.top.map((x) => x * s), hem: j.skirt.hem.map((x) => x * s) }; R.kneel = !!R.skirt && R.skirt.d > R.L * 0.6; R.kneelY = ((j.legR || 0.03) * 2.6 * s + (j.thighR || j.legR || 0.04) * s - o.hips.y) / ((R.leg.R.len + R.leg.L.len) / 2);
  R.thighR = (j.thighR || j.legR || 0.04) * s; R.sole = (j.sole || [0.1, 0.04]).map((x) => x * s).concat(o.footR.y); R.legR = (j.legR || 0.03) * s; R.armR = (j.armR || 0.025) * s; R.propLow = { R: j.propLow?.R ?? 1, L: j.propLow?.L ?? 0 }; // sole: how far the toe and heel reach from the ankle, and how high the ankle is
  R.thick = (j.thick || 0.1) * s; R.seat = 1 - (o.hips.y - (j.seatH || 0.08) * s) / R.L; R.heel = ((j.heelH || 0.03) * s - o.footR.y) / R.L; // lying, sitting: how high the back, the seat and the heels rest
  R.hr = ((j.handR || 0.04) * s) / R.A; R.chin = (o.head.y - o.armR.y) / R.A + 0.1; R.face = ((j.faceZ || 0.1) * s - o.armR.z) / R.A; // where the chin is from a shoulder, in arm lengths
  R.clips = CLIPS; R.parent = PARENT; R.root = 'chest';
  R.solids = (j.solids || []).map(([bone, c, r]) => ({ bone, c: v(c).sub(o[bone]), r: v(r) })); R.handR = (j.handR || 0.04) * s; R.foot = (j.foot || 0.1) * s;
  return R;
}

// ---- poses. Lengths are in leg lengths (hips, feet), arm lengths (hands) or heights (root); angles in radians.
//  rx ry rz: the whole body turned (about the feet, or about mid-body as `mid` goes to 1); y z: lifted, moved forward
//  hx hy hz, hrx hry hrz: hips moved and turned; cx cy cz: chest turned on the hips; nx ny nz: head turned on the chest
//  per side S: aSx aSy aSz the hand, from the shoulder in the chest's frame (x out to the side, y up, z forward), with weight aSw
//  (0 keeps the figure's own arm pose, swung forward by aSs), elbow towards aSpx aSpy aSpz; fSx fSy fSz the foot from where it
//  stands (x out, y up, z forward), toe down by fSp, turned out by fSw, knee out by fSk
//  gr 1: on the ground (nothing may go under the floor), 2: resting on it wherever the pose leaves the body (a roll), 0: in the air; stow: held things put away
//  sq squash; grip 1: a held prop is aimed by gx gy gz (in the chest's frame) instead of staying upright; look: how much the head may follow a target
const DEF = { rx: 0, ry: 0, rz: 0, y: 0, z: 0, mid: 0, hx: 0, hy: 0, hz: 0, hrx: 0, hry: 0, hrz: 0, cx: 0, cy: 0, cz: 0, nx: 0, ny: 0, nz: 0, sq: 1, grip: 0, gx: 0, gy: 0, gz: 0, look: 1, gr: 1, stow: 0, use: 0 };
for (const [S] of SIDES) Object.assign(DEF, { [`a${S}x`]: 0.2, [`a${S}y`]: -0.9, [`a${S}z`]: 0.1, [`a${S}w`]: 0, [`a${S}s`]: 0, [`a${S}px`]: 0.5, [`a${S}py`]: -0.3, [`a${S}pz`]: -1, [`f${S}x`]: 0, [`f${S}y`]: 0, [`f${S}z`]: 0, [`f${S}p`]: 0, [`f${S}w`]: 0, [`f${S}k`]: 0 });
const KEYS = Object.keys(DEF);
const arm = (p, S, x, y, z, w = 1, px, py, pz) => { p[`a${S}x`] = x; p[`a${S}y`] = y; p[`a${S}z`] = z; p[`a${S}w`] = w; if (px != null) { p[`a${S}px`] = px; p[`a${S}py`] = py; p[`a${S}pz`] = pz; } };
const arms = (p, ...a) => { arm(p, 'R', ...a); arm(p, 'L', ...a); };
const foot = (p, S, x, y, z, pitch = 0, knee = 0) => { p[`f${S}x`] = x; p[`f${S}y`] = y; p[`f${S}z`] = z; p[`f${S}p`] = pitch; p[`f${S}k`] = knee; };
const feet = (p, ...a) => { foot(p, 'R', ...a); foot(p, 'L', ...a); };
const mix = (a, b, t) => a.map((x, i) => lerp(x, b[i], t));
const reach = (st) => 1 - sqrt(max(0.05, 1 - (st / 2) ** 2)); // how far the hips must drop for the legs to span a stride

/** A walking cycle from a gait clock (after the playground study): a foot stands for `duty` of the cycle and slides back, then swings forward on an arc. */
function gait(p, c, g) {
  const st = g.stride * c.R.stride, ph = c.ph, w = TAU * ph, run = g.duty < 0.5, sgn = st < 0 ? -1 : 1;
  for (const [S, s, off] of [['R', 1, 0], ['L', -1, 0.5]]) {
    const f = fract(ph + off); let z, y = 0, pitch = 0;
    if (f < g.duty) { const u = f / g.duty; z = (0.5 - u) * st; pitch = (u > 0.7 ? ((u - 0.7) / 0.3) * 0.55 : u < 0.12 ? -(1 - u / 0.12) * 0.3 : 0) * (g.roll ?? 1) * sgn; }
    else { const u = (f - g.duty) / (1 - g.duty), e = u * u * (3 - 2 * u); z = (-0.5 + e) * st; y = sin(PI * u) * g.lift * (c.R.toon ? 0.7 : 1); pitch = (lerp(0.55, -0.3, u) + sin(PI * u) * 0.3) * (g.roll ?? 1) * sgn; }
    foot(p, S, g.wide || 0, y, z, pitch);
    const sw = (s > 0 ? -1 : 1) * cos(w) * g.arm * sgn * (c.R.carry[S] ? 0.25 : 1);
    if (g.pump && !c.R.carry[S]) arm(p, S, 0.17, -0.55 + 0.22 * max(0, sw / g.arm), 0.5 * sw / g.arm + 0.12, g.pump, 0.35, -0.2, -1); // running: elbows bent, fists pumping
    p[`a${S}s`] = sw;
  }
  p.hy = -(g.crouch || 0) - reach(abs(st)) * 1.05 + (run ? -1 : 1) * g.bob * cos(2 * TAU * (ph - g.duty / 2)) - g.bob;
  p.hry = -g.twist * cos(w) * sgn; p.cy = g.twist * 1.7 * cos(w) * sgn; p.hx = (g.sway || 0) * sin(w); p.hrz = -(g.sway || 0) * 1.5 * sin(w); p.cz = (g.sway || 0) * 2 * sin(w);
  p.rx = g.lean; p.nx = -g.lean * 0.6 + 0.02 * cos(2 * w); p.cx = g.bob * 0.6 * cos(2 * w + 1);
}
const WALK = { stride: 0.62, lift: 0.13, duty: 0.62, arm: 0.45, bob: 0.018, lean: 0.04, twist: 0.1, sway: 0.02, v: 0.95 };
const RUN = { stride: 1.12, lift: 0.3, duty: 0.38, arm: 0.9, bob: 0.04, lean: 0.26, twist: 0.16, sway: 0.01, v: 3.4, pump: 0.85 };
const tuck = (p, a) => { feet(p, 0.02, 0.38 * a, 0.2 * a, 0.5 * a, 0.25 * a); p.cx = 0.5 * a; p.nx = 0.3 * a; arms(p, 0.3, -0.5, 0.5, a, 0.8, -0.3, -0.3); };
const arc = (c, t, t0, t1, h) => { if (c.show) { const u = clamp((t - t0) / (t1 - t0)); return 4 * h * u * (1 - u) + (u > 0 && u < 1 ? 0.06 : 0); } return 0; }; // on show a jump goes up and comes down; in a world the game moves the figure
const breathe = (p, t, a = 1) => { const b = sin(t * 1.8); p.cx += 0.015 * a * b; p.hy -= 0.005 * a * (1 + b); p.aRs += 0.02 * b; p.aLs += 0.02 * b; };

/** In a long skirt a figure sits on its heels, knees forward, and the skirt settles round it. */
function kneel(p, t, c, asleep) { const b = sin(t * (asleep ? 1.1 : 1.8)); p.hy = c.R.kneelY; p.hz = -0.12; feet(p, 0.02, 0, -0.42, 1.45, 0.05); p.cx = asleep ? 0.3 + 0.03 * b : 0.06 + 0.015 * b; p.nx = asleep ? 0.5 + 0.04 * b : 0; p.nz = asleep ? 0.15 : 0; arms(p, -c.R.mx * 0.5, -0.62, 0.45, 1, 0.8, -0.5, -0.2); if (asleep) p.look = 0; }
/** The clips. dur 0: loops for ever. fn(p, t, c): fill pose p at time t; c has ph (gait clock, in cycles), R (the rig), show (viewer, not a world). */
export const CLIPS = {
  // ---- posts: what people do when they are at work (app.js gives a placed person one of these instead of the idle)
  seat: { label: 'Sit on a chair', group: 'People', fn(p, t, c) { const G = c.R.leg.R, th = G.l1 / c.R.L, up = max(0, (c.R.sitH || 0) - (c.R.o.hips.y - G.l1)); p.stow = 0; p.hy = -th; p.hz = -th * 0.25; p.hrx = -0.06; feet(p, 0.03, -up / c.R.L, th * 0.82, up ? 0.25 : 0, 0.05); if (up) { p.y = up / c.R.H; p.gr = 0; } /* on a seat higher than the knee the whole figure is lifted and the feet hang */ arms(p, 0.12, -0.72, 0.42, 1, 0.9, -0.2, -0.6); p.cx = 0.05 + 0.012 * sin(t * 1.7); p.ny = 0.12 * sin(t * 0.31) * sin(t * 0.17 + 1); } },
  desk: { label: 'Sit and type', group: 'People', fn(p, t, c) { CLIPS.seat.fn(p, t, c); const a = (S, f) => arm(p, S, 0.02, -0.5 + 0.025 * sin(t * f), 0.62 + 0.04 * sin(t * f * 0.37 + 1), 1, 0.9, -0.5, -0.3); a('R', 9.1); a('L', 7.3); p.cx = 0.14; p.nx = 0.1 + 0.05 * sin(t * 0.4); p.ny = 0.1 * sin(t * 0.23); p.use = 1; } },
  work: { label: 'Work at a console', group: 'People', fn(p, t) { breathe(p, t, 0.5); const a = (S, f, o) => arm(p, S, 0.04, -0.42 + 0.04 * sin(t * f + o), 0.66 + 0.05 * sin(t * f * 0.41 + o), 1, 0.9, -0.5, -0.3); a('R', 5.3, 0); a('L', 3.9, 2); p.cx = 0.1; p.nx = -0.04 + 0.05 * sin(t * 0.5); p.ny = 0.25 * tanh(sin(t * 0.33) * 3) * (0.5 + 0.5 * sin(t * 0.11)); p.use = 1; } },
  guard: { label: 'Stand guard', group: 'People', fn(p, t) { breathe(p, t, 0.6); feet(p, 0.07, 0, 0); p.hy -= 0.012; arm(p, 'L', -0.22, -0.78, -0.24, 1, 0.6, 0.2, -1); p.cx = -0.04; p.ny = 0.5 * tanh(sin(t * 0.21) * 4) * (0.5 + 0.5 * sin(t * 0.13 + 2)); } },
  // ---- standing and moving
  idle: { label: 'Idle (breathing, shifting weight)', group: 'Moving', fn(p, t) { breathe(p, t); const w = tanh(sin(t * 0.45) * 2.2); p.hx = 0.035 * w; p.hrz = 0.035 * w; p.cz = -0.05 * w; p.ny = 0.3 * sin(t * 0.37) * sin(t * 0.23 + 1); p.nz = 0.03 * w; } },
  walk: { label: 'Walk', group: 'Moving', gait: WALK, fn(p, t, c) { gait(p, c, WALK); } },
  run: { label: 'Run', group: 'Moving', gait: RUN, fn(p, t, c) { gait(p, c, RUN); } },
  sneak: { label: 'Tiptoe', group: 'Moving', gait: { stride: 0.34, lift: 0.2, duty: 0.7, arm: 0, bob: 0.01, lean: 0.16, twist: 0.05, crouch: 0.1, roll: 0.3, v: 0.4 }, fn(p, t, c) { gait(p, c, this.gait); arms(p, 0.3, -0.35, 0.42, 0.9, 0.8, -0.5, -0.4); p.nx = -0.1; p.ny = 0.25 * sin(c.ph * TAU * 0.5); } },
  back: { label: 'Walk backwards', group: 'Moving', gait: { ...WALK, stride: -0.45, arm: 0.3, lean: -0.03, v: 0.6 }, fn(p, t, c) { gait(p, c, this.gait); } },
  strafe: { label: 'Sidestep', group: 'Moving', fn(p, t) { const w = t * 5, a = 0.5 + 0.5 * sin(w), b = 0.5 + 0.5 * sin(w - 1.9); foot(p, 'R', 0.3 * a, 0.1 * max(0, cos(w)), 0); foot(p, 'L', -0.3 * b + 0.3, 0.1 * max(0, cos(w - 1.9)), 0); p.hx = 0.15 * (a + b) - 0.02; p.hy = -0.08; arms(p, 0.35, -0.45, 0.35, 0.8); p.cx = 0.08; } },
  lurch: { label: 'Lurch (arms out)', group: 'Moving', gait: { stride: 0.4, lift: 0.06, duty: 0.72, arm: 0, bob: 0.02, lean: 0.12, twist: 0.14, sway: 0.05, roll: 0.3, v: 0.35 }, fn(p, t, c) { gait(p, c, this.gait); const w = c.ph * TAU; arm(p, 'R', 0.05, 0.02 + 0.06 * sin(w), 0.92, 1, 0.5, -0.8, 0); arm(p, 'L', 0.05, -0.05 - 0.06 * sin(w), 0.9, 1, 0.5, -0.8, 0); p.nz = 0.25 + 0.05 * sin(w); p.nx = 0.1; } },
  chase: { label: 'Chase (arms out)', group: 'Moving', gait: { stride: 0.9, lift: 0.18, duty: 0.5, arm: 0, bob: 0.035, lean: 0.24, twist: 0.14, sway: 0.03, v: 2.4 }, fn(p, t, c) { gait(p, c, this.gait); const w = c.ph * TAU; arm(p, 'R', 0.08, 0.05 + 0.08 * sin(w), 0.92, 1, 0.5, -0.8, 0); arm(p, 'L', 0.08, 0.0 - 0.08 * sin(w), 0.9, 1, 0.5, -0.8, 0); p.nx = -0.15; p.nz = 0.2; } },
  push: { label: 'Push', group: 'Moving', gait: { stride: 0.42, lift: 0.07, duty: 0.7, arm: 0, bob: 0.01, lean: 0.34, twist: 0.04, crouch: 0.06, roll: 0.6, v: 0.4 }, fn(p, t, c) { p.stow = 1; gait(p, c, this.gait); arms(p, 0.08, 0.0, 0.88, 1, 0.6, -0.7, 0); p.nx = -0.3; } },
  carry: { label: 'Carry overhead', group: 'Moving', gait: { ...WALK, stride: 0.5, arm: 0, v: 0.7 }, fn(p, t, c) { p.stow = 1; gait(p, c, this.gait); arms(p, 0.22, 0.9, 0.12, 1, 1, 0, -0.2); p.nx = -0.05; } },
  hold: { label: 'Hold overhead', group: 'Moving', fn(p, t) { p.stow = 1; arms(p, 0.22, 0.9, 0.12, 1, 1, 0, -0.2); p.nx = -0.05; breathe(p, t, 0.7); p.hy -= 0.02; } },
  turn: { label: 'Turn on the spot', group: 'Moving', dur: 0.26, fn(p, t) { const a = bump(t, 0, 0.26); p.hy = -0.05 * a; p.cy = -0.5 * (1 - k(t, 0, 0.22)); p.ny = 0.4 * (1 - k(t, 0, 0.14)); foot(p, 'R', 0, 0.07 * bump(t, 0, 0.14), 0); foot(p, 'L', 0, 0.07 * bump(t, 0.1, 0.26), 0); arms(p, 0.42, -0.75, 0.05, a); } },
  yawn: { label: 'Yawn (idle)', one: true, group: 'Moving', dur: 2.8, fn(p, t, c) { const a = k(t, 0, 0.6) * (1 - k(t, 2.2, 2.8)), s = bump(t, 0.4, 2.3); p.cx = -0.16 * a; p.nx = -0.3 * a; p.hy = 0.012 * s; arm(p, 'R', -c.R.mx * 0.4, c.R.chin + 0.02, c.R.face + 0.1, a, 1, -0.3, 0); arm(p, 'L', 0.75, 0.25 * s - 0.1, -0.1, a * 0.9, 0.3, -0.5, -0.8); p.look = 0; } },
  stretch: { label: 'Stretch (idle)', group: 'Moving', dur: 3.0, fn(p, t) { const a = k(t, 0, 0.7) * (1 - k(t, 2.3, 3.0)), w = sin(t * 2.1) * k(t, 0.7, 1.2) * (1 - k(t, 2.0, 2.4)); arms(p, 0.3, 0.92, -0.05, a, 1, 0, -0.3); p.cx = -0.14 * a; p.cz = 0.18 * w; p.hx = 0.03 * w; p.hy = 0.015 * a; p.nx = -0.2 * a; p.stow = 1; p.look = 0; } },
  crouch: { label: 'Crouch', group: 'Moving', fn(p, t) { p.hy = -0.42; p.hz = -0.12; p.hrx = 0.3; p.cx = 0.35; p.nx = -0.45; feet(p, 0.06, 0, 0.05, 0, 0.5); arms(p, 0.4, -0.62, 0.4, 0.9); breathe(p, t, 0.6); } },
  crawl: { label: 'Crawl', group: 'Moving', fn(p, t, c) { p.stow = 1; const w = c.ph * TAU; p.hy = -0.52; p.hz = -0.3; p.hrx = 1.2; p.cx = 0.15; p.nx = -1.0; p.hry = 0.08 * sin(w); p.look = 0;
    for (const [S, s] of SIDES) { const q = sin(w + (s > 0 ? 0 : PI)), u = max(0, cos(w + (s > 0 ? 0 : PI))); arm(p, S, 0.12, 0.25 * q + 0.1 + 0.0, 0.86 - 0.12 * u, 1, 0.9, 0, -0.4); foot(p, S, 0.04, 0.1 + 0.06 * max(0, -cos(w + (s > 0 ? 0 : PI))), -0.82 + 0.16 * -q, 1.2, 0.1); } } },
  skid: { label: 'Skid and turn', group: 'Moving', fn(p, t) { p.rx = -0.22; p.hy = -0.14; foot(p, 'R', 0.05, 0, 0.42, -0.3); foot(p, 'L', 0.05, 0, -0.05, 0); arm(p, 'R', 0.75, -0.25, 0.3); arm(p, 'L', 0.7, -0.1, -0.2); p.cy = 0.25; p.nx = 0.15; } },
  // ---- in the air
  jump: { label: 'Jump', group: 'Jumping', dur: 0.95, air: [0.14, 0.86], fn(p, t, c) { p.gr = t < 0.13 ? 1 : 0; const a = bump(t, 0, 0.16), up = k(t, 0.1, 0.22), dn = k(t, 0.48, 0.7); p.hy = -0.28 * a; p.cx = 0.3 * a; p.y = arc(c, t, 0.14, 0.86, 0.5);
    arm(p, 'R', ...mix(c.R.toon ? [0.62, 0.78, 0.05] : [0.12, 0.95, 0.12], [0.85, 0.3, 0.05], dn), up); arm(p, 'L', ...mix(c.R.toon ? [0.7, -0.5, -0.2] : [0.35, -0.6, -0.35], [0.85, 0.3, 0.05], dn), up); /* a fist up (out past a big head, where it can be seen from behind), the other arm back; both out to the sides coming down */
    const ld = 1 - k(t, 0.74, 0.9), A = c.R.toon ? 2.4 : 1; /* stub legs need a bigger move to show at all */ foot(p, 'R', 0.02, lerp(0.3, 0.06, dn) * up * ld * A, lerp(0.18, 0.05, dn) * up * A, 0.5 * up * ld, 0.1); foot(p, 'L', 0.02, 0.08 * up * ld * A, lerp(-0.22, -0.05, dn) * up * A, 0.7 * up * ld); p.nx = lerp(-0.2, 0.15, dn) * up; p.rx = lerp(-0.16, 0.18, dn) * up * ld; p.mid = up; /* the whole body leans back on the way up and forward on the way down */ p.sq = 1 - 0.12 * a + 0.1 * bump(t, 0.14, 0.4); } },
  double: { label: 'Double jump', group: 'Jumping', dur: 1.0, air: [0.02, 0.9], fn(p, t, c) { p.gr = 0; const up = k(t, 0, 0.14), dn = k(t, 0.55, 0.8); p.y = arc(c, t, 0, 0.95, 0.75); arms(p, ...mix([0.8, 0.62, -0.1], [0.92, 0.12, 0.05], dn), up); const A = c.R.toon ? 2.2 : 1, ld = 1 - k(t, 0.78, 0.95); foot(p, 'R', 0.06, lerp(0.22, 0.34, dn) * up * ld * A, lerp(-0.28, 0.12, dn) * up * A, 0.8 * up * ld); foot(p, 'L', 0.06, lerp(0.22, 0.1, dn) * up * ld * A, lerp(-0.28, -0.1, dn) * up * A, 0.8 * up * ld); p.cx = -0.2 * up * (1 - dn); p.nx = -0.25 * up * (1 - dn); p.rx = lerp(-0.3, 0.22, dn) * up * ld; p.mid = up; /* arched back with both heels kicked up behind, then one knee comes through for the landing */ p.sq = 1 + 0.1 * bump(t, 0, 0.3); } },
  triple: { label: 'Triple jump (somersault)', group: 'Jumping', dur: 1.1, air: [0.06, 0.95], fn(p, t, c) { p.stow = 1; p.gr = 0; const u = clamp((t - 0.08) / 0.72), a = k(t, 0, 0.12) * (1 - k(t, 0.74, 0.9)); p.y = arc(c, t, 0, 1.05, 1.0); p.rx = TAU * u; p.mid = a; tuck(p, a); p.look = 0; } },
  backflip: { label: 'Backflip', group: 'Jumping', dur: 1.0, air: [0.1, 0.94], fn(p, t, c) { p.stow = 1; p.gr = t < 0.09 ? 1 : 0; const u = clamp((t - 0.1) / 0.68), a = k(t, 0.06, 0.2) * (1 - k(t, 0.72, 0.9)), an = bump(t, 0, 0.14); p.y = arc(c, t, 0.08, 0.95, 0.85); p.z = c.show ? 0 : 0; p.hy = -0.3 * an; p.rx = -TAU * u; p.mid = a; tuck(p, a); p.look = 0; } },
  sideflip: { label: 'Side flip', group: 'Jumping', dur: 1.0, air: [0.05, 0.94], fn(p, t, c) { p.stow = 1; p.gr = 0; const u = clamp((t - 0.05) / 0.72), a = k(t, 0, 0.14) * (1 - k(t, 0.72, 0.9)); p.y = arc(c, t, 0, 0.95, 0.85); p.rz = TAU * u; p.mid = a; arms(p, 0.9, 0.35, 0, a); feet(p, 0.12 * a, 0.12 * a, 0, 0.5 * a); p.look = 0; } },
  long: { label: 'Long jump', group: 'Jumping', dur: 1.0, air: [0.08, 0.78], fn(p, t, c) { p.stow = 1; p.gr = 0; const a = k(t, 0, 0.15), b = 1 - k(t, 0.8, 0.98), w = a * b; p.y = arc(c, t, 0, 0.98, 0.3); p.rx = 0.85 * w; p.mid = w; arms(p, 0.18, 0.92, 0.2, w, 1, 0, -0.2); foot(p, 'R', 0.03, 0.05 * w, -0.1 * w, 0.9 * w); foot(p, 'L', 0.03, 0.14 * w, -0.2 * w, 0.9 * w); p.nx = -0.6 * w; } },
  fall: { label: 'Fall', group: 'Jumping', fn(p, t, c) { p.y = c.show ? 0.14 : 0; p.gr = 0; const w = t * 9; arm(p, 'R', 0.78, 0.35 + 0.12 * sin(w), 0.1); arm(p, 'L', 0.78, 0.35 + 0.12 * sin(w + 2), 0.1); foot(p, 'R', 0.05, 0.1 + 0.05 * sin(w), 0.08 * cos(w), 0.5); foot(p, 'L', 0.05, 0.1 - 0.05 * sin(w), -0.08 * cos(w), 0.5); p.nx = 0.2; p.cx = 0.1; } },
  land: { label: 'Land', group: 'Jumping', dur: 0.45, fn(p, t) { const a = 1 - k(t, 0.05, 0.42), b = bump(t, 0, 0.3); p.hy = -0.36 * a; p.hz = -0.06 * a; p.cx = 0.4 * a; p.nx = -0.2 * a; arms(p, 0.55, -0.55, 0.25, a); feet(p, 0.05 * a, 0, 0, 0, 0.3 * a); p.sq = 1 - 0.16 * b; } },
  pound: { label: 'Ground pound', group: 'Jumping', dur: 1.1, fn(p, t, c) { p.stow = 1; p.gr = t > 0.62 ? 1 : 0; const u = clamp(t / 0.28), s = k(t, 0.2, 0.34), l = k(t, 0.62, 0.7); p.y = c.show ? lerp(0.6, 0, clamp((t - 0.3) / 0.32) ** 2) * (t < 0.3 ? 1 : 1) : 0; p.rx = TAU * u; p.mid = 1 - l; const a = 1 - s; tuck(p, a * (1 - l));
    if (s) { const w = s * (1 - k(t, 0.8, 1.05)); foot(p, 'R', 0.08, 0.34 * w, 0.62 * w, -0.4 * w); foot(p, 'L', 0.08, 0.34 * w, 0.62 * w, -0.4 * w); p.hy = -0.34 * w * l; arms(p, 0.5, 0.75, 0.1, w * (1 - l) + 0); p.cx = -0.1 * w; } p.sq = 1 - 0.2 * bump(t, 0.62, 0.85); p.look = 0; } },
  wallkick: { label: 'Wall kick', group: 'Jumping', dur: 0.8, air: [0.06, 0.6], fn(p, t, c) { p.gr = 0; const a = k(t, 0, 0.1) * (1 - k(t, 0.6, 0.8)); p.y = arc(c, t, 0, 0.8, 0.55); p.rx = 0.25 * a; foot(p, 'R', 0.03, 0.12 * a, -0.5 * a, 0.9 * a); foot(p, 'L', 0.03, 0.3 * a, 0.2 * a, 0.3 * a); arm(p, 'R', 0.35, 0.7, 0.35, a); arm(p, 'L', 0.5, -0.5, -0.4, a); p.cy = -0.3 * a; } },
  ledge: { label: 'Hang from a ledge', group: 'Jumping', fn(p, t, c) { p.y = c.show ? 0.14 : 0; p.stow = 1; p.gr = 0; const w = sin(t * 2.2); arms(p, 0.1, 0.98, 0.22, 1, 1, 0, -0.5); p.rz = 0.03 * w; feet(p, 0, 0.02, -0.03 + 0.03 * w, 0.6); p.nx = -0.35; p.look = 0.3; } },
  climbup: { label: 'Climb up', group: 'Jumping', dur: 0.6, fn(p, t, c) { p.stow = 1; p.gr = 0; const a = k(t, 0, 0.45), b = 1 - k(t, 0.3, 0.6); arms(p, ...mix([0.1, 0.98, 0.22], [0.3, -0.75, 0.25], a), b + 0.0, 1, 0, -0.5); p.cx = 0.5 * bump(t, 0, 0.6); foot(p, 'R', 0.05, 0.4 * bump(t, 0.05, 0.5), 0.3 * bump(t, 0.05, 0.5), 0, 0.2); p.hy = -0.25 * bump(t, 0.15, 0.6); p.y = c.show ? lerp(0, 0.62, a) : 0; } },
  // ---- acting on things
  punch: { label: 'Punch', one: true, group: 'Fighting', dur: 0.45, fn(p, t) { const w = bump(t, 0, 0.14), s = k(t, 0.1, 0.17) * (1 - k(t, 0.26, 0.44)); arm(p, 'R', ...mix([0.35, -0.25, -0.35], [-0.15, 0.02, 0.98], s), max(w, s), 0.6, -0.6, -0.5); arm(p, 'L', 0.1, -0.2, 0.45, max(w, s) * 0.9); p.cy = -0.45 * w * (1 - s) + 0.5 * s; p.hry = 0.15 * s; foot(p, 'L', 0, 0.05 * bump(t, 0.08, 0.2), 0.25 * s); p.hz = 0.1 * s; p.hy = -0.06 * s - reach(0.25) * s; p.cx = 0.12 * s; } },
  kick: { label: 'Kick', group: 'Fighting', dur: 0.55, fn(p, t) { const w = bump(t, 0, 0.2), s = k(t, 0.12, 0.2) * (1 - k(t, 0.3, 0.52)); foot(p, 'R', 0.03, lerp(0.25 * w, 0.52, s), lerp(-0.15 * w, 0.72, s), -0.3 * s, 0.1); p.rx = -0.16 * s; p.hx = -0.06 * max(w, s); p.hy = -0.03; arm(p, 'R', 0.6, -0.35, -0.3, max(w, s)); arm(p, 'L', 0.55, -0.2, 0.4, max(w, s)); p.cy = 0.2 * s; } },
  slash: { label: 'Slash', group: 'Fighting', dur: 0.55, fn(p, t) { const w = k(t, 0, 0.14), s = k(t, 0.14, 0.26), o = 1 - k(t, 0.36, 0.54), a = max(w * (1 - s), s) * o; arm(p, 'R', ...mix([0.85, -0.05, -0.15], [-0.35, -0.35, 0.75], s), a + (w - a) * o, 0.4, -0.8, -0.3); arm(p, 'L', 0.55, -0.4, -0.1, w * o); p.cy = lerp(-0.6, 0.7, s) * w * o; p.hry = lerp(-0.15, 0.2, s) * w * o;
    foot(p, 'R', 0, 0.04 * bump(t, 0.1, 0.24), 0.3 * s * o); p.hz = 0.12 * s * o; p.hy = -(0.05 + reach(0.3)) * s * o; p.grip = w * o; p.gx = 1.45; p.gy = lerp(-1.2, 0.8, s); } },
  chop: { label: 'Overhead chop', group: 'Fighting', dur: 0.65, fn(p, t) { const w = k(t, 0, 0.2), s = k(t, 0.22, 0.33), o = 1 - k(t, 0.45, 0.64); arm(p, 'R', ...mix([0.2, 0.98, -0.15], [-0.05, -0.3, 0.9], s), w * o, 0.9, 0, -0.3); arm(p, 'L', 0.4, -0.5, 0.2, w * o); p.cx = lerp(-0.25, 0.45, s) * w * o; p.hy = -0.12 * s * o; p.nx = lerp(-0.2, 0.1, s) * w * o; p.grip = w * o; p.gx = lerp(-0.6, 1.3, s); } },
  // thrust: the elbow is out to the side and the shaft passes under the arm, not along the forearm
  thrust: { label: 'Thrust', group: 'Fighting', dur: 0.6, fn(p, t) { const w = k(t, 0, 0.16), s = k(t, 0.16, 0.26), o = 1 - k(t, 0.4, 0.58); arm(p, 'R', ...mix([0.3, -0.15, -0.45], [0.15, -0.35, 0.8], s), w * o, 1, 0.3, -0.3); arm(p, 'L', 0.3, -0.3, 0.45, w * o); foot(p, 'R', 0.02, 0.04 * bump(t, 0.14, 0.26), 0.5 * s * o); p.hz = 0.2 * s * o; p.hy = -(0.08 + reach(0.5)) * s * o; p.cx = 0.3 * s * o; p.cy = lerp(-0.4, 0.3, s) * w * o; p.nx = -0.2 * s * o; p.grip = w * o; p.gx = 1.45; p.gy = 0.15; } },
  block: { label: 'Block', group: 'Fighting', fn(p, t) { p.use = 1; p.hy = -0.16; arm(p, 'L', -0.2, -0.12, 0.6, 1, 0.4, -0.9, 0); arm(p, 'R', 0.45, -0.5, -0.25, 1); foot(p, 'L', 0.04, 0, 0.22, 0, 0.1); foot(p, 'R', 0.06, 0, -0.12, 0, 0.3); p.cy = 0.35; p.ny = -0.3; p.cx = 0.12; breathe(p, t, 0.5); } },
  dive: { label: 'Dive', group: 'Jumping', dur: 0.9, fn(p, t, c) { p.stow = 1; p.gr = 0; const a = k(t, 0, 0.12); p.y = arc(c, t, 0, 0.9, 0.12); p.rx = 1.42 * a; p.mid = a; arms(p, 0.14, 0.96, 0.16, a, 1, 0, -0.2); feet(p, 0.03, 0.03 * a, -0.12 * a, 1.1 * a); p.nx = -0.95 * a; p.look = 0; } },
  slide: { label: 'Belly slide', group: 'Jumping', fn(p, t) { p.stow = 1; p.gr = 2; p.rx = 1.5; p.mid = 1; arms(p, 0.2, 0.9, 0.3 + 0.02 * sin(t * 9), 1, 1, 0, -0.2); feet(p, 0.05, 0.02, -0.1, 1.2); p.nx = -1.0; p.look = 0; } },
  slidekick: { label: 'Slide kick', group: 'Jumping', fn(p, t) { p.stow = 1; p.gr = 2; p.rx = -1.0; p.mid = 1; p.cx = 0.35; p.nx = 0.5; foot(p, 'R', 0.03, 0.0, 0.3, -0.5); foot(p, 'L', 0.05, 0.22, 0.05, 0.3, 0.4); arm(p, 'R', 0.5, -0.5, -0.5, 1); arm(p, 'L', 0.45, -0.3, 0.3, 1); p.look = 0; } },
  roll: { label: 'Roll', group: 'Fighting', dur: 0.7, fn(p, t, c) { p.stow = 1; p.gr = 1 + k(t, 0, 0.1) * (1 - k(t, 0.55, 0.68)) * 1.2; const u = clamp((t - 0.08) / 0.5), a = k(t, 0, 0.12) * (1 - k(t, 0.5, 0.68)); p.rx = TAU * u; p.mid = a; tuck(p, a); p.hy = -0.3 * a; p.look = 0; } },
  throw: { label: 'Throw', group: 'Fighting', dur: 0.7, fn(p, t) { p.stow = 1; const w = k(t, 0, 0.22), s = k(t, 0.26, 0.38), o = 1 - k(t, 0.5, 0.7); arms(p, ...mix([0.2, 0.95, -0.15], [0.2, 0.15, 0.92], s), w * o, 0.9, 0, -0.3); p.cx = lerp(-0.3, 0.4, s) * w * o; p.hy = -0.1 * s * o; foot(p, 'L', 0, 0, 0.25 * s * o); p.hz = 0.1 * s * o; } },
  pickup: { label: 'Pick up', group: 'Fighting', dur: 1.1, fn(p, t) { p.stow = 1; const d = bump(t, 0, 0.75), h = k(t, 0.38, 0.8) * (1 - k(t, 0.95, 1.1)), g = max(d, h); p.hy = -0.45 * d; p.hz = -0.14 * d; p.hrx = 0.35 * d; p.cx = 0.6 * d; p.nx = -0.2 * d; arms(p, ...mix([0.3, -0.85, 0.5], [0.15, -0.3, 0.55], h), g, 0.8, -0.4, -0.4); feet(p, 0.05 * d, 0, 0, 0, 0.4 * d); } },
  hurt: { label: 'Hurt', group: 'Fighting', dur: 0.5, fn(p, t) { const a = bump(t, 0, 0.5), b = bump(t, 0, 0.3); p.rx = -0.22 * a; p.cx = -0.2 * b; p.cy = 0.35 * a; p.nx = -0.4 * b; p.nz = 0.2 * a; arm(p, 'R', 0.8, 0.15, 0.15, a); arm(p, 'L', 0.75, -0.1, 0.3, a); foot(p, 'L', 0, 0.03 * b, -0.3 * a); p.hz = -0.1 * a; p.hy = -reach(0.35) * a; p.sq = 1 - 0.08 * b; p.look = 0; } },
  die: { label: 'Fall down', group: 'Fighting', dur: 1.3, fn(p, t, c) { const s = bump(t, 0, 0.5) * (1 - k(t, 0.3, 0.5)), f = k(t, 0.3, 0.75), b = 0.06 * bump(t, 0.75, 1.0); p.rx = -0.2 * s - (PI / 2) * f * f; p.y = b * 0.3; p.cy = 0.3 * s; arm(p, 'R', 0.85, 0.2 - 0.2 * f, 0.1, max(s, f)); arm(p, 'L', 0.85, 0.1, 0.1, max(s, f)); p.nx = -0.3 * s - 0.1 * f; feet(p, 0.1 * f, 0, 0, -0.4 * f); p.look = 0; } },
  // ---- people
  talk: { label: 'Talk', group: 'People', fn(p, t) { breathe(p, t); const a = 0.5 + 0.5 * sin(t * 2.1), b = k(sin(t * 0.9), 0.2, 0.7); arm(p, 'R', 0.2 + 0.1 * sin(t * 4.3), -0.3 + 0.12 * sin(t * 5.2), 0.6, 0.35 + 0.65 * a, 0.5, -0.8, -0.2); arm(p, 'L', 0.25, -0.35 + 0.08 * sin(t * 4.1), 0.55, b, 0.5, -0.8, -0.2); p.nx = 0.07 * sin(t * 6.1) * a; p.nz = 0.06 * sin(t * 1.7); p.cy = 0.06 * sin(t * 1.3); p.hx = 0.02 * sin(t * 0.9); } },
  wave: { label: 'Wave', one: true, group: 'People', fn(p, t) { breathe(p, t); arm(p, 'R', 0.5 + 0.22 * sin(t * 9), 0.78, 0.2, 1, 1, -0.4, -0.2); p.nz = -0.1; p.cz = -0.05; p.hx = 0.02; } },
  nod: { label: 'Nod (yes)', group: 'People', dur: 0.9, fn(p, t) { p.nx = 0.3 * sin(t * 14) ** 2 * bump(t, 0, 0.9); p.cx = 0.04 * bump(t, 0, 0.9); p.look = 0.5; } },
  shake: { label: 'Shake head (no)', group: 'People', dur: 1.0, fn(p, t) { p.ny = 0.5 * sin(t * 13) * bump(t, 0, 1.0); p.nx = 0.08; p.look = 0.3; } },
  bow: { label: 'Bow', group: 'People', dur: 1.5, fn(p, t) { const a = k(t, 0, 0.45) * (1 - k(t, 0.95, 1.45)); p.hrx = 0.35 * a; p.hz = -0.12 * a; p.cx = 0.55 * a; p.nx = 0.15 * a; p.hy = -0.02 * a; p.look = 1 - a; } },
  cheer: { label: 'Cheer', group: 'People', fn(p, t) { const w = fract(t * 1.6), h = sin(PI * clamp(w / 0.6)), a = bump(w, 0.6, 1); p.y = 0.07 * h; p.hy = -0.18 * a; arms(p, 0.5, 0.85 + 0.08 * h, 0.1, 1, 1, 0, -0.3); feet(p, 0.03, 0.06 * h, 0, 0.6 * h); p.nx = -0.2; p.sq = 1 - 0.08 * a + 0.05 * h; } },
  present: { label: 'Hold up a find', group: 'People', dur: 2.0, fn(p, t, c) { p.stow = 1; const a = k(t, 0, 0.35) * (1 - k(t, 1.7, 2.0)); arms(p, -c.R.mx * 0.75, 1.0, 0.12, a, 1, 0.2, -0.3); p.nx = -0.3 * a; p.cx = -0.08 * a; p.hy = -0.08 * bump(t, 0, 0.3); p.sq = 1 + 0.05 * bump(t, 0.15, 0.5); p.look = 1 - a; } },
  point: { label: 'Point', one: true, group: 'People', fn(p, t) { breathe(p, t, 0.5); arm(p, 'R', 0.05, 0.02 + 0.01 * sin(t * 3), 0.99, 1, 0.5, -0.8, 0); p.cy = 0.22; p.ny = -0.2; arm(p, 'L', 0.35, -0.55, 0.05, 0.6); } },
  think: { label: 'Think', one: true, group: 'People', fn(p, t, c) { breathe(p, t, 0.7); arm(p, 'R', -c.R.mx * 0.75, c.R.chin, c.R.face + 0.05, 1, 0.3, -1, 0.2); arm(p, 'L', -c.R.mx * 1.2, -0.52, 0.5, 1, 0.6, -0.8, -0.2); p.nz = 0.14; p.nx = 0.1 + 0.03 * sin(t * 0.8); p.ny = 0.2 * sin(t * 0.5); p.hx = 0.03; p.look = 0; } },
  clap: { label: 'Clap', group: 'People', fn(p, t, c) { p.stow = 1; breathe(p, t, 0.5); const o = 0.5 + 0.5 * cos(t * 16); arms(p, -c.R.mx + c.R.hr * 0.9 + 0.16 * o, -0.22, 0.6, 1, 0.6, -0.8, -0.1); p.nx = -0.05; p.y = 0.01 * (1 - o); } },
  laugh: { label: 'Laugh', group: 'People', fn(p, t, c) { p.stow = 1; const w = sin(t * 15); arms(p, -c.R.mx * 0.45, -0.52, 0.5, 1, 0.9, -0.4, -0.3); p.cx = -0.12 + 0.07 * w; p.nx = -0.3 + 0.08 * w; p.hy = -0.03 - 0.015 * w; p.look = 0; } },
  search: { label: 'Look around', one: true, group: 'People', dur: 3.2, fn(p, t, c) { const a = k(t, 0, 0.4) * (1 - k(t, 2.8, 3.2)), w = sin(t * 2.2); p.ny = 0.75 * w * a; p.cy = 0.3 * w * a; p.hry = 0.1 * w * a; arm(p, 'R', -c.R.mx * 0.5, c.R.chin + 0.22, c.R.face + 0.12, a, 1, -0.3, 0); p.cx = 0.1 * a; p.look = 0; } },
  scared: { label: 'Cower', group: 'People', fn(p, t, c) { p.stow = 1; const q = sin(t * 38) * 0.006; p.hy = -0.22; p.hx = q; p.cx = 0.35; p.nx = 0.25; p.hz = -0.06; arms(p, -c.R.mx * 0.35, c.R.chin + 0.2, c.R.face + 0.08, 1, 1, -0.5, 0.2); feet(p, -0.02, 0, 0, 0, -0.1); p.cz = q * 3; p.look = 0; } },
  angry: { label: 'Stamp (angry)', group: 'People', fn(p, t) { const w = fract(t * 2.2), s = bump(w, 0, 0.45); arms(p, 0.45, -0.72, -0.05, 1, 0.7, -0.2, -1); foot(p, 'R', 0.04, 0.16 * s, 0.06, -0.2 * s); p.cx = 0.2; p.nx = -0.15; p.ny = 0.12 * sin(t * 17); p.hy = -0.03 - 0.03 * bump(w, 0.45, 0.7); p.hx = -0.04 * s; } },
  shiver: { label: 'Shiver', group: 'People', fn(p, t, c) { p.stow = 1; const q = sin(t * 42); arm(p, 'R', -c.R.mx * 1.05, -0.4, 0.5, 1, 0.5, -0.9, -0.1); arm(p, 'L', -c.R.mx * 1.05, -0.6, 0.56, 1, 0.5, -0.9, -0.1); p.hy = -0.08; p.cx = 0.2; p.nx = 0.2; p.hx = 0.005 * q; p.cz = 0.012 * q; p.ny = 0.02 * q; p.look = 0.3; } },
  dance: { label: 'Dance', group: 'People', fn(p, t) { const w = t * 5.2, s = sin(w), q = sin(w * 2); p.hx = 0.09 * s; p.hrz = 0.1 * s; p.cz = -0.16 * s; p.hy = -0.07 - 0.04 * q; p.hry = 0.2 * s; p.cy = -0.3 * s; arm(p, 'R', 0.55, 0.3 + 0.5 * max(0, s), 0.3, 1, 1, -0.4, -0.2); arm(p, 'L', 0.55, 0.3 + 0.5 * max(0, -s), 0.3, 1, 1, -0.4, -0.2); foot(p, 'R', 0.05, 0.1 * max(0, -s) * abs(q), 0.05 * s); foot(p, 'L', 0.05, 0.1 * max(0, s) * abs(q), -0.05 * s); p.nz = 0.12 * s; } },
  play: { label: 'Play a flute', group: 'People', fn(p, t, c) { p.stow = 1; breathe(p, t, 0.6); arms(p, -c.R.mx + c.R.hr * 1.3, c.R.chin - 0.06, c.R.face + 0.16, 1, 1, -0.5, 0); p.cz = 0.05 * sin(t * 1.6); p.hx = 0.02 * sin(t * 1.6); p.nz = 0.05 * sin(t * 1.6); p.nx = 0.05; p.look = 0; } },
  sit: { label: 'Sit', group: 'People', fn(p, t, c) { p.stow = 1; if (c.R.kneel) return kneel(p, t, c, 0); p.hy = -(1 - c.R.seat); p.hrx = -0.2; p.cx = 0.3; feet(p, 0.06, c.R.heel, 0.9, -0.9, 0.05); arms(p, 0.3, -0.72, -0.3, 1, 0.3, 0, -1); p.nx = -0.05; breathe(p, t, 0.6); p.hy = -(1 - c.R.seat); } },
  sleep: { label: 'Sleep', group: 'People', fn(p, t, c) { p.stow = 1; const b = sin(t * 1.1); if (c.R.kneel) return kneel(p, t, c, 1); p.hy = -(1 - c.R.seat); p.hrx = -0.1; p.cx = 0.42 + 0.03 * b; feet(p, 0.06, c.R.heel, 0.9, -0.9, 0.05); arms(p, 0.38, -0.8, 0.2, 1, 0.8, -0.3, -0.4); p.nx = 0.5 + 0.04 * b; p.nz = 0.15; p.look = 0; } },
  // ---- water and ladders
  tread: { label: 'Tread water', group: 'Swimming, climbing', fn(p, t, c) { p.y = c.show ? 0.14 : 0; p.stow = 1; p.gr = 0; const w = t * 4.5; p.y += 0.015 * sin(w * 0.5); arm(p, 'R', 0.75, -0.2 + 0.1 * sin(w), 0.3 * cos(w), 1, 0.2, 0.2, -1); arm(p, 'L', 0.75, -0.2 + 0.1 * sin(w + 1), 0.3 * cos(w + 1), 1, 0.2, 0.2, -1); foot(p, 'R', 0.05, 0.14 + 0.08 * sin(w), 0.1 * cos(w), 0.5, 0.2); foot(p, 'L', 0.05, 0.14 - 0.08 * sin(w), -0.1 * cos(w), 0.5, 0.2); p.nx = -0.2; } },
  swim: { label: 'Swim', group: 'Swimming, climbing', fn(p, t) { p.stow = 1; p.gr = 0; const u = fract(t * 0.9), out = k(u, 0.05, 0.4), back = k(u, 0.4, 0.62), kick = bump(u, 0.45, 0.8); p.rx = 1.3; p.mid = 1; p.nx = -1.05; p.look = 0; p.y = 0.01 * sin(u * TAU);
    arms(p, lerp(0.08, 0.8, out) * (1 - back) + 0.2 * back, lerp(0.95, 0.15, out) * (1 - back) + lerp(-0.1, 0.95, k(u, 0.62, 0.95)) * back * (u > 0.62 ? 1 : 0.0) + (u <= 0.62 ? -0.1 * back : 0), 0.25, 1, 1, 0, -0.6);
    feet(p, 0.05 + 0.2 * kick, 0.02 + 0.2 * (1 - kick) * k(u, 0.2, 0.45) * (1 - k(u, 0.8, 1)), 0.0, 0.9, 0.5 * (1 - kick)); } },
  ladder: { label: 'Climb a ladder', group: 'Swimming, climbing', fn(p, t, c) { p.stow = 1; p.gr = 0; const w = c.climb != null ? c.climb * 4.2 : t * 5.5; for (const [S, s] of SIDES) { const q = sin(w + (s > 0 ? 0 : PI)); arm(p, S, 0.1, 0.62 + 0.26 * q, 0.6, 1, 0.9, -0.5, -0.1); foot(p, S === 'R' ? 'L' : 'R', 0.03, 0.2 + 0.16 * q, 0.16, 0.2, 0.25); } p.nx = -0.3; p.hz = 0.06; p.y = c.show ? 0.02 * sin(w * 2) : 0; p.hx = 0.03 * sin(w); p.look = 0.3; } },
};
for (const [name, c] of Object.entries(CLIPS)) c.name = name;
export const CLIP_GROUPS = [...new Set(Object.values(CLIPS).map((c) => c.group))];

class Spring { // a damped spring, stepped in small slices so it stays stable at any frame rate
  constructor(x = 0) { this.x = x; this.v = 0; }
  step(target, hz, zeta, dt) { const w = TAU * hz; for (let left = dt; left > 0; left -= 0.008) { const h = min(0.008, left); this.v += (w * w * (target - this.x) - 2 * zeta * w * this.v) * h; this.x += this.v * h; } return this.x; }
}
const SPRUNG = [...SIDES.flatMap(([S]) => [`a${S}x`, `a${S}y`, `a${S}z`, `a${S}s`].map((key) => [key, 5.5, 0.6])), ['nx', 4, 0.7], ['ny', 4, 0.7], ['nz', 4, 0.7], ['cy', 5, 0.75], ['sq', 4.5, 0.4]];

export function makeState(clip = 'idle', R) {
  const M = {}; for (const b of Object.keys(R ? R.parent : PARENT)) M[b] = new THREE.Matrix4();
  return { clip, t: 0, ph: 0, fade: 1, from: null, last: null, done: false, M, sq: 1, sp: null, lookY: 0, lookP: 0, tail: new Spring(), kx: 1, kz: 1 };
}
/** Start a clip (does nothing if it is already playing, unless again is set). */
export function play(st, name, again = false, clips = CLIPS) { if (!clips[name] || (st.clip === name && !again)) return; st.from = st.last && (st.last.nodes ? { gr: st.last.gr, nodes: Object.fromEntries(Object.entries(st.last.nodes).map(([k, v]) => [k, { ...v }])) } : { ...st.last }); if (st.from && !st.from.nodes) for (const key of ['rx', 'ry', 'rz']) st.from[key] -= TAU * Math.round(st.from[key] / TAU); /* a finished flip is upright again: the next clip must not fade back through a whole turn */ st.fade = st.from ? 0 : 1; st.clip = name; st.t = 0; st.done = false; }

/** The same pose with left and right exchanged. */
function mirror(p) { const q = { ...p }; for (const key of KEYS) { const m = /^([af])([RL])(.*)$/.exec(key); if (m) q[key] = p[m[1] + (m[2] === 'R' ? 'L' : 'R') + m[3]]; } for (const key of ['ry', 'rz', 'hx', 'hry', 'hrz', 'cy', 'cz', 'ny', 'nz']) q[key] = -p[key]; return q; }
/** The pose of a clip at a time, with nothing added: what the audit and the collision check look at. */
export function poseOf(R, name, t, ph, show = true, climb) {
  const clip = CLIPS[name] || CLIPS.idle, p = { ...DEF }, tt = clip.dur ? min(t, clip.dur) : t;
  clip.fn(p, tt, { ph: ph ?? (clip.gait ? (tt * clip.gait.v * clip.gait.duty) / abs(clip.gait.stride) : tt * 0.9), R, show, climb });
  if (R.real) realise(p, name, clip);
  return clip.one && R.carry.R && !R.carry.L ? mirror(p) : p; // a one-handed gesture is made with the hand that is free
}
/** A realistic body moves as GoldenEye's people do (GOLDENEYE.md, Animations): the idle is all but still (no joint over 5 degrees), a free arm swings
 *  about 30 degrees and one that carries something under 10, speed shows as lean and twist in the spine rather than the whole body tipping from the
 *  feet, and the two sides are not quite mirror images. */
function realise(p, name, clip) {
  if (name === 'idle' || name === 'guard') { for (const key of ['hx', 'hrz', 'cz', 'ny', 'nz', 'cx']) p[key] = DEF[key] + (p[key] - DEF[key]) * 0.3; p.aRs *= 0.4; p.aLs *= 0.4; return; }
  if (!clip.gait || !clip.gait.arm) return;
  const lean = p.rx; p.rx = lean * 0.35; p.cx += lean * 0.75; p.nx += lean * 0.35; p.cy *= 1.4; p.hrz *= 0.6;
  p.aRs *= 0.62; p.aLs *= 0.52; p.fRz *= 1.04; p.fLz *= 0.97;
}
/** Advance a figure by dt and place its bones. inp: speed (ground speed, world units a second; omitted on show), look (a point to look at, in the figure's own frame),
 *  raw (no springs or fades: exactly the clip), show (jumps travel), vy (for the tail). Fills st.M (a matrix per bone) and st.sq. */
export function update(R, st, dt, inp = {}) {
  if (R.beast) return updateBeast(R, st, dt, inp);
  const clip = CLIPS[st.clip] || CLIPS.idle, g = clip.gait;
  st.t += dt; st.fade = min(1, st.fade + dt / 0.16); st.done = !!clip.dur && st.t >= clip.dur;
  if (inp.air != null && clip.air) { st.t = lerp(clip.air[0], clip.air[1], clamp(inp.air)); st.done = false; } // in a world a jump's pose follows the real rise and fall (0 leaving the ground, 0.5 at the top, 1 back at the height it left from), not a clock: air time depends on the ground
  if (inp.at != null) { st.t = inp.at; const P = poseOf(R, st.clip, st.t, undefined, true); st.last = { ...P }; st.tailA = 0; st.sp = null; st.fade = 1; solve(R, P, st, 1); return P; } // one moment of a clip, exactly
  if (g) { const r = ((inp.speed != null ? inp.speed / R.L : g.v * R.stride) * g.duty) / max(0.05, abs(g.stride) * R.stride), cap = g.duty < 0.5 ? 3.3 : 2.2; st.ph += cap * Math.tanh(r / cap) * dt; } /* legs can only go so fast: a short-legged figure moving quickly lets its feet slide, as in the games, instead of blurring (a run tops out at 6.6 steps a second, a walk at 4.4) */ else if (st.clip === 'crawl') st.ph += dt * (inp.speed != null ? inp.speed * 0.9 : 0.8);
  let P = poseOf(R, st.clip, st.t, g || st.clip === 'crawl' ? st.ph : undefined, !!inp.show, inp.climb);
  if (!inp.raw) {
    if (st.fade < 1 && st.from) { const f = st.fade * st.fade * (3 - 2 * st.fade), F = st.from; for (const key of KEYS) P[key] = lerp(F[key], P[key], f); }
    st.last = { ...P };
    if (!st.sp) { st.sp = {}; for (const [key] of SPRUNG) st.sp[key] = new Spring(P[key]); }
    for (const [key, hz, z] of SPRUNG) P[key] = st.sp[key].step(P[key], hz, z, dt); // overlap: hands, head and squash trail behind and settle
    let ly = 0, lp = 0;
    if (inp.look) { const h = R.o.head; ly = clamp(Math.atan2(inp.look.x, inp.look.z), -1.2, 1.2); lp = clamp(-Math.atan2(inp.look.y - h.y - R.H * 0.08, Math.hypot(inp.look.x, inp.look.z)), -0.5, 0.5); if (inp.look.z < -abs(inp.look.x) * 0.6) ly = lp = 0; }
    const e = min(1, dt * 5); st.lookY += (ly * P.look - st.lookY) * e; st.lookP += (lp * P.look - st.lookP) * e;
    P.cy += st.lookY * 0.3; P.ny += st.lookY * 0.7; P.nx += st.lookP * 0.8;
    st.tailA = st.tail.step(clamp((inp.speed || 0) * 0.22 - (inp.vy || 0) * 0.08, -0.2, 1.3), 2.5, 0.35, dt);
  } else { st.last = { ...P }; st.tailA = 0; }
  solve(R, P, st, inp.raw ? 1 : min(1, dt * 12));
  return P;
}

const X = V(1, 0, 0), UP = V(0, 1, 0);
const setY = (m, dy) => { m.elements[13] += dy; };
function solve(R, P, st, ease) {
  const o = R.o, L = R.L, H = R.H, M = st.M, Qr = euler(P.rx, P.ry, P.rz), piv = V(0, P.mid * o.chest.y, 0), one = V(1, 1, 1), ground = P.gr > 0.5; let lift = P.y * H;
  const sq = P.sq, sw = 1 / sqrt(max(0.3, sq)); st.sq = sq; st.ground = ground; st.rest = P.gr > 1.5; st.stowed = P.stow > 0.5; st.scale = [sw, sq, sw];
  let hips, chest, head, Qh, Qc, Qhd, map, legs, floor, qhi0;
  for (let pass = 0; pass < (R.toon ? 2 : 1); pass++) {
    map = (x) => x.sub(piv).applyQuaternion(Qr).add(piv).add(V(0, lift, P.z * H)); floor = 0; // the floor is where the figure stands, however it is turned
    hips = map(o.hips.clone().add(V(P.hx * L, P.hy * L, P.hz * L))); Qh = Qr.clone().multiply(euler(P.hrx, P.hry, P.hrz));
    chest = o.chest.clone().sub(o.hips).applyQuaternion(Qh).add(hips); Qc = Qh.clone().multiply(euler(P.cx, P.cy, P.cz));
    head = o.head.clone().sub(o.chest).applyQuaternion(Qc).add(chest); Qhd = Qc.clone().multiply(euler(R.toon ? max(P.nx, -0.6) : P.nx, P.ny, P.nz)); // a big head with no neck only tips back so far
    M.root.compose(map(V()), Qr, one); M.hips.compose(hips, Qh, one); M.chest.compose(chest, Qc, one); M.head.compose(head, Qhd, one);
    let err = 1e9; legs = [];
    for (const [S, s] of SIDES) {
      const G = R.leg[S], a = o['thigh' + S].clone().sub(o.hips).applyQuaternion(Qh).add(hips), want = o['foot' + S].clone().add(V(s * P[`f${S}x`] * L, P[`f${S}y`] * L, P[`f${S}z`] * L));
      if (want.x * s < R.foot * 0.25) want.x = s * R.foot * 0.25; // feet do not cross
      const c = map(want), qf = Qr.clone().multiply(euler(P[`f${S}p`] * (R.toon ? 0.35 : 1), s * P[`f${S}w`], 0));
      if (R.toon) { const d = c.clone().sub(a).applyQuaternion(qhi0 = Qh.clone().invert()), n = d.length(), lim = 0.82 + clamp(-P.hy) * 0.9, ang = Math.acos(clamp(-d.y / max(1e-6, n), -1, 1)); if (ang > lim) { const h = Math.hypot(d.x, d.z) || 1e-6; d.set((d.x / h) * Math.sin(lim) * n, -Math.cos(lim) * n, (d.z / h) * Math.sin(lim) * n); c.copy(d.applyQuaternion(Qh).add(a)); } } // a one-piece leg under a round body can only lift so far before the shoe is in the belly
      if (ground) c.y = max(c.y, floor - min(V(0, -R.sole[2], R.sole[0]).applyQuaternion(qf).y, V(0, -R.sole[2], -R.sole[1]).applyQuaternion(qf).y)); // a tilted foot is lifted so neither toe nor heel goes into the floor
      const r = ik(a, c, V(s * P[`f${S}k`], 0, 1).applyQuaternion(Qr.clone().multiply(euler(0, s * P[`f${S}w`], 0))).addScaledVector(V(0, 1, 0).applyQuaternion(Qr), 0.25), G.l1, G.l2);
      M['thigh' + S].compose(a, r.qa.multiply(G.iu), one); M['shin' + S].compose(r.b, r.qb.multiply(G.il), one); M['foot' + S].compose(r.c, qf, one);
      err = min(err, r.c.y - c.y); legs.push([a, r.b, r.c]);
    }
    if (R.toon && pass === 0 && abs(err) > 1e-5 && err < 1e8) lift -= err; else break; // one-piece legs cannot reach: move the body so the lower foot is where it was asked to be
  }
  const K = R.skirt, qhi = Qh.clone().invert();
  if (K) { // a skirt hangs over the legs: each ring is pushed out as far as the leg above it reaches, and it shortens rather than go through the floor (see app.js drape)
    const down = V(0, -K.d, 0).applyQuaternion(Qh).y, sy = ground && down < -1e-4 ? clamp((hips.y - floor - 0.012 * H) / -down, 0.1, 1) : 1, pts = [];
    for (const leg of legs) for (const [pt, r] of [[leg[0].clone().lerp(leg[1], 0.55), R.thighR], [leg[1], max(R.legR * 1.4, R.thighR * 0.85)], [leg[1].clone().lerp(leg[2], 0.5), R.legR * 1.25], [leg[2], R.legR * 1.15]]) { const l = pt.clone().sub(hips).applyQuaternion(qhi); pts.push([l.x, l.z, -l.y, r + 0.008 * H]); }
    st.ky = sy; st.kx = st.kz = min(1.6, 1 / sqrt(sy)); st.drape = { sy, wide: st.kx, pts, d: K.d, rt: min(K.top[0], K.top[1]) };
  }
  M.skirt.copy(M.hips);
  // what a hand or an arm may not pass through: the trunk and the head (ellipsoids), the legs (capsules), the skirt (a cone)
  const ball = (sd) => { const q = sd.bone === 'head' ? Qhd : sd.bone === 'hips' ? Qh : Qc; return [q, sd.c.clone().applyQuaternion(q).add(sd.bone === 'head' ? head : sd.bone === 'hips' ? hips : chest)]; };
  const push = (pt, m, s) => {
    for (const sd of R.solids) { const [q, c] = ball(sd), l = pt.clone().sub(c).applyQuaternion(q.clone().invert()), e = V(l.x / (sd.r.x + m), l.y / (sd.r.y + m), l.z / (sd.r.z + m)), n = e.length();
      if (n < 1) { if (n < 1e-4) e.set(s, 0, 0.3).normalize(); else e.divideScalar(n); pt.copy(V(e.x * (sd.r.x + m), e.y * (sd.r.y + m), e.z * (sd.r.z + m)).applyQuaternion(q).add(c)); } }
    for (const leg of legs) for (let i = 0; i < 2; i++) { const a = leg[i], ab = leg[i + 1].clone().sub(a), t = clamp(pt.clone().sub(a).dot(ab) / max(1e-9, ab.lengthSq())), c = a.clone().addScaledVector(ab, t), d = pt.clone().sub(c), n = d.length(), r = R.legR * (i ? 1 : 1.5) + m; if (n < r) pt.copy(c).add(n < 1e-5 ? V(s, 0, 0).multiplyScalar(r) : d.multiplyScalar(r / n)); }
    if (K) { const l = pt.clone().sub(hips).applyQuaternion(qhi), f = -l.y / (K.d * st.ky); if (f > 0 && f < 1.04) { const rx = lerp(K.top[0], K.hem[0], f) * lerp(1, st.kx, f) + m, rz = lerp(K.top[1], K.hem[1], f) * lerp(1, st.kz, f) + m, n = Math.hypot(l.x / rx, l.z / rz); if (n < 1) { if (n < 1e-4) { l.x = s * rx; l.z = 0; } else { l.x /= n; l.z /= n; } pt.copy(l.applyQuaternion(Qh).add(hips)); } } }
    if (ground && pt.y < floor + m) pt.y = floor + m;
    return pt; };
  const hit = (pt, m) => { for (const sd of R.solids) { const [q, c] = ball(sd), l = pt.clone().sub(c).applyQuaternion(q.clone().invert()); if ((l.x / (sd.r.x + m)) ** 2 + (l.y / (sd.r.y + m)) ** 2 + (l.z / (sd.r.z + m)) ** 2 < 1) return true; } return false; };
  for (const [S, s] of SIDES) {
    const A = R.arm[S], a = o['arm' + S].clone().sub(o.chest).applyQuaternion(Qc).add(chest), w = P[`a${S}w`] * (R.carry[S] && P.stow < 0.5 && !P.use ? lerp(0.25, 1, clamp(P.grip)) : 1), // a hand that holds a staff or a shield keeps it steady unless the clip is about that thing
       sw2 = Qn().setFromAxisAngle(X, -P[`a${S}s`]), wk = k(w, 0.1, 0.7);
    const rest = A.r0.clone().applyQuaternion(sw2).applyQuaternion(Qc).add(a), out = V(s, 0, 0.25).applyQuaternion(Qc), far = (pt) => { const d = pt.clone().sub(a), n = d.length(); return n > A.len * 0.995 ? a.clone().addScaledVector(d, (A.len * 0.995) / n) : pt; };
    const pole = A.pole0.clone().applyQuaternion(sw2).lerp(V(s * P[`a${S}px`], P[`a${S}py`], P[`a${S}pz`]).normalize(), w).applyQuaternion(Qc);
    let want = a.clone().add(V(s * P[`a${S}x`] * A.len, P[`a${S}y`] * A.len, P[`a${S}z`] * A.len).applyQuaternion(Qc)), r, c;
    for (let i = 0; i < 7; i++) { // reach for the target; where the hand, forearm or upper arm would be inside the body, move the hand outwards and try again
      let t = want.clone(); if (wk > 0) for (let n = 0; n < 3; n++) t = far(push(far(t), R.handR, s));
      c = rest.clone().lerp(t, w); r = ik(a, c, i ? pole.clone().addScaledVector(out, i * 0.5) : pole, A.l1, A.l2);
      if (wk <= 0 || i === 6) break;
      const mid = (p, q, f) => p.clone().lerp(q, f); if (![mid(a, r.b, 0.6), r.b, mid(r.b, r.c, 0.35), mid(r.b, r.c, 0.7)].some((pt) => hit(pt, R.armR))) break;
      want.addScaledVector(out, A.len * 0.14 * wk);
    }
    const qa = r.qa.multiply(A.iu), qb = r.qb.multiply(A.il);
    M['arm' + S].compose(a, qa, one); M['fore' + S].compose(r.b, qb, one); M['hand' + S].compose(r.c, qb, one);
    // a held thing is fixed in the hand; a clip may aim it instead (grip) or put it away (stow). Its lower end stays out of the floor: the hand slides along it.
    const aim = (R.carry[S] ? Qc : qb).clone().slerp(Qc.clone().multiply(euler(P.gx, P.gy, P.gz)), clamp(P.grip)), at = o['prop' + S].clone().sub(o['hand' + S]).applyQuaternion(qb).add(r.c), sc = max(0.001, 1 - P.stow);
    const axis = UP.clone().applyQuaternion(aim); at.addScaledVector(axis, clamp(P.grip) * o['prop' + S].y * 0.55 * R.propLow[S]); const low = at.y - axis.y * o['prop' + S].y * R.propLow[S]; if (ground && low < floor && axis.y > 0.3) at.addScaledVector(axis, (floor - low) / axis.y);
    M['prop' + S].compose(at, aim, V(sc, sc, sc));
  }
  M.tail.compose(o.tail.clone().sub(o.chest).applyQuaternion(Qc).add(chest), Qc.clone().multiply(Qn().setFromAxisAngle(X, (st.tailA || 0) - max(0, -P.nx) * 0.85)), one); // a scarf tail gives way when the head tips back
  if (ground) { // lying, sitting, crawling: nothing rests lower than the floor
    let low = 0; const probe = (pt, r) => { low = min(low, pt.y - r - floor); };
    for (const sd of R.solids) { const [q, c] = ball(sd); const dn = V(0, -1, 0).applyQuaternion(q.clone().invert()); probe(c, Math.hypot(dn.x * sd.r.x, dn.y * (sd.bone === 'head' ? sd.r.y : max(sd.r.y, R.thick)), dn.z * (sd.bone === 'head' ? sd.r.z : min(sd.r.z, R.thick)))); }
    probe(hips, R.thick * 0.9); for (const leg of legs) { probe(leg[1], R.legR * 1.2); probe(leg[2], R.legR); }
    for (const [S] of SIDES) { probe(V(0, -R.sole[2], R.sole[0]).applyMatrix4(M['foot' + S]), 0); probe(V(0, -R.sole[2], -R.sole[1]).applyMatrix4(M['foot' + S]), 0); probe(V().setFromMatrixPosition(M['fore' + S]), R.armR); probe(V().setFromMatrixPosition(M['hand' + S]), R.handR * 0.6); }
    if (low < 0) for (const b of Object.keys(M)) setY(M[b], -low);
  }
}

/** Matrix that carries a vertex of `bone` (in the bone's own frame) along with the bone's parent instead: used for the rings and skins shared across a joint. */
export function parentRel(R, st, bone, out) {
  const p = PARENT[bone], d = R.o[bone].clone().sub(R.o[p]);
  return out.copy(st.M[bone]).invert().multiply(st.M[p]).multiply(new THREE.Matrix4().makeTranslation(d.x, d.y, d.z));
}

// ---- creatures. A monster is a few rigid pieces on a small tree of joints (a jaw on a body, wings, stick legs, a row of
// segments, a head on a stalk): no IK, each clip just turns, moves and scales the joints. The builder gives
// rig = { H, nodes: { name: [parent, x, y, z] }, clips: { name: { label, dur, move, fn(n, t, c) } } }; the first node is the root.
// In a clip, n('jaw') is that joint's pose: rx ry rz (radians), x y z (in heights of the creature), s (scale), sx sy sz.
// On the pose itself: gr (as for people), and anything a clip wants the game to read (hot: touching it hurts, armour: it cannot be stomped).
const CH = ['x', 'y', 'z', 'rx', 'ry', 'rz', 's', 'sx', 'sy', 'sz'], ONE = { s: 1, sx: 1, sy: 1, sz: 1 };
function makeBeast(j, s) {
  const names = Object.keys(j.nodes), o = {}, parent = {};
  for (const n of names) { const [p, x, y, z] = j.nodes[n]; parent[n] = p || null; o[n] = V(x * s, y * s, z * s); }
  return { beast: true, o, s, H: j.H * s, parent, order: names, root: j.nodes.body ? 'body' : names[0], clips: j.clips, carry: {}, loose: new Set(j.loose || []) };
}
function beastPose(R, name, t, ph, show, inp) {
  const clip = R.clips[name] || R.clips.idle, P = { gr: 1, hot: 0, armour: 0, nodes: {} }, tt = clip.dur ? min(t, clip.dur) : t;
  const n = (k) => (P.nodes[k] ||= { x: 0, y: 0, z: 0, rx: 0, ry: 0, rz: 0, ...ONE });
  for (const k of R.order) n(k);
  clip.fn(n, tt, { ph: ph ?? tt, R, show, P, inp: inp || {}, dur: clip.dur || 0 });
  return P;
}
function updateBeast(R, st, dt, inp) {
  const clip = R.clips[st.clip] || R.clips.idle;
  st.t += dt; st.fade = min(1, st.fade + dt / 0.14); st.done = !!clip.dur && st.t >= clip.dur;
  if (inp.at != null) st.t = inp.at; else st.ph += dt * (clip.move ? (inp.speed != null ? inp.speed / R.H : 1) * clip.move : 1);
  const P = beastPose(R, st.clip, st.t, inp.at != null ? undefined : st.ph, inp.at != null || !!inp.show, inp);
  if (inp.at == null && st.fade < 1 && st.from) { const f = st.fade * st.fade * (3 - 2 * st.fade), F = st.from; for (const k of R.order) for (const c of CH) P.nodes[k][c] = lerp(F.nodes[k][c], P.nodes[k][c], f); P.gr = f < 0.5 ? F.gr : P.gr; }
  st.last = P; st.pose = P; st.scale = [1, 1, 1]; st.ground = P.gr > 0.5; st.rest = P.gr > 1.5; st.stowed = false; st.drape = null;
  for (const k of R.order) { const a = P.nodes[k], p = R.parent[k], at = p ? R.o[k].clone().sub(R.o[p]) : R.o[k].clone(); at.add(V(a.x * R.H, a.y * R.H, a.z * R.H));
    st.M[k].compose(at, euler(a.rx, a.ry, a.rz), V(a.s * a.sx, a.s * a.sy, a.s * a.sz)); if (p) st.M[k].premultiply(st.M[p]); }
  return P;
}
