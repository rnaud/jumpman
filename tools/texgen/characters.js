// Characters built the way the N64 games build them (see GEOMETRY.md): a handful of rigid, rounded pieces with no
// bending skin, a few hundred triangles, big head, big hands and feet, flat-coloured clothes, and the face wrapped
// onto the front of the head. Nothing is a box: pieces are spheres and tapered tubes, and they are lit smoothly
// at run time, which is what makes so few polygons read as round.
// Each limb is a part with a pivot and a swing, so a walk cycle is just rotating the pieces.
import * as THREE from 'three';
import { cyl, at } from './assets.js';
import { hash } from './texgen.js';

const tint = (material, colorA) => ({ material, colorA });
const swing = (phase, amp = 0.7) => ({ axis: 'x', amp, phase });
/** Ellipsoid. */
const sph = (rx, ry = rx, rz = rx, ws = 8, hs = 5) => { const g = new THREE.SphereGeometry(1, ws, hs).toNonIndexed(); g.scale(rx, ry, rz); return g; };
/** Shape turned on a lathe from [radius, height] points, bottom to top: tapered limbs and bodies. */
const lathe = (pts, seg = 6, depth = 1) => { const g = new THREE.LatheGeometry(pts.map(([r, y]) => new THREE.Vector2(Math.max(r, 0.0005), y)), seg).toNonIndexed(); g.scale(1, 1, depth); return g; };
/** The part of a shape whose surface faces a given way, pushed out a little: hair, caps, helmets, and the face. */
function shell(g, keep, grow = 1.04, planarUV = null) {
  const p = g.attributes.position, n = g.attributes.normal, P = [], N = [], U = [];
  for (let i = 0; i < p.count; i += 3) {
    const nx = (n.getX(i) + n.getX(i + 1) + n.getX(i + 2)) / 3, ny = (n.getY(i) + n.getY(i + 1) + n.getY(i + 2)) / 3, nz = (n.getZ(i) + n.getZ(i + 1) + n.getZ(i + 2)) / 3;
    if (!keep(nx, ny, nz)) continue;
    for (let k = i; k < i + 3; k++) { P.push(p.getX(k) * grow, p.getY(k) * grow, p.getZ(k) * grow); N.push(n.getX(k), n.getY(k), n.getZ(k)); U.push(...(planarUV ? planarUV(p.getX(k), p.getY(k)) : [g.attributes.uv.getX(k), g.attributes.uv.getY(k)])); }
  }
  const o = new THREE.BufferGeometry(); o.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); o.setAttribute('normal', new THREE.Float32BufferAttribute(N, 3)); o.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2));
  return o;
}

/** Two-legged figure. o: h total height, head share of height, leg share, w shoulder width, thick limbs, hair style, extras. */
function biped(o) {
  return (seed) => {
    const v = (i, a = 0.1) => 1 + (hash(i, 9, seed) - 0.5) * 2 * a; // small per-seed variation
    const H = o.h * v(1, 0.06), hs = H * o.head * v(2), L = H * o.leg * v(3), T = H - hs - L, sw = o.w * v(4), ar = sw * 0.15 * (o.thick || 1), lr = sw * 0.19 * (o.thick || 1);
    const hw = hs * (o.headW || 1), neck = L + T - hs * 0.06, hc = neck + hs * 0.5, armLen = T * 1.0, parts = [], S = o.map; // slots: body, legs, skin, face, hair, feet, hands
    const b = o.barrel ? 1 : 0;
    parts.push({ slot: S.body, geometry: lathe([[0, L * 0.86], [sw * 0.36, L * 0.95], [sw * (0.42 + 0.1 * b), L + T * 0.35], [sw * 0.5, L + T * 0.78], [sw * 0.3, L + T * 0.97], [0, L + T]], 8, o.barrel ? 0.9 : 0.72) });
    const head = { pivot: [0, neck, 0], anim: { axis: 'z', amp: 0.06, phase: 0 } }, skull = () => sph(hw * 0.5, hs * 0.5, hs * 0.47);
    parts.push({ ...head, slot: S.skin, geometry: at(skull(), 0, hc, 0) });
    parts.push({ ...head, slot: S.face, double: true, geometry: at(shell(skull(), (x, y, z) => z > 0.42, 1.03, (x, y) => [x / hw * 1.02 + 0.5, y / hs * 1.02 + 0.5]), 0, hc, 0) });
    if (o.nose !== false) parts.push({ ...head, slot: S.skin, geometry: at(sph(hs * 0.075, hs * 0.07, hs * 0.09, 5, 3), 0, hc - hs * 0.06, hs * 0.47) });
    if (o.hair === 'cap') { parts.push({ ...head, slot: S.hair, geometry: at(shell(skull(), (x, y) => y > 0.3, 1.1), 0, hc, 0) }); parts.push({ ...head, slot: S.hair, geometry: at(sph(hw * 0.4, hs * 0.045, hs * 0.3, 7, 3), 0, hc + hs * 0.2, hs * 0.5) }); }
    else if (o.hair !== false) parts.push({ ...head, slot: S.hair, geometry: at(shell(skull(), (x, y, z) => y > 0.38 || z < -0.2 || (y > 0.05 && Math.abs(x) > 0.75 && z < 0.3), 1.09), 0, hc, 0) });
    for (const s of [-1, 1]) {
      const sx = s * (sw * 0.5 + ar * 0.55), sy = L + T * 0.84, arm = { pivot: [sx, sy, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.75) };
      parts.push({ ...arm, slot: S.body, geometry: at(lathe([[0, -armLen * 0.72], [ar * 0.85, -armLen * 0.68], [ar, -armLen * 0.3], [ar * 1.15, 0], [0, ar * 1.0]], 5), sx, sy, 0) });
      parts.push({ ...arm, slot: S.hands, geometry: at(sph(ar * 1.45, ar * 1.45, ar * 1.45, 5, 3), sx, sy - armLen * 0.8, 0) });
      const lx = s * sw * 0.24, leg = { pivot: [lx, L, 0], anim: swing(s > 0 ? Math.PI : 0, 0.65) };
      parts.push({ ...leg, slot: S.legs, geometry: at(lathe([[0, -L * 0.82], [lr * 0.85, -L * 0.78], [lr, -L * 0.3], [lr * 1.1, 0.02], [0, 0.06]], 5), lx, L, 0) });
      parts.push({ ...leg, slot: S.feet, geometry: at(sph(lr * 1.25, L * 0.17, lr * 2.2, 6, 3), lx, L * 0.16, lr * 0.85) });
    }
    if (o.extras) o.extras(parts, { H, hs, hw, hc, L, T, sw, neck, ar, head, armLen, skull }, S);
    return parts;
  };
}
const MAP = { body: 0, legs: 1, skin: 2, face: 3, hair: 4, feet: 5, hands: 6 };

export const CHARACTERS = {
  hero: { label: 'Hero', character: true, slots: [tint('cloth', [0.2, 0.55, 0.28]), tint('cloth', [0.5, 0.36, 0.2]), 'skin', 'face', tint('cloth', [0.75, 0.16, 0.14]), tint('cloth', [0.3, 0.18, 0.1]), tint('cloth', [0.92, 0.92, 0.88])],
    build: biped({ h: 1.2, head: 0.36, leg: 0.24, w: 0.44, thick: 1.15, map: MAP, hair: 'cap' }) },
  villager: { label: 'Villager', character: true, slots: [tint('cloth', [0.25, 0.4, 0.75]), tint('cloth', [0.55, 0.5, 0.4]), 'skin', { material: 'face', seed: 3 }, tint('fur', [0.42, 0.26, 0.12]), tint('cloth', [0.25, 0.16, 0.1]), 'skin'],
    build: biped({ h: 1.25, head: 0.32, leg: 0.3, w: 0.4, map: MAP }) },
  knight: { label: 'Knight', character: true, slots: ['metal', 'metal', 'skin', { material: 'face', seed: 2 }, 'metal', tint('cloth', [0.2, 0.2, 0.24]), 'metal', tint('cloth', [0.7, 0.12, 0.12]), 'diamonds'],
    build: biped({ h: 1.4, head: 0.28, leg: 0.3, w: 0.54, thick: 1.2, barrel: true, map: MAP, hair: false,
      extras(parts, d) {
        parts.push({ ...d.head, slot: 4, geometry: at(shell(d.skull(), (x, y, z) => y > 0.1 || z < 0.25, 1.12), 0, d.hc, 0) }); // open-faced helmet
        parts.push({ ...d.head, slot: 7, geometry: at(sph(0.035, d.hs * 0.3, d.hs * 0.38, 5, 4), 0, d.hc + d.hs * 0.62, -d.hs * 0.12) }); // plume
        const arm = (s) => ({ pivot: [s * (d.sw * 0.5 + d.ar * 0.55), d.L + d.T * 0.84, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.75) }), hy = d.L + d.T * 0.84 - d.armLen * 0.8, hx = d.sw * 0.5 + d.ar * 0.55;
        for (const s of [-1, 1]) parts.push({ ...arm(s), slot: 0, geometry: at(sph(d.ar * 1.7, d.ar * 1.3, d.ar * 1.7, 6, 3), s * hx, d.L + d.T * 0.88, 0) }); // shoulder plates
        parts.push({ ...arm(1), slot: 4, geometry: at(cyl(0.008, 0.045, d.T * 1.5, 4, 1, 1), hx, hy, d.T * 0.8, 0, Math.PI / 2) }); // sword
        parts.push({ ...arm(1), slot: 7, geometry: at(cyl(0.03, 0.03, 0.26, 4, 1, 1), hx, hy, 0.09, 0, 0) });
        parts.push({ ...arm(-1), slot: 8, geometry: at(cyl(d.T * 0.48, d.T * 0.48, 0.05, 8, 1, 1), -hx - d.ar * 1.3, hy + d.T * 0.22, 0.04, Math.PI / 2, Math.PI / 2) }); // round shield
      } }) },
  robot: { label: 'Robot', character: true, slots: ['panel', 'corrugated', 'metal', { material: 'face', seed: 4, colorA: [0.1, 0.9, 0.9] }, 'hazard', 'metal', 'corrugated', 'lantern'],
    build: biped({ h: 1.3, head: 0.3, leg: 0.26, w: 0.56, thick: 0.9, barrel: true, headW: 1.2, hair: false, nose: false, map: MAP,
      extras(parts, d) {
        parts.push({ ...d.head, slot: 2, geometry: at(cyl(0.012, 0.012, d.hs * 0.4, 4, 1, 1), 0, d.hc + d.hs * 0.66, 0) });
        parts.push({ ...d.head, slot: 7, geometry: at(sph(0.055, 0.055, 0.055, 5, 3), 0, d.hc + d.hs * 0.9, 0) }); // glowing antenna tip
        parts.push({ slot: 4, geometry: at(cyl(d.sw * 0.5, d.sw * 0.47, d.T * 0.16, 8, 3, 1, true), 0, d.L + d.T * 0.32, 0).scale(1, 1, 0.92) }); // belt
      } }) },
  critter: { label: 'Critter', character: true, slots: [tint('fur', [0.55, 0.33, 0.16]), tint('cloth', [0.25, 0.14, 0.08]), { material: 'face', seed: 1 }, tint('fur', [0.85, 0.7, 0.5])],
    build: (seed) => {
      const r = 0.42 * (0.9 + hash(1, 9, seed) * 0.25), parts = [], cy = 0.16 + r * 0.88, body = { pivot: [0, 0.2, 0], anim: { axis: 'z', amp: 0.09, phase: 0 } }, blob = () => sph(r, r * 0.9, r * 0.95, 9, 6);
      parts.push({ ...body, slot: 0, geometry: at(blob(), 0, cy, 0) });
      parts.push({ ...body, slot: 3, geometry: at(shell(blob(), (x, y, z) => z > 0.45 && y < 0.25, 1.03), 0, cy, 0) }); // pale belly
      parts.push({ ...body, slot: 2, double: true, geometry: at(shell(blob(), (x, y, z) => z > 0.3 && y > -0.1, 1.05, (x, y) => [x / (r * 1.5) + 0.5, (y - r * 0.32) / (r * 1.1) + 0.5]), 0, cy, 0) });
      for (const s of [-1, 1]) {
        parts.push({ ...body, slot: 0, geometry: at(cyl(0.01, r * 0.26, r * 0.6, 5, 1, 1), s * r * 0.5, cy + r * 0.95, 0) }); // ears
        parts.push({ slot: 1, pivot: [s * r * 0.45, 0.2, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.6), geometry: at(sph(r * 0.3, 0.1, r * 0.48, 6, 3), s * r * 0.45, 0.1, r * 0.2) });
      }
      parts.push({ ...body, slot: 3, geometry: at(sph(r * 0.2, r * 0.2, r * 0.2, 5, 3), 0, cy - r * 0.3, -r * 0.95) }); // tail
      return parts;
    } },
};
