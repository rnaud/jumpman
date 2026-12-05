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
 *  front at 0.5, v runs up. A radius near 0 closes the end; a sixth number pushes alternate sides in and out (pleats). Normals are smooth. */
function loft(rings, n = 6) {
  const P = [], U = [], I = [], m = rings.length;
  rings.forEach(([y, rx, rz = rx, cz = 0, cx = 0, pleat = 0], j) => { for (let i = 0; i <= n; i++) { const th = (i / n - 0.5) * TAU, k = 1 + pleat * ((i % n) % 2 ? 1 : -1); P.push(cx + Math.sin(th) * Math.max(rx, 1e-4) * k, y, cz + Math.cos(th) * Math.max(rz, 1e-4) * k); U.push(i / n, j / (m - 1)); } });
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
const skull = (hw, hs, hd, chin = 1, n = 8) => loft([[-0.5, 0.02, 0.1], [-0.44, 0.22 * chin, 0.1], [-0.28, 0.28 + 0.18 * chin, 0.07], [-0.08, 0.47, 0.03], [0.12, 0.5, 0], [0.3, 0.46, -0.04], [0.43, 0.29, -0.05], [0.5, 0.02, -0.05]].map(([y, r, z]) => [y * hs, r * hw, r * hd, z * hd]), n);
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
  const bangs = () => out.push(place(ball(hw * 0.47, hs * 0.14, hd * 0.2, 6, 3), 0, hs * 0.31, hd * 0.36, 0, 0.35)); // a fringe over the brow
  if (style === 'cap') { cap((x, y) => y > 0.22, 1.1); out.push(place(ball(hw * 0.4, hs * 0.04, hd * 0.34, 6, 2), 0, hs * 0.2, hd * 0.52, 0, 0.12)); }
  else if (style === 'tuft') { cap((x, y, z) => y > 0.5 || (z < -0.25 && y > -0.35)); for (const [x, z, rx] of [[0, 0.3, 0.9], [-0.2, 0.2, 0.6], [0.2, 0.15, 0.5], [0, -0.1, -0.4]]) out.push(place(spike(hs * 0.13, hs * 0.34), x * hw, hs * 0.4, z * hd, -x * 1.6, rx)); }
  else if (style === 'spikes') { cap((x, y, z) => y > 0.45 || (z < -0.2 && y > -0.3)); for (const [x, y, rz, rx] of [[0, 0.45, 0, -0.5], [-0.3, 0.3, 0.7, -0.9], [0.3, 0.3, -0.7, -0.9], [0, 0.1, 0, -1.4], [-0.25, -0.05, 0.5, -1.6], [0.25, -0.05, -0.5, -1.6]]) out.push(place(spike(hs * 0.16, hs * 0.42), x * hw, y * hs, -hd * 0.3, rz, rx)); }
  else if (style === 'short') { cap((x, y, z) => y > 0.42 || (z < -0.3 && y > -0.25) || (Math.abs(x) > 0.8 && y > 0.1 && z < 0.2), 1.09); bangs(); out.push(place(ball(hw * 0.47, hs * 0.3, hd * 0.3, 6, 3), 0, hs * 0.12, -hd * 0.3)); for (const s of [-1, 1]) out.push(place(ball(hw * 0.07, hs * 0.16, hd * 0.12, 4, 2), s * hw * 0.48, hs * 0.02, hd * 0.12)); }
  else if (style === 'long' || style === 'bun') {
    cap((x, y, z) => y > 0.4 || (z < -0.15 && y > -0.4) || (Math.abs(x) > 0.75 && y > -0.1 && z < 0.35), 1.09); bangs();
    for (const s of [-1, 1]) out.push(place(loft([[-hs * 0.8, 0.01], [-hs * 0.7, hw * 0.07, hd * 0.1], [-hs * 0.15, hw * 0.11, hd * 0.2], [hs * 0.25, hw * 0.09, hd * 0.22], [hs * 0.33, 0.01]], 4), s * hw * 0.52, 0, hd * 0.05)); // locks beside the face
    if (style === 'long') out.push(loft([[-hs * 1.35, 0.01, 0.01, -hd * 0.55], [-hs * 1.25, hw * 0.34, hd * 0.14, -hd * 0.55], [-hs * 0.6, hw * 0.6, hd * 0.28, -hd * 0.45], [-hs * 0.05, hw * 0.64, hd * 0.42, -hd * 0.28], [hs * 0.36, hw * 0.45, hd * 0.34, -hd * 0.22], [hs * 0.5, 0.01, 0.01, -hd * 0.2]], 7));
    else out.push(place(ball(hs * 0.2, hs * 0.2, hs * 0.2, 6, 3), 0, hs * 0.48, -hd * 0.25));
  } else if (style === 'hood') { cap((x, y, z) => y > 0.15 || z < 0.3, 1.13); out.push(place(spike(hs * 0.22, hs * 0.5, 5), 0, hs * 0.38, -hd * 0.25, 0, -0.9)); }
  else if (style === 'helmet') { cap((x, y, z) => y > 0.12 || z < 0.25, 1.12); out.push(place(ball(hs * 0.04, hs * 0.28, hs * 0.36, 5, 3), 0, hs * 0.62, -hd * 0.1)); }
  return out;
}

/** A two-piece limb hung from a joint: the upper piece leans out (lean) and forward (fwd), the lower piece bends forward at the elbow or knee (bend). */
const hang = (g, at2, lean, fwd, l1 = 0, bend = 0) => { if (l1) { g.rotateX(-bend); g.translate(0, -l1, 0); } g.rotateZ(lean); g.rotateX(-fwd); g.translate(...at2); return g; };

/** Mario 64 recipe. o: h height, head share of height, leg share, w body width, hair, nose, ears, arms { lean, bend, fwd }, stance, extras. */
function toon(o) {
  return (seed) => {
    const v = (i, a = 0.07) => 1 + (hash(i, 9, seed) - 0.5) * 2 * a;
    const H = o.h * v(1, 0.04), hs = H * o.head * v(2, 0.04), hw = hs * (o.headW || 1.08), hd = hs * (o.headD || 0.98), L = H * o.leg, T = H - hs * 0.92 - L, sw = o.w * v(4), parts = [];
    const neck = L + T, hc = H - hs / 2, head = { pivot: [0, neck, 0], anim: { axis: 'z', amp: 0.05, phase: 0 } }, chin = o.chin || 1, belly = o.belly || 0;
    parts.push({ slot: S.body, geometry: loft([[L * 0.72, 0.01], [L * 0.82, sw * 0.4, sw * 0.35], [L + T * 0.3, sw * (0.5 + belly * 0.06), sw * (0.45 + belly * 0.1), sw * (0.03 + belly * 0.08)], [L + T * 0.7, sw * 0.44, sw * 0.37], [L + T * 1.0, sw * 0.22, sw * 0.2], [L + T * 1.1, 0.01]], 7) });
    if (o.pants) parts.push({ slot: S.legs, geometry: loft([[L * 0.7, 0.01], [L * 0.8, sw * 0.43, sw * 0.38], [L + T * 0.28, sw * 0.53, sw * 0.48, sw * 0.03], [L + T * 0.42, sw * 0.51, sw * 0.45, sw * 0.02], [L + T * 0.44, 0.01]], 7) });
    parts.push({ ...head, slot: S.face, geometry: at(faceUV(skull(hw, hs, hd, chin), hw, hs), 0, hc, 0) });
    if (o.nose !== false) parts.push({ ...head, slot: S.face, geometry: at(pin(ball(hs * 0.13, hs * 0.11, hs * 0.14, 6, 3)), 0, hc - hs * 0.13, hd * 0.52) }); // the nose is a real lump, as big as an eye
    if (o.ears !== false) for (const s of [-1, 1]) parts.push({ ...head, slot: S.face, geometry: at(pin(ball(hs * 0.05, hs * 0.11, hs * 0.09, 5, 3)), s * hw * 0.5, hc - hs * 0.08, -hd * 0.03) });
    for (const g of hairFor(o.hair, hw, hs, hd, chin)) parts.push({ ...head, slot: S.hair, geometry: at(g, 0, hc, 0) });
    const A = { lean: 0.5, bend: 0.75, fwd: 0.15, ...o.arms }, th = o.thick || 1, ar = H * 0.05 * th, al = T * 0.8 + L * 0.1, lr = H * 0.07 * th, fist = H * 0.09 * (o.fist || 1), st = o.stance || 1.15; // Mario's fist is a fifth of his height across, his shoe nearly a quarter long
    for (const s of [-1, 1]) {
      const sh = [s * (sw * 0.36 + ar), L + T * 0.82, 0], arm = { pivot: sh, anim: swing(s > 0 ? 0 : Math.PI, 0.8) }, l1 = al * 0.5;
      parts.push({ ...arm, slot: S.body, geometry: hang(loft([[-l1, ar * 0.95], [0, ar * 1.15], [ar * 0.8, 0.01]], 5), sh, s * A.lean, A.fwd) });
      parts.push({ ...arm, slot: S.body, geometry: hang(loft([[-l1, 0.01], [-l1 * 0.96, ar * 0.85], [0, ar * 1.0], [ar * 0.5, 0.01]], 5), sh, s * A.lean, A.fwd, l1, A.bend) });
      parts.push({ ...arm, slot: S.hands, geometry: hang(at(ball(fist, fist * 0.95, fist * 1.05, 6, 4), 0, -l1 - fist * 0.6, 0), sh, s * A.lean, A.fwd, l1, A.bend) });
      parts.push({ ...arm, slot: S.hands, geometry: hang(loft([[-l1 * 1.0, ar * 1.45], [-l1 * 0.72, ar * 1.3], [-l1 * 0.7, 0.01]], 6), sh, s * A.lean, A.fwd, l1, A.bend) }); // glove cuff
      const lx = s * sw * 0.26 * st, leg = { pivot: [lx, L, 0], anim: swing(s > 0 ? Math.PI : 0, 0.7) }, fh = Math.max(H * 0.085, lr * 1.1);
      parts.push({ ...leg, slot: S.legs, geometry: at(loft([[-L + fh, 0.01], [-L + fh * 1.05, lr * 0.85], [-L * 0.3, lr], [0.02, lr * 1.1], [0.05, 0.01]], 5), lx, L, 0) });
      parts.push({ ...leg, slot: S.feet, geometry: at(loft([[-fh * 0.62, 0.01], [-fh * 0.6, lr * 1.25, lr * 1.65], [-fh * 0.1, lr * 1.4, lr * 1.8], [fh * 0.55, lr * 1.1, lr * 1.25, -lr * 0.4], [fh * 0.95, 0.01, 0.01, -lr * 0.5]], 7).rotateY(s * 0.3), lx, fh * 0.62, lr * 0.75) });
    }
    if (o.extras) o.extras(parts, { H, hs, hw, hd, hc, L, T, sw, neck, ar, al, head, fist }, seed);
    return parts;
  };
}

/** Ocarina recipe. Sizes are fractions of the height, taken bone by bone from the game's townsfolk (see CHARACTERS.md):
 *  neck, shoulderY, shoulderX, hipY, kneeY (heights and half-width), chest / waist / hips [width, depth], headW, headD,
 *  arm [upper, fore thickness], armLen [upper, fore], hand [breadth, length], thigh, knee, shin (thickness), legX, foot [length, width],
 *  skirt (height of the hem) with hem [width, depth], plus slouch, belly, bust, hair, ears, beard, arms { lean, bend, fwd } (armR / armL per side), extras. */
function folk(o) {
  return (seed) => {
    const v = (i, a = 0.04) => 1 + (hash(i, 9, seed) - 0.5) * 2 * a, H = o.h * v(1, 0.03), F = (x) => x * H, parts = [];
    const neckY = F(o.neck ?? 0.8), shY = F(o.shoulderY ?? 0.71), shX = F(o.shoulderX ?? 0.085) * v(4), hipY = F(o.hipY ?? 0.52), kneeY = F(o.kneeY ?? 0.29), ankY = F(0.07);
    const [cw, cd] = (o.chest || [0.15, 0.14]).map(F), [ww, wd] = (o.waist || [0.11, 0.1]).map(F), [pw, pd] = (o.hips || [0.16, 0.13]).map(F);
    const hs = H - neckY + F(0.01), hw = F(o.headW ?? 0.155), hd = F(o.headD ?? 0.175), sl = o.slouch || 0, belly = (o.belly || 0) * F(0.05), bust = (o.bust || 0) * F(0.02), chin = o.chin || 0.72;
    const T = shY - hipY, y = (f) => hipY + T * f, lz = (yy) => { const f = Math.max(0, (yy - hipY) / T); return sl * F(0.07) * f * f; }, sz = lz(shY), hz = sz + sl * F(0.05) + F(0.012), hc = neckY + hs * 0.5 - F(0.012) - sl * F(0.012);
    const head = { pivot: [0, neckY, hz], anim: { axis: 'z', amp: 0.04, phase: 0 } };
    // trunk: hips, waist, ribcage, shoulders, as deep as it is wide
    parts.push({ slot: S.body, geometry: loft([[hipY - F(0.03), 0.01, 0.01, 0], [hipY, pw / 2, pd / 2, 0], [y(0.38), ww / 2 + belly * 0.4, wd / 2 + belly * 0.5, lz(y(0.38)) + belly * 0.7], [y(0.74), cw / 2, cd / 2 + bust, lz(y(0.74)) + cd * 0.06 + bust], [y(0.98), shX + F(0.012), cd * 0.36, sz], [y(1) + F(0.035), F(0.042), F(0.042), sz], [y(1) + F(0.05), 0.01, 0.01, sz]], 6) });
    parts.push({ slot: S.skin, geometry: loft([[shY + F(0.015), F(0.033), F(0.036), sz], [neckY + F(0.035), F(0.03), F(0.033), hz - F(0.01)]], 6) });
    parts.push({ slot: 7, geometry: loft([[shY + F(0.008), F(0.058), F(0.056), sz + F(0.004)], [shY + F(0.05), F(0.04), F(0.045), sz]], 6) }); // collar
    if (o.skirt != null) { const hem = F(o.skirt), [hx, hdp] = (o.hem || [0.25, 0.26]).map(F); parts.push({ slot: S.legs, geometry: loft([[hem, hx / 2, hdp / 2, -F(0.01), 0, 0.07], [hem + (hipY - hem) * 0.45, hx * 0.43, hdp * 0.43, 0, 0, 0.05], [hipY, pw * 0.55, pd * 0.57, 0, 0, 0.015], [y(0.36), ww * 0.53 + belly * 0.4, wd * 0.54 + belly * 0.5, lz(y(0.36)) + belly * 0.7], [y(0.4), 0.01, 0.01, lz(y(0.4))]], 10) }); }
    else parts.push({ slot: S.legs, geometry: loft([[hipY - F(0.06), 0.01], [hipY - F(0.04), pw * 0.5, pd * 0.5], [y(0.1), pw * 0.53, pd * 0.54], [y(0.3), ww * 0.54 + belly * 0.4, wd * 0.56 + belly * 0.5, belly * 0.7], [y(0.33), 0.01, 0.01, belly * 0.7]], 6) });
    parts.push({ ...head, slot: S.face, geometry: at(faceUV(skull(hw, hs, hd, chin, 8), hw, hs), 0, hc, hz) });
    parts.push({ ...head, slot: S.face, geometry: at(pin(place(spike(hs * 0.07, hs * 0.19, 3), 0, 0, 0, 0, 1.9)), 0, hc - hs * 0.04, hz + hd * 0.5) }); // nose: a wedge
    for (const s of [-1, 1]) parts.push({ ...head, slot: S.face, geometry: at(pin(o.ears === 'point' ? place(spike(hs * 0.07, hs * 0.42, 3), 0, 0, 0, -s * 1.15, -0.5) : ball(hs * 0.035, hs * 0.1, hs * 0.07, 4, 2)), s * hw * 0.47, hc - hs * 0.06, hz - hd * 0.03) });
    for (const q of hairFor(o.hair, hw, hs, hd, chin)) parts.push({ ...head, slot: S.hair, geometry: at(q, 0, hc, hz) });
    if (o.beard) parts.push({ ...head, slot: S.hair, geometry: at(loft([[-hs * (0.6 + o.beard), 0.01, 0.01, hd * 0.3], [-hs * 0.62, hw * 0.24, hd * 0.12, hd * 0.34], [-hs * 0.32, hw * 0.42, hd * 0.16, hd * 0.38], [-hs * 0.14, hw * 0.3, hd * 0.1, hd * 0.44]], 5), 0, hc, hz) });
    const [uaT, faT] = (o.arm || [0.05, 0.042]).map(F), ua = uaT / 2, fa = faT / 2, [l1, l2] = (o.armLen || [0.17, 0.13]).map(F), [hb, hl] = (o.hand || [0.055, 0.075]).map(F);
    const thR = F(o.thigh ?? 0.065) / 2, knR = F(o.knee ?? (o.thigh ?? 0.065) * 0.8) / 2, shR = F(o.shin ?? 0.05) / 2, [fl, fw] = (o.foot || [0.16, 0.05]).map(F), fh = F(0.032), arms = [];
    for (const s of [-1, 1]) {
      const A = { lean: 0.14, bend: 0.3, fwd: sl * 0.2, ...o.arms, ...(s > 0 ? o.armR : o.armL) }, sh = [s * shX, shY - F(0.012), sz], arm = { pivot: sh, anim: swing(s > 0 ? 0 : Math.PI, 0.55) }, hg = (g, lower) => hang(g, sh, s * A.lean, A.fwd, lower ? l1 : 0, A.bend);
      arms[s] = { ...arm, hg, l1, l2 };
      parts.push({ ...arm, slot: S.body, geometry: hg(loft([[-l1, ua * 0.85], [-l1 * 0.5, ua * 1.05], [-l1 * 0.1, ua * (o.puff ? 1.6 : 1.25)], [ua * 0.5, ua * 0.95], [ua * 1.0, 0.01]], 4)) }); // shoulder, upper arm
      parts.push({ ...arm, slot: o.sleeves === false ? S.skin : S.body, geometry: hg(loft([[-l2, fa * 0.7], [-l2 * 0.7, fa * 0.9], [-l2 * 0.3, fa * 1.12], [0, ua * 0.9], [ua * 0.35, 0.01]], 4), true) });
      parts.push({ ...arm, slot: 7, geometry: hg(loft([[-l2 * 1.02, fa * 0.95], [-l2 * 0.86, fa * 1.08], [-l2 * 0.84, fa * 0.5]], 4), true) }); // cuff
      parts.push({ ...arm, slot: S.hands, geometry: hg(at(loft([[-hl, 0.01], [-hl * 0.93, hb * 0.2, hb * 0.34], [-hl * 0.5, hb * 0.3, hb * 0.52], [-hl * 0.14, hb * 0.27, hb * 0.45], [0, fa * 0.75]], 5), 0, -l2, 0), true) }); // mitten
      parts.push({ ...arm, slot: S.hands, geometry: hg(place(spike(hb * 0.16, hl * 0.5, 3), 0, -l2 - hl * 0.3, hb * 0.4, 0, 2.3), true) }); // thumb
      const lx = s * F(o.legX ?? 0.045), leg = { pivot: [lx, hipY, 0], anim: swing(s > 0 ? Math.PI : 0, 0.5) }, kn = kneeY - hipY, an = ankY - hipY;
      parts.push({ ...leg, slot: o.skirt != null ? S.skin : S.legs, geometry: at(loft([[kn - F(0.015), knR * 0.9], [kn + F(0.02), knR * 1.05, knR * 1.1, F(0.004)], [kn * 0.45, thR], [-F(0.02), thR * 1.1], [F(0.01), 0.01]], 5), lx, hipY, 0) }); // thigh, gathered at the knee
      parts.push({ ...leg, slot: o.skirt != null || o.socks ? S.skin : S.legs, geometry: at(loft([[an, shR * 0.72], [kn - (kn - an) * 0.35, shR * 1.15, shR * 1.2, -shR * 0.25], [kn + F(0.005), shR * 0.95]], 4), lx, hipY, 0) }); // shin with a calf
      parts.push({ ...leg, slot: 7, geometry: at(loft([[an + F(0.035), shR * 0.95], [an - F(0.005), shR * 1.1]], 4), lx, hipY, 0) }); // boot top
      parts.push({ ...leg, slot: S.feet, geometry: at(loft([[0, 0.01, 0.01, fl * 0.22], [0.004, fw * 0.5, fl * 0.5, fl * 0.22], [fh * 0.7, fw * 0.5, fl * 0.47, fl * 0.2], [fh * 1.4, fw * 0.4, fl * 0.27, fl * 0.04], [ankY * 1.02, shR * 0.85, shR * 0.9, 0], [ankY * 1.08, 0.01]], 6).rotateY(s * 0.2), lx, 0, 0) }); // long flat shoe
    }
    if (o.extras) o.extras(parts, { H, F, hs, hw, hd, hc, hz, sz, shX, shY, hipY, neckY, head, arms, cw, cd, pw, pd, y }, seed);
    return parts;
  };
}

const SKIN = [0.98, 0.78, 0.6], face = (seed, skin = SKIN, eyes) => ({ material: 'visage', seed, colorA: skin, ...(eyes ? { colorC: eyes } : {}) });
const plain = (c) => tint('cloth', c), flat = (c) => tint('flatcolor', c), wear = (seed, a, b, c) => ({ material: 'garment', seed, colorA: a, colorB: b, colorC: c });
const armOf = (d, s) => ({ pivot: [s * (d.sw * 0.47 + d.ar * 0.4), d.L + d.T * 0.9, d.sz || 0], anim: swing(s > 0 ? 0 : Math.PI, 0.55) });

export const CHARACTERS = {
  hero: { label: 'Hero (Mario 64 recipe)', character: true, slots: [flat([0.05, 0.55, 0.75]), flat([0.16, 0.18, 0.62]), tint('skin', SKIN), face(3), tint('fur', [0.45, 0.25, 0.1]), flat([0.45, 0.2, 0.08]), flat([1, 1, 1]), flat([1, 0.78, 0.05])],
    build: toon({ h: 1.2, head: 0.47, leg: 0.19, w: 0.38, hair: 'tuft', pants: true, stance: 1.25, arms: { lean: 0.55, bend: 0.9, fwd: 0.2 },
      extras(parts, d) { // scarf: a ring at the neck with a tail behind, and thick eyebrows as real geometry
        parts.push({ slot: 7, geometry: loft([[d.neck - d.T * 0.12, d.sw * 0.3, d.sw * 0.27], [d.neck + d.T * 0.02, d.sw * 0.34, d.sw * 0.31], [d.neck + d.T * 0.16, d.sw * 0.27, d.sw * 0.25]], 7) });
        parts.push({ slot: 7, pivot: [0, d.neck, -d.sw * 0.25], anim: { axis: 'x', amp: 0.25, phase: 1 }, geometry: place(loft([[-d.T * 0.9, 0.01], [-d.T * 0.85, d.sw * 0.13, 0.012], [0, d.sw * 0.1, 0.012]], 4), 0, d.neck, -d.sw * 0.27, 0, -0.5) });
      } }) },
  sprout: { label: 'Sprout villager (Mario 64 recipe)', character: true, slots: [flat([0.9, 0.22, 0.12]), flat([1, 1, 1]), tint('skin', SKIN), face(0), flat([0.25, 0.68, 0.2]), flat([0.42, 0.2, 0.08]), tint('skin', SKIN)],
    build: toon({ h: 0.95, head: 0.5, leg: 0.12, w: 0.42, hair: false, nose: false, headW: 1.12, belly: 1, arms: { lean: 1.0, bend: 0.5, fwd: 0.1 },
      extras(parts, d) { // leaf hat: a wide dome with a curled stalk
        parts.push({ ...d.head, slot: S.hair, geometry: at(loft([[d.hs * 0.12, d.hw * 0.66, d.hd * 0.66], [d.hs * 0.2, d.hw * 0.7, d.hd * 0.7], [d.hs * 0.45, d.hw * 0.5, d.hd * 0.5], [d.hs * 0.6, d.hw * 0.2, d.hd * 0.2], [d.hs * 0.64, 0.01]], 8), 0, d.hc, 0) });
        parts.push({ ...d.head, slot: S.hair, geometry: place(spike(d.hs * 0.07, d.hs * 0.34, 4), 0, d.hc + d.hs * 0.58, 0, 0.5) });
      } }) },
  villager: { label: 'Carpenter (Ocarina recipe)', character: true, slots: [wear(2, [0.95, 0.8, 0.45], [0.2, 0.35, 0.7], [0.75, 0.45, 0.2]), plain([0.86, 0.84, 0.8]), tint('skin', [0.93, 0.78, 0.5]), face(1, [0.93, 0.78, 0.5], [0.3, 0.3, 0.2]), tint('fur', [0.2, 0.12, 0.06]), flat([0.15, 0.25, 0.62]), tint('skin', [0.93, 0.78, 0.5]), flat([0.2, 0.32, 0.7])],
    // measured from the game's carpenter: a chest deeper than it is wide, arms as thick as the neck is long, hands two thirds of a head, baggy thighs over thin shins, long flat shoes
    build: folk({ h: 1.45, neck: 0.775, shoulderY: 0.69, shoulderX: 0.15, hipY: 0.44, kneeY: 0.23, chest: [0.29, 0.3], waist: [0.29, 0.3], hips: [0.31, 0.31], belly: 0.8, slouch: 1, headW: 0.19, headD: 0.2, chin: 1,
      arm: [0.11, 0.095], armLen: [0.19, 0.14], hand: [0.13, 0.12], thigh: 0.17, knee: 0.1, shin: 0.07, legX: 0.1, foot: [0.24, 0.12], hair: 'short', sleeves: false, socks: true, arms: { lean: 0.3, bend: 0.55, fwd: 0.15 },
      extras(parts, d) { parts.push({ ...d.head, slot: S.hair, geometry: at(ball(d.hw * 0.3, d.hs * 0.055, d.hd * 0.09, 5, 2), 0, d.hc - d.hs * 0.2, d.hz + d.hd * 0.5) }); // moustache
        parts.push({ slot: 7, geometry: loft([[d.y(0.3), d.pw * 0.5, d.pd * 0.55, d.F(0.03)], [d.y(1.0), d.shX * 0.9, d.cd * 0.42, d.sz + d.F(0.01)], [d.y(1.02), 0.01, 0.01, d.sz]], 8).scale(0.5, 1, 1.04).translate(d.shX * 0.45, 0, 0) }); } }) }, // sash over one shoulder
  woman: { label: 'Townswoman (Ocarina recipe)', character: true, slots: [wear(5, [0.55, 0.25, 0.2], [0.92, 0.88, 0.75], [0.2, 0.3, 0.25]), wear(1, [0.2, 0.42, 0.36], [0.85, 0.8, 0.6], [0.9, 0.85, 0.6]), tint('skin', SKIN), face(4, SKIN, [0.2, 0.35, 0.75]), tint('fur', [0.72, 0.28, 0.1]), plain([0.35, 0.18, 0.1]), tint('skin', SKIN), flat([0.92, 0.88, 0.75])],
    // measured from the game's townswoman: head a fifth of the height and wider than the ribcage, legs over half, a bell of a skirt, arms folded
    build: folk({ h: 1.42, neck: 0.8, shoulderY: 0.715, shoulderX: 0.08, hipY: 0.55, kneeY: 0.31, chest: [0.14, 0.14], waist: [0.105, 0.1], hips: [0.17, 0.15], bust: 1, headW: 0.16, headD: 0.18,
      arm: [0.048, 0.04], armLen: [0.15, 0.12], hand: [0.055, 0.075], thigh: 0.05, shin: 0.045, foot: [0.15, 0.048], skirt: 0.17, hem: [0.26, 0.27], hair: 'long', ears: 'point', puff: true, arms: { lean: -0.1, bend: 1.35, fwd: 0.2 } }) },
  elder: { label: 'Elder (Ocarina recipe)', character: true, slots: [wear(3, [0.42, 0.3, 0.52], [0.85, 0.75, 0.4], [0.85, 0.75, 0.4]), wear(7, [0.42, 0.3, 0.52], [0.85, 0.75, 0.4], [0.3, 0.2, 0.4]), tint('skin', [0.9, 0.72, 0.58]), face(7, [0.9, 0.72, 0.58], [0.3, 0.3, 0.35]), tint('fur', [0.88, 0.88, 0.85]), plain([0.3, 0.2, 0.12]), tint('skin', [0.9, 0.72, 0.58]), flat([0.85, 0.75, 0.4]), tint('woodgrain', [0.5, 0.33, 0.16])],
    // small, big-headed, bent over a staff, robe to the floor
    build: folk({ h: 1.15, neck: 0.74, shoulderY: 0.66, shoulderX: 0.1, hipY: 0.42, kneeY: 0.24, chest: [0.2, 0.2], waist: [0.19, 0.19], hips: [0.22, 0.2], slouch: 1.6, headW: 0.2, headD: 0.22, arm: [0.06, 0.055], armLen: [0.16, 0.13], hand: [0.075, 0.09],
      skirt: 0.03, hem: [0.36, 0.34], foot: [0.17, 0.07], hair: 'bun', beard: 0.8, armR: { lean: 0.3, bend: 1.3, fwd: 0.45 }, armL: { lean: 0.15, bend: 0.8, fwd: -0.35 },
      extras(parts, d) { const x = d.shX + d.F(0.1), z = d.sz + d.F(0.22); parts.push({ slot: 8, geometry: at(cyl(0.02, 0.026, d.H * 1.05, 4, 1, 1), x, d.H * 0.525, z) }); parts.push({ slot: 8, geometry: at(ball(0.055, 0.055, 0.055, 5, 3), x, d.H * 1.07, z) }); } }) },
  knight: { label: 'Guard (Ocarina recipe)', character: true, slots: [flat([0.62, 0.66, 0.72]), flat([0.42, 0.45, 0.52]), tint('skin', SKIN), face(10, SKIN, [0.3, 0.25, 0.2]), flat([0.72, 0.75, 0.8]), flat([0.2, 0.2, 0.24]), tint('cloth', [0.4, 0.3, 0.2]), flat([0.85, 0.7, 0.2]), wear(4, [0.72, 0.1, 0.1], [0.9, 0.75, 0.2], [0.9, 0.75, 0.2]), 'diamonds', tint('woodgrain', [0.5, 0.33, 0.16])],
    // broad, planted, chest out, spear arm bent
    build: folk({ h: 1.6, neck: 0.815, shoulderY: 0.73, shoulderX: 0.13, hipY: 0.5, kneeY: 0.28, chest: [0.26, 0.21], waist: [0.19, 0.16], hips: [0.2, 0.17], headW: 0.15, headD: 0.17, chin: 0.9, arm: [0.085, 0.075], armLen: [0.18, 0.14], hand: [0.085, 0.09],
      thigh: 0.1, shin: 0.085, legX: 0.065, foot: [0.19, 0.085], hair: 'helmet', armR: { lean: 0.3, bend: 1.15, fwd: 0.1 }, armL: { lean: 0.35, bend: 0.95, fwd: 0.2 },
      extras(parts, d) {
        for (const s of [-1, 1]) parts.push({ pivot: d.arms[s].pivot, anim: d.arms[s].anim, slot: 4, geometry: at(ball(d.F(0.062), d.F(0.04), d.F(0.06), 6, 3), s * (d.shX + d.F(0.015)), d.shY + d.F(0.012), d.sz) }); // shoulder plates
        parts.push({ slot: 4, geometry: loft([[d.y(0.45), d.cw * 0.47, d.cd * 0.5, d.F(0.012)], [d.y(0.72), d.cw * 0.53, d.cd * 0.6, d.F(0.03)], [d.y(0.97), d.shX + d.F(0.018), d.cd * 0.42, d.F(0.005)]], 8) }); // breastplate
        parts.push({ slot: 8, geometry: loft([[d.hipY - d.F(0.17), d.pw * 0.62, d.pd * 0.62, 0, 0, 0.05], [d.y(0.2), d.pw * 0.53, d.pd * 0.54], [d.y(0.24), 0.01]], 8) }); // tabard skirt
        const x = d.shX + d.F(0.1), z = d.F(0.17);
        parts.push({ slot: 10, geometry: at(cyl(0.016, 0.016, d.H * 1.2, 4, 1, 1), x, d.H * 0.6, z) }); parts.push({ slot: 4, geometry: at(spike(0.045, 0.2, 4), x, d.H * 1.2, z) }); // spear, planted
        parts.push({ slot: 9, geometry: place(cyl(d.F(0.13), d.F(0.13), 0.04, 8, 1, 1), -d.shX - d.F(0.1), d.hipY + d.F(0.1), d.F(0.1), Math.PI / 2, 0).rotateY(0.5) }); // round shield
      } }) },
  ghoul: { label: 'Ghoul enemy (Ocarina recipe)', character: true, enemy: true, slots: [tint('skin', [0.7, 0.72, 0.62]), wear(6, [0.3, 0.26, 0.2], [0.18, 0.15, 0.12], [0.3, 0.1, 0.1]), tint('skin', [0.7, 0.72, 0.62]), face(2, [0.7, 0.72, 0.62]), tint('fur', [0.2, 0.2, 0.2]), tint('skin', [0.62, 0.64, 0.55]), tint('skin', [0.62, 0.64, 0.55]), tint('skin', [0.6, 0.62, 0.53])],
    // measured from the game's undead: wide flat ribcage on a pinched waist, head hung forward of the chest, stick limbs, long hands
    build: folk({ h: 1.5, neck: 0.78, shoulderY: 0.74, shoulderX: 0.135, hipY: 0.52, kneeY: 0.27, chest: [0.27, 0.15], waist: [0.14, 0.11], hips: [0.17, 0.13], slouch: 2.6, headW: 0.16, headD: 0.2, chin: 0.5,
      arm: [0.06, 0.05], armLen: [0.19, 0.19], hand: [0.07, 0.13], thigh: 0.085, shin: 0.05, legX: 0.05, foot: [0.17, 0.075], skirt: 0.4, hem: [0.2, 0.17], hair: false, sleeves: false, arms: { lean: 0.15, bend: 0.5, fwd: 0.55 } }) },
  robot: { label: 'Robot (Mario 64 recipe)', character: true, slots: [flat([0.85, 0.55, 0.1]), flat([0.35, 0.37, 0.42]), flat([0.5, 0.52, 0.56]), flat([0.78, 0.8, 0.84]), 'hazard', flat([0.25, 0.26, 0.3]), flat([0.35, 0.37, 0.42]), 'lantern', { material: 'face', seed: 4, colorA: [0.1, 0.9, 0.9] }, flat([0.05, 0.07, 0.1])],
    build: toon({ h: 1.3, head: 0.3, leg: 0.22, w: 0.6, thick: 0.9, headW: 1.25, hair: false, nose: false, ears: false, arms: { lean: 0.6, bend: 0.9, fwd: 0.1 },
      extras(parts, d) {
        parts.push({ ...d.head, slot: 9, geometry: at(ball(d.hw * 0.42, d.hs * 0.36, d.hd * 0.12, 6, 2), 0, d.hc, d.hd * 0.44) }); // dark screen
        parts.push({ ...d.head, slot: 8, double: true, geometry: at(new THREE.PlaneGeometry(d.hw * 0.72, d.hs * 0.62).toNonIndexed(), 0, d.hc, d.hd * 0.57) }); // glowing eyes on it
        parts.push({ ...d.head, slot: 2, geometry: at(cyl(0.012, 0.012, d.hs * 0.4, 4, 1, 1), 0, d.hc + d.hs * 0.66, 0) });
        parts.push({ ...d.head, slot: 7, geometry: at(ball(0.055, 0.055, 0.055, 5, 3), 0, d.hc + d.hs * 0.9, 0) }); // glowing antenna tip
        parts.push({ slot: 4, geometry: loft([[d.L + d.T * 0.22, d.sw * 0.52, d.sw * 0.47, d.sw * 0.03], [d.L + d.T * 0.4, d.sw * 0.52, d.sw * 0.46, d.sw * 0.03]], 7) }); // belt
      } }) },
  critter: { label: 'Burr enemy (Mario 64 recipe)', character: true, enemy: true, slots: [face(2, [0.8, 0.45, 0.15]), flat([0.3, 0.14, 0.05]), flat([0.25, 0.5, 0.12]), flat([1, 0.95, 0.8])],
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
for (const c of Object.values(CHARACTERS)) c.view = [[1.35, 1.15, 3.0], [0, 0.8, 0]];
