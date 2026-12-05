// Characters built the way the N64 games build them (see GEOMETRY.md): a handful of rigid pieces with no bending
// skin, 80 to 400 triangles, big head, big hands and feet, flat-coloured clothes, and the face as a small decal.
// Each limb is a part with a pivot and a swing, so a walk cycle is just rotating the pieces.
import * as THREE from 'three';
import { box, cyl, card, at } from './assets.js';
import { hash } from './texgen.js';

const tint = (material, colorA) => ({ material, colorA });
const swing = (phase, amp = 0.7) => ({ axis: 'x', amp, phase });
const ball = (r, squash = 1) => { const g = new THREE.IcosahedronGeometry(r, 0).toNonIndexed(); g.scale(1, squash, 1); g.computeVertexNormals(); const p = g.attributes.position, uv = new Float32Array(p.count * 2); for (let i = 0; i < p.count; i++) uv.set([p.getX(i) / r * 0.5 + 0.5, p.getY(i) / r * 0.5 + 0.5], i * 2); g.setAttribute('uv', new THREE.BufferAttribute(uv, 2)); return g; };

/** Two-legged figure. o: h total height, head share of height, leg share, w shoulder width, boxy body, extras(parts, dims). */
function biped(o) {
  return (seed) => {
    const v = (i, a = 0.1) => 1 + (hash(i, 9, seed) - 0.5) * 2 * a; // small per-seed variation
    const H = o.h * v(1, 0.06), hs = H * o.head * v(2), L = H * o.leg * v(3), T = H - hs - L, sw = o.w * v(4), ar = sw * 0.14 * (o.thick || 1), lr = sw * 0.17 * (o.thick || 1);
    const hw = hs * (o.headW || 1), neck = L + T, armLen = T * 0.95, parts = [];
    const S = o.map; // slot numbers: body, legs, skin, face, hair, feet, hands
    parts.push({ slot: S.body, geometry: o.boxy ? at(box(sw, T, sw * 0.6, sw, T), 0, L + T / 2, 0) : at(cyl(sw * 0.5, sw * 0.4, T, 6, 2, 1), 0, L + T / 2, 0) });
    const head = { pivot: [0, neck, 0], anim: { axis: 'z', amp: 0.06, phase: 0 } };
    parts.push({ ...head, slot: S.skin, geometry: at(box(hw, hs, hs * 0.9, hw, hs), 0, neck + hs / 2, 0) });
    parts.push({ ...head, slot: S.face, double: true, geometry: at(card(hw * 0.92, hs * 0.92), 0, neck + hs * 0.48, hs * 0.45 + 0.012) });
    if (o.hair !== false) { parts.push({ ...head, slot: S.hair, geometry: at(box(hw * 1.08, hs * 0.34, hs * 0.98), 0, neck + hs * 0.9, -hs * 0.02) }); parts.push({ ...head, slot: S.hair, geometry: at(box(hw * 1.08, hs * 0.7, hs * 0.3), 0, neck + hs * 0.6, -hs * 0.4) }); }
    for (const s of [-1, 1]) {
      const sx = s * (sw / 2 + ar * 0.9), arm = { pivot: [sx, neck - ar, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.75) };
      parts.push({ ...arm, slot: S.body, geometry: at(cyl(ar, ar * 0.85, armLen * 0.78, 5, 1, 1), sx, neck - ar - armLen * 0.39, 0) });
      parts.push({ ...arm, slot: S.hands, geometry: at(box(ar * 2.7, ar * 2.7, ar * 2.7), sx, neck - ar - armLen * 0.86, 0) });
      const lx = s * sw * 0.24, leg = { pivot: [lx, L, 0], anim: swing(s > 0 ? Math.PI : 0, 0.65) };
      parts.push({ ...leg, slot: S.legs, geometry: at(cyl(lr, lr * 0.9, L * 0.8, 5, 1, 1), lx, L * 0.6, 0) });
      parts.push({ ...leg, slot: S.feet, geometry: at(box(lr * 2.5, L * 0.24, lr * 4.2), lx, L * 0.12, lr * 0.9) });
    }
    if (o.extras) o.extras(parts, { H, hs, hw, L, T, sw, neck, ar, head, armLen }, S);
    return parts;
  };
}

export const CHARACTERS = {
  hero: { label: 'Hero', character: true, slots: [tint('cloth', [0.2, 0.55, 0.28]), tint('cloth', [0.5, 0.36, 0.2]), 'skin', 'face', tint('cloth', [0.75, 0.16, 0.14]), tint('cloth', [0.3, 0.18, 0.1]), tint('cloth', [0.92, 0.92, 0.88])],
    build: biped({ h: 1.2, head: 0.34, leg: 0.24, w: 0.46, thick: 1.1, map: { body: 0, legs: 1, skin: 2, face: 3, hair: 4, feet: 5, hands: 6 }, hair: false,
      extras(parts, d, S) { // cap with a brim
        parts.push({ ...d.head, slot: S.hair, geometry: at(box(d.hw * 1.1, d.hs * 0.32, d.hs * 1.0), 0, d.neck + d.hs * 0.95, 0) });
        parts.push({ ...d.head, slot: S.hair, geometry: at(box(d.hw * 0.9, d.hs * 0.08, d.hs * 0.45), 0, d.neck + d.hs * 0.82, d.hs * 0.62) });
      } }) },
  villager: { label: 'Villager', character: true, slots: [tint('cloth', [0.25, 0.4, 0.75]), tint('cloth', [0.55, 0.5, 0.4]), 'skin', { material: 'face', seed: 3 }, tint('fur', [0.42, 0.26, 0.12]), tint('cloth', [0.25, 0.16, 0.1]), 'skin'],
    build: biped({ h: 1.25, head: 0.3, leg: 0.3, w: 0.42, map: { body: 0, legs: 1, skin: 2, face: 3, hair: 4, feet: 5, hands: 6 } }) },
  knight: { label: 'Knight', character: true, slots: ['metal', 'metal', 'skin', { material: 'face', seed: 2 }, 'metal', tint('cloth', [0.2, 0.2, 0.24]), 'metal', tint('cloth', [0.7, 0.12, 0.12]), 'diamonds'],
    build: biped({ h: 1.4, head: 0.27, leg: 0.3, w: 0.56, thick: 1.15, boxy: true, map: { body: 0, legs: 1, skin: 2, face: 3, hair: 4, feet: 5, hands: 6 },
      extras(parts, d) {
        parts.push({ ...d.head, slot: 7, geometry: at(box(0.06, d.hs * 0.5, d.hs * 0.7), 0, d.neck + d.hs * 1.25, -d.hs * 0.1) }); // plume
        const arm = (s) => ({ pivot: [s * (d.sw / 2 + d.ar * 0.9), d.neck - d.ar, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.75) });
        parts.push({ ...arm(1), slot: 4, geometry: at(box(0.06, 0.06, d.T * 1.5), d.sw / 2 + d.ar, d.neck - d.ar - d.armLen * 0.86, d.T * 0.8) }); // sword
        parts.push({ ...arm(-1), slot: 8, geometry: at(box(0.06, d.T * 0.9, d.T * 0.75, d.T * 0.75, d.T * 0.9), -(d.sw / 2 + d.ar * 2.4), d.neck - d.ar - d.armLen * 0.6, 0.05) }); // shield
        parts.push({ slot: 7, geometry: at(box(d.sw * 0.95, d.T * 1.15, 0.04), 0, d.L + d.T * 0.45, -d.sw * 0.34) }); // cape
      } }) },
  robot: { label: 'Robot', character: true, slots: ['panel', 'corrugated', 'metal', { material: 'face', seed: 4, colorA: [0.1, 0.9, 0.9] }, 'hazard', 'metal', 'corrugated', 'lantern'],
    build: biped({ h: 1.3, head: 0.3, leg: 0.26, w: 0.6, thick: 0.9, boxy: true, headW: 1.25, hair: false, map: { body: 0, legs: 1, skin: 2, face: 3, hair: 4, feet: 5, hands: 6 },
      extras(parts, d) {
        parts.push({ ...d.head, slot: 2, geometry: at(cyl(0.015, 0.015, d.hs * 0.5, 4, 1, 1), 0, d.neck + d.hs * 1.25, 0) });
        parts.push({ ...d.head, slot: 7, geometry: at(box(0.09, 0.09, 0.09, 0.09), 0, d.neck + d.hs * 1.52, 0) }); // glowing antenna tip
        parts.push({ slot: 4, geometry: at(box(d.sw * 1.02, d.T * 0.18, d.sw * 0.62, d.sw), 0, d.L + d.T * 0.2, 0) });
      } }) },
  critter: { label: 'Critter', character: true, slots: [tint('fur', [0.55, 0.33, 0.16]), tint('cloth', [0.25, 0.14, 0.08]), { material: 'face', seed: 1 }, tint('fur', [0.85, 0.7, 0.5])],
    build: (seed) => {
      const r = 0.42 * (0.9 + hash(1, 9, seed) * 0.25), parts = [];
      const body = { pivot: [0, 0.2, 0], anim: { axis: 'z', amp: 0.09, phase: 0 } };
      parts.push({ ...body, slot: 0, geometry: at(ball(r, 0.9), 0, 0.2 + r * 0.85, 0) });
      parts.push({ ...body, slot: 3, geometry: at(ball(r * 0.62, 0.8), 0, 0.2 + r * 0.6, r * 0.5) }); // pale belly
      parts.push({ ...body, slot: 2, double: true, geometry: at(card(r * 1.1, r * 1.1), 0, 0.2 + r * 1.15, r * 0.82, 0, -0.25) });
      for (const s of [-1, 1]) {
        parts.push({ ...body, slot: 0, geometry: at(cyl(0.01, r * 0.26, r * 0.6, 4, 1, 1), s * r * 0.5, 0.2 + r * 1.85, 0) }); // ears
        parts.push({ slot: 1, pivot: [s * r * 0.45, 0.2, 0], anim: swing(s > 0 ? 0 : Math.PI, 0.6), geometry: at(box(r * 0.5, 0.2, r * 0.85), s * r * 0.45, 0.1, r * 0.15) });
      }
      return parts;
    } },
};
