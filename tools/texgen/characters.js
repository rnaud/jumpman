// Characters built the way the N64 games build them (see CHARACTERS.md, measured from the real models).
// Two recipes, because the games use two:
//   toon  - Mario 64: 4 to 20 rigid pieces, flat-coloured, head 40-50% of the height, fists and shoes as big as the
//           face, almost no neck or legs, and the only texture is the face painted on the head.
//   folk  - Ocarina: one slim figure 5 to 6 heads tall, 300-450 triangles, every surface textured with a tiny
//           clothing or face texture, limbs that are 4-sided tubes with a knee and an elbow, skirts and hair as cones.
// Shapes are lofted from a few cross-sections (never boxes, never perfect spheres) and lit smoothly at run time.
// Each limb is a part with a pivot and a swing, so a walk cycle is just rotating the pieces.
import * as THREE from 'three';
import { cyl, at } from './assets.js';
import { hash } from './texgen.js';

const TAU = Math.PI * 2;
const tint = (material, colorA, more) => ({ material, colorA, ...more });
const swing = (phase, amp = 0.7) => ({ axis: 'x', amp, phase });
/** Skin of cross-sections [y, rx, rz = rx, cz = 0, cx = 0] from bottom to top, n sides. u runs round the body with the
 *  front at 0.5, v runs up. A radius near 0 closes the end. Normals are smooth. */
function loft(rings, n = 6) {
  const P = [], U = [], I = [], m = rings.length;
  rings.forEach(([y, rx, rz = rx, cz = 0, cx = 0], j) => { for (let i = 0; i <= n; i++) { const th = (i / n - 0.5) * TAU; P.push(cx + Math.sin(th) * Math.max(rx, 1e-4), y, cz + Math.cos(th) * Math.max(rz, 1e-4)); U.push(i / n, j / (m - 1)); } });
  for (let j = 0; j < m - 1; j++) for (let i = 0; i < n; i++) { const a = j * (n + 1) + i, b = a + 1, c = a + n + 1, d = c + 1; I.push(a, b, c, b, d, c); }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2)); g.setIndex(I); g.computeVertexNormals();
  const N = g.attributes.normal;
  rings.forEach(([, rx], j) => {
    const a = j * (n + 1), b = a + n, x = N.getX(a) + N.getX(b), y = N.getY(a) + N.getY(b), z = N.getZ(a) + N.getZ(b), l = Math.hypot(x, y, z) || 1;
    N.setXYZ(a, x / l, y / l, z / l); N.setXYZ(b, x / l, y / l, z / l);
    if (rx < 1e-3) for (let i = 0; i <= n; i++) N.setXYZ(a + i, 0, j < m / 2 ? -1 : 1, 0);
  });
  return g.toNonIndexed();
}
/** Squashed ball: n sides, m bands. */
const ball = (rx, ry = rx, rz = rx, n = 6, m = 4) => loft(Array.from({ length: m + 1 }, (_, j) => { const f = Math.PI * (j / m - 0.5); return [ry * Math.sin(f), rx * Math.cos(f), rz * Math.cos(f)]; }), n);
/** Head: narrow jaw, wide cheeks, round cranium. chin 1 = round, 0.6 = pointed. */
const skull = (hw, hs, hd, chin = 1, n = 8) => loft([[-0.5, 0.02], [-0.43, 0.25 * chin], [-0.24, 0.3 + 0.17 * chin], [0.02, 0.5], [0.27, 0.46], [0.43, 0.27], [0.5, 0.02]].map(([y, r]) => [y * hs, r * hw, r * hd]), n);
/** Put the face texture on the front of a head: flat projection in front, plain skin (the texture's edge) behind. */
function faceUV(g, hw, hs) { const p = g.attributes.position, uv = g.attributes.uv; for (let i = 0; i < p.count; i++) { const x = p.getX(i), front = p.getZ(i) > -1e-5; uv.setXY(i, front ? Math.min(0.98, Math.max(0.02, x / hw + 0.5)) : x > 0 ? 0.98 : 0.02, Math.min(0.97, Math.max(0.03, p.getY(i) / hs + 0.5))); } return g; }
/** Give a whole piece one texel of a texture (noses and ears take plain skin from the face texture). */
function pin(g, u = 0.03, v = 0.5) { const uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setXY(i, u, v); return g; }
/** Move a piece: optional lean about z then x (about the origin), then shift. */
function place(g, x, y, z, rz = 0, rx = 0) { if (rz) g.rotateZ(rz); if (rx) g.rotateX(rx); g.translate(x, y, z); return g; }
/** The part of a shape whose surface faces a given way, pushed out a little: hair, caps, helmets. */
function shell(g, keep, grow = 1.06) {
  const p = g.attributes.position, n = g.attributes.normal, uv = g.attributes.uv, P = [], N = [], U = [];
  for (let i = 0; i < p.count; i += 3) {
    const nx = (n.getX(i) + n.getX(i + 1) + n.getX(i + 2)) / 3, ny = (n.getY(i) + n.getY(i + 1) + n.getY(i + 2)) / 3, nz = (n.getZ(i) + n.getZ(i + 1) + n.getZ(i + 2)) / 3;
    if (!keep(nx, ny, nz)) continue;
    for (let k = i; k < i + 3; k++) { P.push(p.getX(k) * grow, p.getY(k) * grow, p.getZ(k) * grow); N.push(n.getX(k), n.getY(k), n.getZ(k)); U.push(uv.getX(k), uv.getY(k)); }
  }
  const o = new THREE.BufferGeometry(); o.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); o.setAttribute('normal', new THREE.Float32BufferAttribute(N, 3)); o.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2));
  return o;
}
const spike = (r, len, n = 4) => cyl(0.004, r, len, n, 1, 1).translate(0, len / 2, 0);

const S = { body: 0, legs: 1, skin: 2, face: 3, hair: 4, feet: 5, hands: 6 }; // slot numbers shared by every figure

/** Hair and headgear on a head centred on the origin. Returns geometries for the hair slot. */
function hairFor(style, hw, hs, hd, chin) {
  const sk = () => skull(hw, hs, hd, chin), out = [];
  const cap = (keep, grow = 1.07) => out.push(shell(sk(), keep, grow));
  if (style === 'cap') { cap((x, y) => y > 0.22, 1.1); out.push(place(ball(hw * 0.4, hs * 0.04, hd * 0.34, 6, 2), 0, hs * 0.2, hd * 0.52, 0, 0.12)); }
  else if (style === 'tuft') { cap((x, y, z) => y > 0.5 || (z < -0.25 && y > -0.35)); for (const [x, z, rx] of [[0, 0.3, 0.9], [-0.2, 0.2, 0.6], [0.2, 0.15, 0.5], [0, -0.1, -0.4]]) out.push(place(spike(hs * 0.13, hs * 0.34), x * hw, hs * 0.4, z * hd, -x * 1.6, rx)); }
  else if (style === 'spikes') { cap((x, y, z) => y > 0.45 || (z < -0.2 && y > -0.3)); for (const [x, y, rz, rx] of [[0, 0.45, 0, -0.5], [-0.3, 0.3, 0.7, -0.9], [0.3, 0.3, -0.7, -0.9], [0, 0.1, 0, -1.4], [-0.25, -0.05, 0.5, -1.6], [0.25, -0.05, -0.5, -1.6]]) out.push(place(spike(hs * 0.16, hs * 0.42), x * hw, y * hs, -hd * 0.3, rz, rx)); }
  else if (style === 'short') cap((x, y, z) => y > 0.42 || (z < -0.3 && y > -0.25) || (Math.abs(x) > 0.8 && y > 0.1 && z < 0.2));
  else if (style === 'long' || style === 'bun') {
    cap((x, y, z) => y > 0.4 || (z < -0.15 && y > -0.4) || (Math.abs(x) > 0.75 && y > -0.1 && z < 0.35));
    if (style === 'long') out.push(loft([[-hs * 1.25, 0.01, 0.01, -hd * 0.5], [-hs * 1.2, hw * 0.3, hd * 0.12, -hd * 0.5], [-hs * 0.6, hw * 0.5, hd * 0.2, -hd * 0.42], [-hs * 0.1, hw * 0.53, hd * 0.3, -hd * 0.28], [hs * 0.2, hw * 0.4, hd * 0.25, -hd * 0.25]], 6));
    else out.push(place(ball(hs * 0.2, hs * 0.2, hs * 0.2, 6, 3), 0, hs * 0.48, -hd * 0.25));
  } else if (style === 'hood') { cap((x, y, z) => y > 0.15 || z < 0.3, 1.13); out.push(place(spike(hs * 0.22, hs * 0.5, 5), 0, hs * 0.38, -hd * 0.25, 0, -0.9)); }
  else if (style === 'helmet') { cap((x, y, z) => y > 0.12 || z < 0.25, 1.12); out.push(place(ball(hs * 0.04, hs * 0.28, hs * 0.36, 5, 3), 0, hs * 0.62, -hd * 0.1)); }
  return out;
}

/** Mario 64 recipe. o: h height, head share of height, leg share, w body width, hair, nose, ears, face size, extras. */
function toon(o) {
  return (seed) => {
    const v = (i, a = 0.07) => 1 + (hash(i, 9, seed) - 0.5) * 2 * a;
    const H = o.h * v(1, 0.04), hs = H * o.head * v(2, 0.04), hw = hs * (o.headW || 1.08), hd = hs * (o.headD || 0.98), L = H * o.leg, T = H - hs * 0.92 - L, sw = o.w * v(4), parts = [];
    const neck = L + T, hc = H - hs / 2, head = { pivot: [0, neck, 0], anim: { axis: 'z', amp: 0.05, phase: 0 } }, chin = o.chin || 1;
    parts.push({ slot: S.body, geometry: loft([[L * 0.72, 0.01], [L * 0.82, sw * 0.4, sw * 0.35], [L + T * 0.3, sw * 0.5, sw * 0.45, sw * 0.03], [L + T * 0.7, sw * 0.44, sw * 0.37], [L + T * 1.0, sw * 0.22, sw * 0.2], [L + T * 1.1, 0.01]], 7) });
    if (o.pants) parts.push({ slot: S.legs, geometry: loft([[L * 0.7, 0.01], [L * 0.8, sw * 0.43, sw * 0.38], [L + T * 0.28, sw * 0.53, sw * 0.48, sw * 0.03], [L + T * 0.42, sw * 0.51, sw * 0.45, sw * 0.02], [L + T * 0.44, 0.01]], 7) });
    parts.push({ ...head, slot: S.face, geometry: at(faceUV(skull(hw, hs, hd, chin), hw, hs), 0, hc, 0) });
    if (o.nose !== false) parts.push({ ...head, slot: S.face, geometry: at(pin(ball(hs * 0.1, hs * 0.085, hs * 0.11, 6, 3)), 0, hc - hs * 0.1, hd * 0.5) });
    if (o.ears !== false) for (const s of [-1, 1]) parts.push({ ...head, slot: S.face, geometry: at(pin(ball(hs * 0.05, hs * 0.1, hs * 0.08, 5, 3)), s * hw * 0.5, hc - hs * 0.06, -hd * 0.03) });
    for (const g of hairFor(o.hair, hw, hs, hd, chin)) parts.push({ ...head, slot: S.hair, geometry: at(g, 0, hc, 0) });
    const ar = sw * 0.14 * (o.thick || 1), al = T * 0.8 + L * 0.1, lr = sw * 0.17 * (o.thick || 1), fist = Math.max(ar * 1.75, hs * 0.19);
    for (const s of [-1, 1]) {
      const sx = s * (sw * 0.36 + ar), sy = L + T * 0.82, arm = { pivot: [sx, sy, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.8) }, lean = s * 0.32;
      parts.push({ ...arm, slot: S.body, geometry: place(loft([[-al, 0.01], [-al * 0.98, ar * 0.8], [-al * 0.5, ar, ar, -ar * 0.25], [0, ar * 1.15], [ar * 0.8, 0.01]], 5), sx, sy, 0, lean) });
      parts.push({ ...arm, slot: S.hands, geometry: place(at(ball(fist, fist * 0.95, fist * 1.05, 6, 4), 0, -al - fist * 0.55, 0), sx, sy, 0, lean) });
      const lx = s * sw * 0.26, leg = { pivot: [lx, L, 0], anim: swing(s > 0 ? Math.PI : 0, 0.7) }, sh = Math.max(H * 0.085, lr * 1.1);
      parts.push({ ...leg, slot: S.legs, geometry: at(loft([[-L + sh, 0.01], [-L + sh * 1.05, lr * 0.85], [-L * 0.3, lr], [0.02, lr * 1.1], [0.05, 0.01]], 5), lx, L, 0) });
      parts.push({ ...leg, slot: S.feet, geometry: at(loft([[-sh * 0.62, 0.01], [-sh * 0.6, lr * 1.2, lr * 2.2], [-sh * 0.1, lr * 1.38, lr * 2.4], [sh * 0.55, lr * 1.05, lr * 1.6, -lr * 0.5], [sh * 0.95, 0.01, 0.01, -lr * 0.6]], 6), lx, sh * 0.62, lr * 1.1) });
    }
    if (o.extras) o.extras(parts, { H, hs, hw, hd, hc, L, T, sw, neck, ar, al, head, fist }, seed);
    return parts;
  };
}

/** Ocarina recipe. o: h height, head share, leg share, w shoulder width, girth, skirt length (0 = trousers), sleeves, hair, ears, beard, extras. */
function folk(o) {
  return (seed) => {
    const v = (i, a = 0.05) => 1 + (hash(i, 9, seed) - 0.5) * 2 * a;
    const H = o.h * v(1, 0.04), hs = H * o.head, hw = hs * 0.8, hd = hs * 0.88, L = H * o.leg * v(3, 0.03), nk = hs * 0.2, T = H - hs - nk - L, sw = o.w * v(4), g = o.girth || 1, parts = [];
    const neck = L + T + nk * 0.5, hc = H - hs / 2, head = { pivot: [0, neck, 0], anim: { axis: 'z', amp: 0.04, phase: 0 } }, chin = o.chin || 0.72, bust = o.bust || 0;
    parts.push({ slot: S.body, geometry: loft([[L * 0.96, 0.01], [L, sw * 0.36 * g, sw * 0.24 * g], [L + T * 0.32, sw * (0.3 + 0.08 * (g - 1) * 4), sw * 0.21 * g, sw * 0.02 * (g - 1) * 6], [L + T * 0.68, sw * 0.44, sw * (0.25 + bust * 0.05) * g, sw * (0.02 + bust * 0.05)], [L + T * 0.92, sw * 0.5, sw * 0.22], [L + T, sw * 0.22, sw * 0.16], [L + T + nk * 0.3, hs * 0.2, hs * 0.2]], 6) });
    parts.push({ slot: S.skin, geometry: loft([[L + T * 0.97, hs * 0.19], [L + T + nk * 1.4, hs * 0.16]], 5) });
    if (o.skirt) { const b = L * (1 - o.skirt), f = o.flare || 1; parts.push({ slot: S.legs, geometry: loft([[b, sw * 0.5 * f, sw * 0.44 * f], [b + (L - b) * 0.45, sw * 0.46 * f, sw * 0.38 * f], [L, sw * 0.38 * g, sw * 0.27 * g], [L + T * 0.3, sw * 0.32 * g, sw * 0.225 * g], [L + T * 0.33, 0.01]], 8) }); }
    parts.push({ ...head, slot: S.face, geometry: at(faceUV(skull(hw, hs, hd, chin), hw, hs), 0, hc, 0) });
    parts.push({ ...head, slot: S.face, geometry: at(pin(place(spike(hs * 0.055, hs * 0.14, 3), 0, 0, 0, 0, 1.9)), 0, hc - hs * 0.02, hd * 0.47) }); // nose: a small wedge
    for (const s of [-1, 1]) parts.push({ ...head, slot: S.face, geometry: at(pin(o.ears === 'point' ? place(spike(hs * 0.07, hs * 0.36, 3), 0, 0, 0, -s * 1.15, -0.5) : ball(hs * 0.03, hs * 0.08, hs * 0.06, 4, 2)), s * hw * 0.46, hc - hs * 0.04, -hd * 0.05) });
    for (const q of hairFor(o.hair, hw, hs, hd, chin)) parts.push({ ...head, slot: S.hair, geometry: at(q, 0, hc, 0) });
    if (o.beard) parts.push({ ...head, slot: S.hair, geometry: at(loft([[-hs * (0.6 + o.beard), 0.01, 0.01, hd * 0.3], [-hs * 0.62, hw * 0.24, hd * 0.12, hd * 0.34], [-hs * 0.32, hw * 0.4, hd * 0.16, hd * 0.36], [-hs * 0.16, hw * 0.3, hd * 0.1, hd * 0.42]], 5), 0, hc, 0) });
    const th = o.thick || 1, ar = sw * 0.105 * th, al = (T + L * 0.1) * (o.arm || 1), lr = sw * 0.15 * th;
    for (const s of [-1, 1]) {
      const sx = s * (sw * 0.47 + ar * 0.4), sy = L + T * 0.9, arm = { pivot: [sx, sy, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.55) }, lean = s * 0.13;
      parts.push({ ...arm, slot: S.body, geometry: place(loft([[-al * 0.5, ar * 0.9, ar * 0.9, -ar * 0.2], [-al * 0.12, ar * 1.2], [0, ar * 1.15], [ar * 0.7, 0.01]], 4), sx, sy, 0, lean) });
      parts.push({ ...arm, slot: o.sleeves === false ? S.skin : S.body, geometry: place(loft([[-al, ar * 0.62], [-al * 0.5, ar * 0.92, ar * 0.92, -ar * 0.2]], 4), sx, sy, 0, lean) });
      parts.push({ ...arm, slot: S.hands, geometry: place(at(ball(ar * 0.75, hs * 0.2, ar * 1.2, 4, 3), 0, -al - hs * 0.14, 0), sx, sy, 0, lean) });
      const lx = s * sw * 0.2 * g, leg = { pivot: [lx, L, 0], anim: swing(s > 0 ? Math.PI : 0, 0.5) }, fh = H * 0.03, slim = o.skirt ? 0.72 : 1;
      parts.push({ ...leg, slot: o.skirt ? S.skin : S.legs, geometry: at(loft([[-L + fh, lr * 0.6 * slim], [-L * 0.5, lr * 0.9 * slim, lr * 0.9 * slim, lr * 0.15], [-L * 0.1, lr * 1.2 * slim], [0.02, lr * 1.1 * slim], [0.04, 0.01]], 4), lx, L, 0) });
      parts.push({ ...leg, slot: S.feet, geometry: at(loft([[-fh, 0.01], [-fh * 0.95, lr * 0.85, lr * 1.9], [fh * 0.4, lr * 0.8, lr * 1.5, -lr * 0.35], [fh * 2.6, lr * 0.7 * slim, lr * 0.75 * slim, -lr * 0.95], [fh * 2.7, 0.01, 0.01, -lr * 0.95]], 5), lx, fh, lr * 0.95) });
    }
    if (o.extras) o.extras(parts, { H, hs, hw, hd, hc, L, T, sw, neck, ar, al, head }, seed);
    return parts;
  };
}

const SKIN = [0.98, 0.78, 0.6], face = (seed, skin = SKIN, eyes) => ({ material: 'visage', seed, colorA: skin, ...(eyes ? { colorC: eyes } : {}) });
const plain = (c) => tint('cloth', c), wear = (seed, a, b, c) => ({ material: 'garment', seed, colorA: a, colorB: b, colorC: c });
const armOf = (d, s) => ({ pivot: [s * (d.sw * 0.47 + d.ar * 0.4), d.L + d.T * 0.9, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.55) });

export const CHARACTERS = {
  hero: { label: 'Hero (Mario 64 recipe)', character: true, slots: [plain([0.1, 0.5, 0.62]), plain([0.2, 0.22, 0.5]), tint('skin', SKIN), face(3), tint('fur', [0.45, 0.25, 0.1]), plain([0.42, 0.22, 0.1]), plain([0.95, 0.95, 0.9]), plain([0.95, 0.72, 0.1])],
    build: toon({ h: 1.2, head: 0.4, leg: 0.2, w: 0.46, hair: 'tuft', pants: true,
      extras(parts, d) { // scarf: a ring at the neck with a tail behind
        parts.push({ slot: 7, geometry: loft([[d.neck - d.T * 0.12, d.sw * 0.3, d.sw * 0.27], [d.neck + d.T * 0.02, d.sw * 0.34, d.sw * 0.31], [d.neck + d.T * 0.16, d.sw * 0.27, d.sw * 0.25]], 7) });
        parts.push({ slot: 7, pivot: [0, d.neck, -d.sw * 0.25], anim: { axis: 'x', amp: 0.25, phase: 1 }, geometry: place(loft([[-d.T * 0.9, 0.01], [-d.T * 0.85, d.sw * 0.13, 0.012], [0, d.sw * 0.1, 0.012]], 4), 0, d.neck, -d.sw * 0.27, 0, -0.5) });
      } }) },
  sprout: { label: 'Sprout villager (Mario 64 recipe)', character: true, slots: [plain([0.85, 0.3, 0.2]), plain([0.95, 0.95, 0.9]), tint('skin', SKIN), face(0), plain([0.3, 0.62, 0.25]), plain([0.4, 0.22, 0.1]), tint('skin', SKIN)],
    build: toon({ h: 0.95, head: 0.5, leg: 0.12, w: 0.42, hair: false, nose: false, headW: 1.12,
      extras(parts, d) { // leaf hat: a wide dome with a curled stalk
        parts.push({ ...d.head, slot: S.hair, geometry: at(loft([[d.hs * 0.12, d.hw * 0.66, d.hd * 0.66], [d.hs * 0.2, d.hw * 0.7, d.hd * 0.7], [d.hs * 0.45, d.hw * 0.5, d.hd * 0.5], [d.hs * 0.6, d.hw * 0.2, d.hd * 0.2], [d.hs * 0.64, 0.01]], 8), 0, d.hc, 0) });
        parts.push({ ...d.head, slot: S.hair, geometry: place(spike(d.hs * 0.07, d.hs * 0.34, 4), 0, d.hc + d.hs * 0.58, 0, 0.5) });
      } }) },
  villager: { label: 'Villager (Ocarina recipe)', character: true, slots: [wear(2, [0.3, 0.42, 0.7], [0.9, 0.85, 0.7], [0.4, 0.2, 0.1]), plain([0.5, 0.42, 0.3]), tint('skin', SKIN), face(1, SKIN, [0.3, 0.45, 0.2]), tint('fur', [0.35, 0.2, 0.08]), plain([0.3, 0.18, 0.1]), tint('skin', SKIN)],
    build: folk({ h: 1.5, head: 0.17, leg: 0.46, w: 0.42, girth: 1.25, thick: 1.15, hair: 'short', sleeves: false }) },
  woman: { label: 'Townswoman (Ocarina recipe)', character: true, slots: [wear(5, [0.55, 0.25, 0.2], [0.92, 0.88, 0.75], [0.2, 0.3, 0.25]), wear(1, [0.2, 0.42, 0.36], [0.85, 0.8, 0.6], [0.9, 0.85, 0.6]), tint('skin', SKIN), face(4, SKIN, [0.2, 0.35, 0.75]), tint('fur', [0.7, 0.3, 0.12]), plain([0.35, 0.18, 0.1]), tint('skin', SKIN)],
    build: folk({ h: 1.42, head: 0.17, leg: 0.5, w: 0.33, skirt: 0.86, flare: 1.15, hair: 'long', ears: 'point', bust: 1, thick: 0.9 }) },
  elder: { label: 'Elder (Ocarina recipe)', character: true, slots: [wear(3, [0.42, 0.3, 0.52], [0.85, 0.75, 0.4], [0.85, 0.75, 0.4]), wear(7, [0.42, 0.3, 0.52], [0.85, 0.75, 0.4], [0.3, 0.2, 0.4]), tint('skin', [0.9, 0.72, 0.58]), face(7, [0.9, 0.72, 0.58], [0.3, 0.3, 0.35]), tint('fur', [0.85, 0.85, 0.82]), plain([0.3, 0.2, 0.12]), tint('skin', [0.9, 0.72, 0.58]), tint('woodgrain', [0.5, 0.33, 0.16])],
    build: folk({ h: 1.3, head: 0.19, leg: 0.42, w: 0.36, girth: 1.15, skirt: 0.94, flare: 1.05, hair: 'bun', beard: 0.75,
      extras(parts, d) { const a = armOf(d, 1); parts.push({ ...a, slot: 7, geometry: at(cyl(0.018, 0.024, d.H * 0.95, 4, 1, 1), a.pivot[0] + 0.05, d.H * 0.47, 0.12) }); } }) },
  knight: { label: 'Guard (Ocarina recipe)', character: true, slots: ['metal', tint('metal', [0.5, 0.52, 0.58]), tint('skin', SKIN), face(10, SKIN, [0.3, 0.25, 0.2]), 'metal', plain([0.2, 0.2, 0.24]), tint('cloth', [0.4, 0.3, 0.2]), plain([0.7, 0.12, 0.12]), 'diamonds', tint('woodgrain', [0.5, 0.33, 0.16])],
    build: folk({ h: 1.55, head: 0.16, leg: 0.47, w: 0.46, girth: 1.2, thick: 1.25, hair: 'helmet',
      extras(parts, d) {
        for (const s of [-1, 1]) { const a = armOf(d, s); parts.push({ ...a, slot: 0, geometry: at(ball(d.ar * 2, d.ar * 1.3, d.ar * 1.9, 5, 3), a.pivot[0] + s * d.ar * 0.5, a.pivot[1] + d.ar * 0.5, 0) }); } // shoulder plates
        parts.push({ slot: 7, geometry: loft([[d.L * 0.72, d.sw * 0.4, d.sw * 0.3], [d.L * 1.02, d.sw * 0.38, d.sw * 0.26], [d.L * 1.04, 0.01]], 6) }); // tabard skirt
        const r = armOf(d, 1), l = armOf(d, -1), hy = r.pivot[1] - d.al;
        parts.push({ ...r, slot: 9, geometry: at(cyl(0.016, 0.016, d.H * 1.15, 4, 1, 1), r.pivot[0] + 0.03, d.H * 0.58, 0.1) }); // spear
        parts.push({ ...r, slot: 4, geometry: at(spike(0.045, 0.2, 4), r.pivot[0] + 0.03, d.H * 1.15, 0.1) });
        parts.push({ ...l, slot: 8, geometry: place(cyl(d.T * 0.5, d.T * 0.5, 0.04, 7, 1, 1), l.pivot[0] - d.ar * 1.6, hy + d.T * 0.35, 0.05, Math.PI / 2) }); // round shield
      } }) },
  ghoul: { label: 'Ghoul enemy (Ocarina recipe)', character: true, enemy: true, slots: [wear(8, [0.3, 0.3, 0.26], [0.2, 0.18, 0.16], [0.4, 0.1, 0.1]), tint('cloth', [0.25, 0.24, 0.22]), tint('skin', [0.62, 0.72, 0.62]), face(2, [0.62, 0.72, 0.62]), tint('fur', [0.2, 0.2, 0.2]), tint('skin', [0.62, 0.72, 0.62]), tint('skin', [0.62, 0.72, 0.62])],
    build: folk({ h: 1.5, head: 0.17, leg: 0.45, w: 0.36, thick: 0.75, arm: 1.3, hair: false, sleeves: false, chin: 0.55 }) },
  robot: { label: 'Robot (Mario 64 recipe)', character: true, slots: ['panel', 'corrugated', 'metal', tint('metal', [0.6, 0.65, 0.7]), 'hazard', 'metal', 'corrugated', 'lantern', { material: 'face', seed: 4, colorA: [0.1, 0.9, 0.9] }],
    build: toon({ h: 1.3, head: 0.3, leg: 0.22, w: 0.6, thick: 0.9, headW: 1.25, hair: false, nose: false, ears: false,
      extras(parts, d) {
        parts.push({ ...d.head, slot: 8, double: true, geometry: at(new THREE.PlaneGeometry(d.hw * 0.8, d.hs * 0.7).toNonIndexed(), 0, d.hc, d.hd * 0.52) }); // screen face
        parts.push({ ...d.head, slot: 2, geometry: at(cyl(0.012, 0.012, d.hs * 0.4, 4, 1, 1), 0, d.hc + d.hs * 0.66, 0) });
        parts.push({ ...d.head, slot: 7, geometry: at(ball(0.055, 0.055, 0.055, 5, 3), 0, d.hc + d.hs * 0.9, 0) }); // glowing antenna tip
        parts.push({ slot: 4, geometry: loft([[d.L + d.T * 0.22, d.sw * 0.52, d.sw * 0.47, d.sw * 0.03], [d.L + d.T * 0.4, d.sw * 0.52, d.sw * 0.46, d.sw * 0.03]], 7) }); // belt
      } }) },
  critter: { label: 'Burr enemy (Mario 64 recipe)', character: true, enemy: true, slots: [face(2, [0.72, 0.45, 0.2]), plain([0.3, 0.16, 0.08]), tint('fur', [0.3, 0.42, 0.16]), plain([0.95, 0.9, 0.75])],
    // Mario 64 enemies are a face with feet: one body shape that is mostly eyes, two loose shoes, no legs or arms.
    build: (seed) => {
      const r = 0.36 * (0.92 + hash(1, 9, seed) * 0.2), parts = [], fy = 0.09, cy = fy * 1.5 + r * 0.8, body = { pivot: [0, fy, 0], anim: { axis: 'z', amp: 0.1, phase: 0 } };
      const shape = () => loft([[-0.8, 0.02], [-0.7, 0.55], [-0.3, 0.95], [0.15, 1], [0.55, 0.72], [0.8, 0.3], [0.88, 0.02]].map(([y, q]) => [y * r, q * r, q * r * 0.95]), 8);
      const g = shape(), p = g.attributes.position, uv = g.attributes.uv;
      for (let i = 0; i < p.count; i++) { const x = p.getX(i), front = p.getZ(i) > -1e-5; uv.setXY(i, front ? Math.min(0.98, Math.max(0.02, x / (r * 2) + 0.5)) : x > 0 ? 0.98 : 0.02, Math.min(0.97, Math.max(0.03, (p.getY(i) + r * 0.25) / (r * 1.5) + 0.5))); }
      parts.push({ ...body, slot: 0, geometry: at(g, 0, cy, 0) });
      parts.push({ ...body, slot: 2, geometry: at(shell(shape(), (x, y, z) => z < -0.15 || y > 0.75, 1.08), 0, cy, 0) }); // burr shell over the back
      for (const [x, y, rz, rx] of [[0, 0.9, 0, -0.3], [-0.5, 0.6, 0.8, -0.7], [0.5, 0.6, -0.8, -0.7], [0, 0.4, 0, -1.3], [-0.6, 0, 1.2, -1.2], [0.6, 0, -1.2, -1.2]]) parts.push({ ...body, slot: 3, geometry: place(spike(r * 0.14, r * 0.42, 4), x * r, cy + y * r, -r * 0.35, rz, rx) });
      for (const s of [-1, 1]) parts.push({ slot: 1, pivot: [s * r * 0.5, fy * 2, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.7), geometry: at(loft([[-fy, 0.01], [-fy * 0.95, r * 0.3, r * 0.5], [0, r * 0.34, r * 0.55], [fy * 0.9, r * 0.2, r * 0.3, -r * 0.1], [fy, 0.01, 0.01, -r * 0.1]], 6), s * r * 0.5, fy, r * 0.2) });
      return parts;
    } },
};
for (const c of Object.values(CHARACTERS)) c.view = [[1.3, 1.15, 2.7], [0, 0.72, 0]];
