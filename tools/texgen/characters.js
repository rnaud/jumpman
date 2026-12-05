// Characters built the way the N64 games build them (see CHARACTERS.md, measured from the real models).
// Two recipes, because the games use two:
//   toon  - Mario 64: 4 to 20 rigid pieces, flat-coloured, head 40-50% of the height, fists and shoes as big as the
//           face, almost no neck or legs, and the only texture is the face painted on the head.
//   folk  - Ocarina: one slim figure 5 to 6 heads tall, 300-450 triangles, every surface textured with a tiny
//           clothing or face texture, limbs that are 4-sided tubes with a knee and an elbow, skirts and hair as cones.
// Shapes are lofted from a few cross-sections (never boxes, never perfect spheres) and lit smoothly at run time.
// Each limb is a part with a pivot and a swing, so a walk cycle is just rotating the pieces.
import * as THREE from 'three';
import { cyl, at, box } from './assets.js';
import { hash } from './texgen.js';

const TAU = Math.PI * 2;
const tint = (material, colorA, more) => ({ material, colorA, ...more });
const swing = (phase, amp = 0.7) => ({ axis: 'x', amp, phase });
/** Skin of cross-sections [y, rx, rz = rx, cz = 0, cx = 0] from bottom to top, n sides. u runs round the body with the
 *  front at 0.5, v runs up. A radius near 0 closes the end; a sixth number pushes alternate sides in and out (pleats). Normals are smooth. */
function loft(rings, n = 6, warp, pick) {
  const P = [], U = [], I = [], X = [], m = rings.length, shut = (j) => Math.max(rings[j][1], rings[j][2] ?? rings[j][1]) < 0.0105;
  rings.forEach(([y, rx, rz = rx, cz = 0, cx = 0, pleat = 0], j) => { for (let i = 0; i <= n; i++) { const th = (i / n - 0.5) * TAU, k = shut(j) ? 0 : 1 + pleat * ((i % n) % 2 ? 1 : -1), q = [cx + Math.sin(th) * rx * k, y, cz + Math.cos(th) * rz * k]; /* a closed end is one point: no gaps between the triangles of its fan */ P.push(...(warp ? warp(j, ...q) : q)); U.push(i / n, j / (m - 1)); } });
  for (let j = 0; j < m - 1; j++) for (let i = 0; i < n; i++) { const a = j * (n + 1) + i, b = a + 1, c = a + n + 1, d = c + 1, to = !pick || pick(j, i) ? I : X; if (!shut(j)) to.push(a, b, c); if (!shut(j + 1)) to.push(b, d, c); } // a closed end is a fan: no zero-area triangles
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2)); g.setIndex(pick ? I.concat(X) : I); g.computeVertexNormals(); // normals from the whole shape, so a patch cut out of it is lit the same
  const N = g.attributes.normal;
  rings.forEach(([, rx], j) => {
    const a = j * (n + 1), b = a + n, x = N.getX(a) + N.getX(b), y = N.getY(a) + N.getY(b), z = N.getZ(a) + N.getZ(b), l = Math.hypot(x, y, z) || 1;
    N.setXYZ(a, x / l, y / l, z / l); N.setXYZ(b, x / l, y / l, z / l);
    if (shut(j)) for (let i = 0; i <= n; i++) N.setXYZ(a + i, 0, j < m / 2 ? -1 : 1, 0);
  });
  if (pick) g.setIndex(I);
  return g.toNonIndexed();
}
/** A band or sheet that is open by design (collar, cuff, belt, tabard): drawn from both sides, so its inside is never a hole. */
const open = (g) => { g.userData.double = true; return g; };
/** Squashed ball: n sides, m bands. */
const ball = (rx, ry = rx, rz = rx, n = 6, m = 4) => loft(Array.from({ length: m + 1 }, (_, j) => { const f = Math.PI * (j / m - 0.5); return [ry * Math.sin(f), rx * Math.cos(f), rz * Math.cos(f)]; }), n);
/** Head: narrow jaw, wide cheeks, round cranium. chin 1 = round, 0.6 = pointed. */
const skull = (hw, hs, hd, chin = 1, n = 8, lite = false, pick) => loft((lite ? [[-0.5, 0, 0.1], [-0.35, 0.22 + 0.2 * chin, 0.08], [-0.08, 0.47, 0.03], [0.2, 0.5, -0.02], [0.42, 0.3, -0.05], [0.5, 0, -0.05]] // Ocarina heads: 8 sides, 5 bands, about 64 triangles
  : [[-0.5, 0, 0.1], [-0.44, 0.22 * chin, 0.1], [-0.28, 0.28 + 0.18 * chin, 0.07], [-0.08, 0.47, 0.03], [0.12, 0.5, 0], [0.3, 0.46, -0.04], [0.43, 0.29, -0.05], [0.5, 0, -0.05]]).map(([y, r, z]) => (r ? [y * hs, r * hw, r * hd, z * hd] : [y * hs, 0.01, 0.01, z * hd])), n, null, pick);
/** A head the way the games texture one: plain skin, with the two front panels at eye height carrying the eye texture (one eye,
 *  mirrored) and the two below carrying the mouth. Returns [skin, eyes, mouth] geometries. */
function faceParts(hw, hs, hd, chin, lite) {
  const eyeB = lite ? [2] : [3, 4], mouthB = lite ? [1] : [1, 2], front = (i) => i === 3 || i === 4, is = (bands) => (j, i) => bands.includes(j) && front(i);
  const span = (g, flip) => { g.computeBoundingBox(); const b = g.boundingBox, p = g.attributes.position, uv = g.attributes.uv; for (let i = 0; i < p.count; i++) { const u = (p.getX(i) - b.min.x) / (b.max.x - b.min.x); uv.setXY(i, flip ? 1 - u : u, (p.getY(i) - b.min.y) / (b.max.y - b.min.y)); } return g; };
  const eyes = [3, 4].map((side) => span(skull(hw, hs, hd, chin, 8, lite, (j, i) => eyeB.includes(j) && i === side), side === 4));
  return [pin(skull(hw, hs, hd, chin, 8, lite, (j, i) => !is(eyeB)(j, i) && !is(mouthB)(j, i))), eyes, span(skull(hw, hs, hd, chin, 8, lite, is(mouthB)))];
}
/** A hand the way Ocarina builds one, hanging from the wrist at the origin: a flat slab (palm, then the four fingers as one block
 *  bent at the knuckles towards the palm) and a thumb wedge off the front edge. About 33 triangles. The texture's top half is plain
 *  skin, its bottom half draws the fingers. hb breadth, hl length, wr wrist radius, s which side (the palm faces the body), curl in radians. */
function handOf(hb, hl, wr, s, curl) {
  const ky = -hl * 0.45, c = Math.cos(curl), sn = Math.sin(curl) * -s, dims = [[0, 0], [hb * 0.07, hb * 0.4], [hb * 0.15, hb * 0.5], [Math.min(wr * 0.55, hb * 0.16), Math.min(wr * 0.8, hb * 0.4)], [0, 0]]; // [half thickness, half breadth] at each ring
  const g = loft([[-hl * 1.03, 0.01], [-hl, 1], [ky, 1], [0, 1], [hl * 0.06, 0.01]], 4, (j, x, y, z) => { // from the fingertips up to the wrist
    const [t, b] = dims[j], px = (x - z) * t, pz = (x + z) * b, dy = y - ky; // the loft's diamond turned into a box
    return j > 1 ? [px, y, pz] : [px * c - dy * sn, ky + px * sn + dy * c, pz]; // past the knuckles, turned about the knuckle line
  });
  const uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) { const k = Math.round(uv.getX(i) * 4), r = Math.round(uv.getY(i) * 4); uv.setXY(i, [0.02, 0.02, 0.98, 0.98, 0.02][k], [0.02, 0.02, 0.5, 0.98, 0.98][r]); }
  g.computeVertexNormals();
  const thumb = pin(place(loft([[-hl * 0.08, 0.01], [-hl * 0.02, hb * 0.17], [hl * 0.24, hb * 0.15, hb * 0.19], [hl * 0.36, 0.01]], 3), -s * hb * 0.06, -hl * 0.14, hb * 0.34, 0, 2.45), 0.5, 0.1);
  return [g, thumb];
}
/** Mark the vertices of a tube that sit on its joint ring: they stay with the bone above while the rest turns (see CHARACTERS.md). */
const ringOf = (g, on) => { const p = g.attributes.position, f = new Uint8Array(p.count); for (let i = 0; i < p.count; i++) f[i] = on(p.getX(i), p.getY(i), p.getZ(i)) ? 1 : 0; return f; };
/** An arm the way Ocarina skins one: two tubes that share the ring at the joint, tilted half way round the bend, so the
 *  elbow has no gap and needs no caps. up: rings above the joint (y from -l1 to 0), lo: rings below it (y from -l2 to 0), jr: radius at the joint. */
function bent(up, lo, jr, n, l1, bend) {
  const c = Math.cos(bend), s = Math.sin(bend), t = Math.tan(bend / 2), joint = (x, y, z) => [x, -l1 + z * t, z], low = (x, y, z) => [x, y * c + z * s - l1, -y * s + z * c];
  const lower = loft([...lo, [0, jr]], n, (j, x, y, z) => (j === lo.length ? joint(x, y, z) : low(x, y, z))), fixed = ringOf(lower, (x, y, z) => Math.abs(y - (-l1 + z * t)) < 1e-6 && Math.hypot(x, z) < jr * 1.01);
  return [loft([[0, jr], ...up], n, (j, x, y, z) => (j ? [x, y, z] : joint(x, y, z))), lower, fixed];
}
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
  o.userData.double = true; // a shell is open underneath: drawn from both sides
  return o;
}
const spike = (r, len, n = 4) => open(cyl(0.004, r, len, n, 1, 1).translate(0, len / 2, 0));

const S = { body: 0, legs: 1, skin: 2, face: 3, hair: 4, feet: 5, hands: 6 }; // slot numbers shared by every figure

/** Hair and headgear on a head centred on the origin. Returns geometries for the hair slot. */
function hairFor(style, hw, hs, hd, chin, lite, len = 1) {
  const sk = () => skull(hw, hs, hd, chin, 8, lite), out = [];
  if (!style) return out;
  const cap = (keep, grow = 1.07) => out.push(shell(sk(), keep, grow));
  const bangs = () => out.push(place(ball(hw * 0.47, hs * 0.14, hd * 0.2, 5, 2), 0, hs * 0.31, hd * 0.36, 0, 0.35)); // a fringe over the brow
  if (style === 'cap') { cap((x, y) => y > 0.22, 1.1); out.push(place(ball(hw * 0.4, hs * 0.04, hd * 0.34, 6, 2), 0, hs * 0.2, hd * 0.52, 0, 0.12)); }
  else if (style === 'tuft') { cap((x, y, z) => y > 0.5 || (z < -0.25 && y > -0.35)); for (const [x, z, rx] of [[0, 0.3, 0.9], [-0.2, 0.2, 0.6], [0.2, 0.15, 0.5], [0, -0.1, -0.4]]) out.push(place(spike(hs * 0.13, hs * 0.34 * len), x * hw, hs * 0.4, z * hd, -x * 1.6, rx)); }
  else if (style === 'spikes') { cap((x, y, z) => y > 0.45 || (z < -0.2 && y > -0.3)); for (const [x, y, rz, rx] of [[0, 0.45, 0, -0.5], [-0.3, 0.3, 0.7, -0.9], [0.3, 0.3, -0.7, -0.9], [0, 0.1, 0, -1.4], [-0.25, -0.05, 0.5, -1.6], [0.25, -0.05, -0.5, -1.6]]) out.push(place(spike(hs * 0.16, hs * 0.42 * len), x * hw, y * hs, -hd * 0.3, rz, rx)); }
  else if (style === 'short') { cap((x, y, z) => y > 0.3 || (z < 0.15 && y > -0.2 - 0.25 * (len - 1)), 1.08); bangs(); }
  else if (style === 'long' || style === 'bun') {
    cap((x, y, z) => y > 0.4 || (z < -0.15 && y > -0.4) || (Math.abs(x) > 0.75 && y > -0.1 && z < 0.15), 1.09); bangs();
    for (const s of [-1, 1]) { const ll = style === 'bun' ? 0.12 : 0.3 + 0.4 * len; out.push(place(loft([[-hs * (ll + 0.06), 0.01], [-hs * ll, hw * 0.05, hd * 0.12], [-hs * 0.15, hw * 0.09, hd * 0.3], [hs * 0.25, hw * 0.08, hd * 0.3], [hs * 0.33, 0.01]], 4), s * hw * 0.5, 0, -hd * 0.08)); } // locks beside the face
    if (style === 'long') out.push(loft([[-hs * (0.5 + 0.85 * len), 0.01, 0.01, -hd * 0.55], [-hs * (0.4 + 0.85 * len), hw * 0.34, hd * 0.14, -hd * 0.55], [-hs * (0.2 + 0.4 * len), hw * 0.6, hd * 0.28, -hd * 0.45], [-hs * 0.05, hw * 0.64, hd * 0.42, -hd * 0.28], [hs * 0.36, hw * 0.45, hd * 0.34, -hd * 0.22], [hs * 0.5, 0.01, 0.01, -hd * 0.2]], 6));
    else out.push(place(ball(hs * 0.2 * len, hs * 0.2 * len, hs * 0.2 * len, 6, 3), 0, hs * 0.48, -hd * 0.25));
  } else if (style === 'hood') { cap((x, y, z) => y > 0.15 || z < 0.3, 1.13); out.push(place(spike(hs * 0.22, hs * 0.5, 5), 0, hs * 0.38, -hd * 0.25, 0, -0.9)); }
  else if (style === 'helmet') { cap((x, y, z) => y > 0.12 || z < 0.25, 1.12); out.push(place(ball(hs * 0.04, hs * 0.28, hs * 0.36, 5, 3), 0, hs * 0.62, -hd * 0.1)); }
  return out;
}

/** Hats, each a few closed lumps on a head centred on the origin: 20 to 60 triangles. */
export const HATS = [['none', 'None'], ['beret', 'Beret'], ['peaked', 'Peaked cap'], ['hardhat', 'Hard hat'], ['steel', 'Steel helmet'], ['fur', 'Fur hat'], ['forage', 'Side cap']];
function hatFor(style, hw, hs, hd) {
  const L = (rings, n = 8) => loft(rings.map(([y, a, b, z = 0]) => (a == null ? [y * hs, 0.01, 0.01, z * hd] : [y * hs, a * hw, (b ?? a) * hd, z * hd])), n); // rings as fractions of the head: height, half width, half depth, forward
  if (style === 'beret') return [L([[0.25], [0.26, 0.54, 0.56], [0.36, 0.57, 0.59], [0.43, 0.68, 0.66, -0.03], [0.5, 0.5, 0.5, -0.03], [0.53, null, null, -0.03]]).translate(hw * 0.07, 0, 0)];
  if (style === 'peaked') return [L([[0.25], [0.26, 0.54, 0.56], [0.38, 0.56, 0.58], [0.47, 0.72, 0.72, 0.05], [0.53, 0.62, 0.6, 0.02], [0.54]]), place(ball(hw * 0.44, hs * 0.02, hd * 0.3, 6, 2), 0, hs * 0.29, hd * 0.62, 0, 0.22)];
  if (style === 'hardhat') return [L([[0.2], [0.21, 0.58, 0.6], [0.36, 0.56, 0.58], [0.5, 0.4, 0.42], [0.58, 0.18, 0.2], [0.6]]), L([[0.19], [0.2, 0.7, 0.8, 0.07], [0.23, 0.58, 0.6], [0.24]]), L([[0.45], [0.5, 0.06, 0.44], [0.62, 0.05, 0.3], [0.63]], 4)];
  if (style === 'steel') return [L([[0.1], [0.11, 0.68, 0.72], [0.16, 0.6, 0.63], [0.4, 0.52, 0.54], [0.56, 0.26, 0.27], [0.6]])];
  if (style === 'fur') return [L([[0.2], [0.21, 0.6, 0.62], [0.5, 0.62, 0.64], [0.56, 0.5, 0.5], [0.57]]), ...[-1, 1].map((s) => place(ball(hw * 0.1, hs * 0.2, hd * 0.26, 4, 3), s * hw * 0.58, hs * 0.1, -hd * 0.05))];
  if (style === 'forage') return [L([[0.28], [0.29, 0.52, 0.58], [0.44, 0.42, 0.54], [0.55, 0.04, 0.4], [0.56]]).translate(hw * 0.04, 0, 0)];
  return [];
}
/** Things carried in one hand, built round the origin (the middle of the palm) for a figure H tall: [light part?, geometry]. 12 to 40 triangles. */
export const HELD = [['none', 'Nothing'], ['baton', 'Baton'], ['torch', 'Torch'], ['radio', 'Radio'], ['clipboard', 'Clipboard'], ['wrench', 'Wrench'], ['case', 'Case'], ['mug', 'Mug']];
function heldFor(style, H) {
  const u = H / 1.75, b = (w, h, d, x, y, z, rx = 0) => at(box(w * u, h * u, d * u), x * u, y * u, z * u, 0, rx), c = (r0, r1, h, x, y, z, rx = 0) => at(cyl(r0 * u, r1 * u, h * u, 5, 1, 1), x * u, y * u, z * u, 0, rx);
  if (style === 'baton') return [[0, c(0.02, 0.024, 0.5, 0, -0.14, 0.11, 0.65)], [1, c(0.027, 0.027, 0.04, 0, 0.03, -0.02, 0.65)]];
  if (style === 'torch') return [[0, c(0.024, 0.024, 0.2, 0, 0, 0.04, 1.45)], [1, c(0.04, 0.03, 0.06, 0, 0.015, 0.16, 1.45)]];
  if (style === 'radio') return [[0, b(0.07, 0.17, 0.045, 0, 0.03, 0.02)], [1, c(0.006, 0.006, 0.16, 0.02, 0.19, 0.02)]];
  if (style === 'clipboard') return [[0, b(0.24, 0.32, 0.015, 0, -0.1, 0.035, -0.25)], [1, b(0.2, 0.26, 0.006, 0, -0.1, 0.047, -0.25)]];
  if (style === 'wrench') return [[0, b(0.035, 0.34, 0.016, 0, -0.1, 0.03, 0.5)], [1, b(0.08, 0.07, 0.02, 0, -0.26, 0.12, 0.5)]];
  if (style === 'case') return [[0, b(0.09, 0.3, 0.42, 0, -0.2, 0)], [1, b(0.02, 0.05, 0.12, 0, -0.03, 0)]];
  if (style === 'mug') return [[1, c(0.04, 0.035, 0.09, 0, 0.03, 0.05)], [0, b(0.012, 0.05, 0.03, 0, 0.03, 0.1)]];
  return [];
}

/** Nose, ears and facial hair as real geometry on a head centred on (0, hc, hz). big: Mario-style heads carry bigger lumps. */
function features(parts, head, f, { hw, hs, hd, hc, hz = 0 }, big) {
  const put = (slot, g, x, y, z) => parts.push({ ...head, slot, geometry: at(g, x, hc + y, hz + z) }), k = big ? 1 : 0.72;
  if (f.nose === 'ball') put(S.face, pin(ball(hs * 0.13 * k, hs * 0.11 * k, hs * 0.14 * k, 6, 3)), 0, -hs * (big ? 0.13 : 0.07), hd * 0.52); // a real lump, as big as an eye
  else if (f.nose === 'wedge') put(S.face, pin(place(spike(hs * 0.075, hs * 0.13, 3), 0, 0, 0, 0, 1.75)), 0, -hs * 0.05, hd * 0.47); // a small pyramid, not a carrot
  else if (f.nose === 'real') { // three triangles that carry on the face's own picture, so the painted ridge, nostrils and shadow land on a real nose
    const B = [0, -hs * 0.02, hd * 0.485], T = [0, -hs * 0.18, hd * 0.5 + hs * 0.06], L = [-hw * 0.15, -hs * 0.215, hd * 0.45], Rr = [hw * 0.15, -hs * 0.215, hd * 0.45], P = [B, L, T, B, T, Rr, L, Rr, T].flat(), g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute([B, L, T, B, T, Rr, L, Rr, T].flatMap((q) => [q[0] / hw + 0.5, q[1] / hs + 0.5]), 2)); g.computeVertexNormals(); const N = g.attributes.normal; for (let i = 0; i < 9; i++) { const x = N.getX(i) * 0.2, y = N.getY(i) * 0.2, z = N.getZ(i) * 0.2 + 0.8, l = Math.hypot(x, y, z); N.setXYZ(i, x / l, y / l, z / l); } /* lit nearly like the face it sits on */ put(S.face, g, 0, 0, 0); }
  else if (f.nose === 'long') put(S.face, pin(place(spike(hs * 0.075, hs * 0.42, 4), 0, 0, 0, 0, 1.75)), 0, -hs * 0.05, hd * 0.48);
  for (const s of [-1, 1]) {
    if (f.ears === 'round') put(S.face, pin(big ? ball(hs * 0.05, hs * 0.11, hs * 0.09, 5, 3) : ball(hs * 0.035, hs * 0.1, hs * 0.07, 4, 2)), s * hw * (big ? 0.5 : 0.47), -hs * 0.07, -hd * 0.03);
    else if (f.ears === 'point') put(S.face, pin(place(spike(hs * 0.07, hs * 0.42, 3), 0, 0, 0, -s * 1.15, -0.5)), s * hw * 0.47, -hs * 0.06, -hd * 0.03);
  }
  const my = big ? -0.27 : -0.15; // just under the nose, above the mouth
  if (f.facial === 'moustache' || f.facial === 'beard' || f.facial === 'long') put(S.hair, ball(hw * 0.3, hs * 0.055, hd * 0.09, 5, 2), 0, hs * my, hd * 0.5);
  if (f.facial === 'goatee') put(S.hair, open(loft([[-hs * 0.74, 0.01, 0.01, hd * 0.36], [-hs * 0.52, hw * 0.13, hd * 0.08, hd * 0.4], [-hs * 0.38, hw * 0.1, hd * 0.05, hd * 0.45]], 4)), 0, 0, 0);
  if (f.facial === 'beard' || f.facial === 'long') { const l = f.facial === 'long' ? 0.8 : 0.08; put(S.hair, open(loft([[-hs * (0.6 + l), 0.01, 0.01, hd * 0.3], [-hs * 0.62, hw * 0.22, hd * 0.12, hd * 0.3], [-hs * 0.4, hw * 0.4, hd * 0.2, hd * 0.3], [-hs * 0.27, hw * 0.36, hd * 0.14, hd * 0.36]], 5)), 0, 0, 0); }
}

/** A two-piece limb hung from a joint: the upper piece leans out (lean) and forward (fwd), the lower piece bends forward at the elbow or knee (bend). */
const hang = (g, at2, lean, fwd, l1 = 0, bend = 0, turn = 0) => { if (l1) { g.rotateX(-bend); g.translate(0, -l1, 0); } if (turn) g.rotateY(turn); g.rotateZ(lean); g.rotateX(-fwd); g.translate(...at2); return g; };

/** What the shape sliders change: [key, label, min, max, step, neutral value]. Multipliers except belly, slouch, spread and elbow, which add. */
export const TWEAKS = [
  ['height', 'Height', 0.6, 1.5, 0.02, 1], ['head', 'Head size', 0.6, 1.8, 0.02, 1], ['build', 'Build', 0.6, 1.8, 0.02, 1], ['shoulders', 'Shoulders', 0.6, 1.6, 0.02, 1],
  ['belly', 'Belly', -1, 2.5, 0.05, 0], ['legs', 'Leg length', 0.5, 1.5, 0.02, 1], ['arms', 'Arm length', 0.6, 1.5, 0.02, 1], ['limbs', 'Limb thickness', 0.5, 2, 0.02, 1],
  ['hands', 'Hands', 0.5, 2, 0.02, 1], ['feet', 'Feet', 0.5, 2, 0.02, 1], ['hairLen', 'Hair length', 0.4, 1.8, 0.02, 1], ['slouch', 'Slouch', -1, 3, 0.05, 0], ['spread', 'Arms out', -0.5, 1.2, 0.02, 0], ['elbow', 'Elbow bend', -1, 1.5, 0.02, 0], ['stance', 'Stance', 0.5, 2.5, 0.02, 1],
];
export const HAIR = [['', 'None'], ['cap', 'Cap'], ['tuft', 'Tuft'], ['spikes', 'Spikes'], ['short', 'Short'], ['long', 'Long'], ['bun', 'Bun'], ['hood', 'Hood'], ['helmet', 'Helmet']];
const knob = (k) => (n, d = 1) => (k && Number.isFinite(k[n]) ? k[n] : d);

/** Where the elbow ends up for an arm hung with hang(): the point l1 below the shoulder, leaned and brought forward. */
const elbowAt = (sh, lean, fwd, l1) => { const v = new THREE.Vector3(0, -l1, 0).applyAxisAngle(new THREE.Vector3(0, 0, 1), lean).applyAxisAngle(new THREE.Vector3(1, 0, 0), -fwd); return [sh[0] + v.x, sh[1] + v.y, sh[2] + v.z]; };
const SD = (s) => (s > 0 ? 'R' : 'L'); // bone names: R is the +x side
/** A point or direction of an arm hung with hang(), given in the arm's own frame (see anim.js for the skeleton these feed). */
const hung = (v, sh, lean, fwd, turn = 0) => { const p = new THREE.Vector3(...v).applyAxisAngle(new THREE.Vector3(0, 1, 0), turn).applyAxisAngle(new THREE.Vector3(0, 0, 1), lean).applyAxisAngle(new THREE.Vector3(1, 0, 0), -fwd); return [sh[0] + p.x, sh[1] + p.y, sh[2] + p.z]; };
const armJoints = (rig, S, sh, lean, fwd, l1, l2, bend, turn = 0) => { rig.sh[S] = sh; rig.el[S] = hung([0, -l1, 0], sh, lean, fwd, turn); rig.wr[S] = hung([0, -l1 - l2 * Math.cos(bend), l2 * Math.sin(bend)], sh, lean, fwd, turn); rig.pole[S] = hung([0, 0, -1], [0, 0, 0], lean, fwd, turn); };
const ELBOW = { bend: -0.75, lag: Math.PI }, KNEE = { bend: 1.15, lag: -Math.PI / 2 }; // the forearm folds as the arm comes forward, the shin as the leg does

/** Mario 64 recipe: every limb its own rigid lump, 5-sided, closed where it shows, simply pushed into its neighbour.
 *  o: h height, head share of height, leg share, w body width, hair, nose, ears, arms { lean, bend, fwd }, stance, extras. k: slider values. */
function toon(o) {
  return Object.assign((seed, _shade, k) => {
    const t = knob(k), pick = (n, d) => (k && k[n] != null ? k[n] : d), fit = OUTFITS[k && k.outfit], pants = fit ? fit.toon.pants : o.pants, tall = t('height'), v = (i, a = 0.07) => 1 + (hash(i, 9, seed) - 0.5) * 2 * a; // taller keeps the head and the girth, so it is lankier
    const H = o.h * tall * v(1, 0.04), hs = Math.min(H * 0.8, (H / tall) * o.head * t('head') * v(2, 0.04)), hw = hs * (o.headW || 1.08), hd = hs * (o.headD || 0.98), L = Math.min(H - hs - 0.05, H * o.leg * t('legs')), T = H - hs * 0.92 - L, sw = o.w * t('build') * v(4), wide = t('shoulders'), parts = [];
    const neck = L + T, hc = H - hs / 2, head = { bone: 'head' }, chin = o.chin || 1, belly = Math.max(0, (o.belly || 0) + t('belly', 0)), hair = pick('hair', o.hair);
    parts.push({ slot: S.body, geometry: loft([[L * 0.72, 0.01], [L * 0.82, sw * 0.4, sw * 0.35], [L + T * 0.3, sw * (0.5 + belly * 0.06), sw * (0.45 + belly * 0.1), sw * (0.03 + belly * 0.08)], [L + T * 0.7, sw * 0.44 * wide, sw * 0.37], [L + T * 0.9, sw * 0.36 * wide, sw * 0.3], [L + T * 1.02, sw * 0.2, sw * 0.19], [L + T * 1.1, 0.01]], 8) });
    if (pants) parts.push({ slot: S.legs, geometry: loft([[L * 0.7, 0.01], [L * 0.8, sw * 0.43, sw * 0.38], [L + T * 0.28, sw * (0.53 + belly * 0.06), sw * (0.48 + belly * 0.1), sw * (0.03 + belly * 0.08)], [L + T * 0.42, sw * (0.51 + belly * 0.05), sw * (0.45 + belly * 0.09), sw * (0.02 + belly * 0.07)], [L + T * 0.44, 0.01]], 8) });
    if (o.eye != null) { const [skin, eyes, mouth] = faceParts(hw, hs, hd, chin, false); parts.push({ ...head, slot: S.face, geometry: at(skin, 0, hc, 0) }, { ...head, slot: o.eye + 1, geometry: at(mouth, 0, hc, 0) }); for (const e of eyes) parts.push({ ...head, slot: o.eye, geometry: at(e, 0, hc, 0) }); }
    else parts.push({ ...head, slot: S.face, geometry: at(faceUV(skull(hw, hs, hd, chin), hw, hs), 0, hc, 0) });
    features(parts, head, { nose: pick('nose', o.nose === false ? 'none' : 'ball'), ears: pick('ears', o.ears === false ? 'none' : 'round'), facial: pick('facial', o.facial || 'none') }, { hw, hs, hd, hc }, true);
    for (const g of hairFor(hair, hw, hs, hd, chin, false, t('hairLen'))) parts.push({ ...head, slot: S.hair, geometry: at(g, 0, hc, 0) });
    const A = { lean: 0.5, bend: 0.75, fwd: 0.15, ...o.arms }, th = ((o.thick || 1) * t('limbs')) / tall, ar = H * 0.05 * th, al = (T * 0.8 + L * 0.1) * t('arms'), lr = H * 0.07 * th, fr = ((H * 0.07 * (o.thick || 1)) / tall) * t('feet'), fist = ((H * 0.09 * (o.fist || 1)) / tall) * t('hands'), st = (o.stance || 1.15) * t('stance'); // Mario's fist is a fifth of his height across, his shoe nearly a quarter long
    const lean = A.lean + t('spread', 0), bend = Math.max(0, A.bend + t('elbow', 0)), fh0 = Math.max(H * 0.085, lr * 1.1);
    const rig = { H, toon: true, hips: [0, L, 0], chest: [0, L + T * 0.45, 0], head: [0, neck, 0], blend: [L + T * 0.2, L + T * 0.65], sh: {}, el: {}, wr: {}, pole: {}, hip: {}, kn: {}, an: {}, grip: {}, carry: {}, thick: sw * 0.4, seatH: lr * 1.2, heelH: fh0 * 0.62, faceZ: hd * 0.5, handR: fist, foot: fr * 3, stride: 0.72, sole: [fr * 2.5, fr * 1.0], legR: lr, armR: ar,
      solids: [['chest', [0, L + T * 0.5, 0], [sw * (0.5 + belly * 0.06), T * 0.62, sw * (0.45 + belly * 0.1)]], ['head', [0, hc, 0], [hw * 0.52, hs * 0.52, hd * 0.52]]] };
    for (const s of [-1, 1]) {
      const sh = [s * Math.max(sw * (0.31 * wide + 0.04) - ar * 0.1, ar * 0.6), L + T * 0.8, 0], arm = { bone: 'arm' + SD(s) }, l1 = al * 0.5; armJoints(rig, SD(s), sh, s * lean, A.fwd, l1, l1, bend);
      parts.push({ ...arm, slot: S.body, geometry: hang(loft([[-l1 - ar * 0.5, 0.01], [-l1, ar * 0.95], [-l1 * 0.5, ar * 1.05], [0, ar * 1.3], [ar * 0.9, ar * 0.8], [ar * 1.3, 0.01]], 5), sh, s * lean, A.fwd) }); // upper arm: a round shoulder sunk into the body, a rounded end inside the forearm
      const fore = { bone: 'fore' + SD(s) }, hand = { bone: 'hand' + SD(s) };
      parts.push({ ...fore, slot: S.body, geometry: hang(loft([[-l1, 0.01], [-l1 * 0.96, ar * 0.85], [0, ar * 1.0], [ar * 0.5, 0.01]], 5), sh, s * lean, A.fwd, l1, bend) });
      parts.push({ ...hand, slot: S.hands, geometry: hang(at(ball(fist, fist * 0.95, fist * 1.05, 6, 4), 0, -l1 - fist * 0.6, 0), sh, s * lean, A.fwd, l1, bend) });
      parts.push({ ...hand, slot: S.hands, geometry: hang(loft([[-l1 * 1.02, 0.01], [-l1 * 1.0, ar * 1.45], [-l1 * 0.72, ar * 1.3], [-l1 * 0.7, 0.01]], 6), sh, s * lean, A.fwd, l1, bend) }); // glove cuff
      const lx = s * sw * 0.26 * st, leg = { bone: 'thigh' + SD(s) }, fh = fh0; rig.hip[SD(s)] = [lx, L, 0]; rig.kn[SD(s)] = rig.an[SD(s)] = [lx, fh * 0.62, 0];
      parts.push({ ...leg, slot: S.legs, geometry: at(loft([[-L + fh, 0.01], [-L + fh * 1.05, lr * 0.85], [-L * 0.3, lr], [0.02, lr * 1.1], [0.05, 0.01]], 5), lx, L, 0) }); // leg: closed at both ends
      parts.push({ bone: 'foot' + SD(s), slot: S.feet, geometry: at(loft([[-fh * 0.62, 0.01], [-fh * 0.6, fr * 1.25, fr * 1.65], [-fh * 0.1, fr * 1.4, fr * 1.8], [fh * 0.55, fr * 1.1, fr * 1.25, -fr * 0.4], [fh * 0.95, 0.01, 0.01, -fr * 0.5]], 6).rotateY(s * 0.3), lx, fh * 0.62, fr * 0.75) });
    }
    if (o.extras) o.extras(parts, { H, hs, hw, hd, hc, L, T, sw, neck, ar, al, head, fist, rig }, seed);
    parts.rig = rig; return parts;
  }, { o });
}

/** Slider values applied to an Ocarina figure's measurements. Taller keeps the head and girth (lankier); a bigger head pushes the shoulders, hips and knees down. */
function reshape(o0, k) {
  const o = { ...o0, ...(OUTFITS[k && k.outfit] || {}).folk }, pick = (n, d) => (k && k[n] != null ? k[n] : d), t = knob(k), tall = t('height'), g = t('build') / tall, lim = (t('limbs') * Math.sqrt(t('build'))) / tall, sc = (a, f) => a.map((x) => x * f);
  const neck0 = o.neck ?? 0.8, neck = 1 - Math.min(0.6, ((1 - neck0) * t('head')) / tall), f = neck / neck0, shoulderY = (o.shoulderY ?? 0.71) * f, hip0 = (o.hipY ?? 0.52) * f, hipY = Math.min(shoulderY - 0.09, hip0 * t('legs'));
  const thigh = (o.thigh ?? 0.065) * lim;
  return { ...o, h: o.h * tall, neck, shoulderY, hipY, kneeY: (o.kneeY ?? 0.29) * f * (hipY / hip0), shoulderX: ((o.shoulderX ?? 0.085) * t('shoulders') * Math.sqrt(t('build'))) / tall,
    chest: sc(o.chest || [0.15, 0.14], g), waist: sc(o.waist || [0.11, 0.1], g), hips: sc(o.hips || [0.16, 0.13], g), hem: sc(o.hem || [0.25, 0.26], g), skirt: o.skirt != null ? o.skirt * f : null,
    headW: ((o.headW ?? 0.155) * t('head')) / tall, headD: ((o.headD ?? 0.175) * t('head')) / tall, arm: sc(o.arm || [0.05, 0.042], lim), armLen: sc(o.armLen || [0.17, 0.13], t('arms') * f), hand: sc(o.hand || [0.055, 0.075], t('hands') / tall),
    thigh, knee: (o.knee ?? (o.thigh ?? 0.065) * 0.8) * lim, shin: (o.shin ?? 0.05) * lim, legX: ((o.legX ?? 0.045) * t('stance') * Math.sqrt(t('build'))) / tall, foot: sc(o.foot || [0.16, 0.05], t('feet') / tall),
    belly: Math.max(0, (o.belly || 0) + t('belly', 0)), slouch: Math.min(3, (o.slouch || 0) + t('slouch', 0)), pose: [t('spread', 0), t('elbow', 0)], hair: pick('hair', o.hair), hairLen: t('hairLen'), nose: pick('nose', o.real ? 'real' : 'wedge'), ears: pick('ears', o.ears === 'point' ? 'point' : 'round'), facial: pick('facial', o.facial || (o.beard ? 'long' : 'none')) };
}

/** Ocarina recipe: one skin of few-sided tubes that share a ring at each joint. Sizes are fractions of the height, taken bone by
 *  bone from the game's townsfolk, and triangle budgets limb by limb (see CHARACTERS.md): head about 70, trunk 60, hips 36,
 *  each arm tube 16 to 20 with 4 sides, hand 26, each leg tube 16 to 20, shoe 25.
 *  neck, shoulderY, shoulderX, hipY, kneeY (heights and half-width), chest / waist / hips [width, depth], headW, headD,
 *  arm [upper, fore thickness], armLen [upper, fore], hand [breadth, length], thigh, knee, shin (thickness), legX, foot [length, width],
 *  skirt (height of the hem) with hem [width, depth], plus slouch, belly, bust, hair, ears, beard, arms { lean, bend, fwd } (armR / armL per side), extras. */
function folk(o0) {
  return Object.assign((seed, _shade, k) => {
    const o = reshape(o0, k), v = (i, a = 0.04) => 1 + (hash(i, 9, seed) - 0.5) * 2 * a, H = o.h * v(1, 0.03), F = (x) => x * H, parts = [];
    const hat = o.hatSlot != null ? (k && k.hat != null ? k.hat : o.hat) || 'none' : 'none', held = o.heldSlot != null ? (k && k.held != null ? k.held : o.held) || 'none' : 'none'; // the hat and the thing in the hand are picked on their own, as the head's features are
    if (hat !== 'none' && o.hair && o.hair !== 'short') o.hair = 'short'; // long hair, a bun or spikes would come through a hat
    const neckY = F(o.neck), shY = F(o.shoulderY), shX = F(o.shoulderX) * v(4), ankY = F(0.07), kneeY = Math.max(F(o.kneeY), ankY + F(0.04)), hipY = Math.max(F(o.hipY), kneeY + F(0.05)); // however short the legs, knee stays above ankle and hip above knee
    const [cw, cd] = o.chest.map(F), [ww, wd] = o.waist.map(F), [pw, pd] = o.hips.map(F);
    const hs = H - neckY + F(0.01), hw = F(o.headW), hd = F(o.headD), sl = o.slouch, belly = o.belly * F(0.05), bust = (o.bust || 0) * F(0.02), chin = o.chin || 0.72;
    const T = shY - hipY, y = (f) => hipY + T * f, lz = (yy) => { const f = Math.max(0, (yy - hipY) / T); return sl * F(0.07) * f * f; }, sz = lz(shY), hz = sz + sl * F(0.05) + F(0.012), hc = neckY + hs * 0.5 - F(0.012) - sl * F(0.012);
    const head = { bone: 'head', blend: [neckY - F(0.06), neckY - F(0.005)] }, ua0 = F(o.arm[0]) / 2; // hair and beard that hang below the neck stay with the chest when the head turns
    const rig = { H, real: !!o.real, hips: [0, hipY, 0], chest: [0, y(0.45), lz(y(0.45))], head: [0, neckY, hz], blend: [y(0.28), y(0.62)], sh: {}, el: {}, wr: {}, pole: {}, hip: {}, kn: {}, an: {}, grip: {}, carry: {}, thick: cd / 2, seatH: F(o.thigh) * 0.55 + F(0.02), heelH: F(o.shin) / 2, faceZ: hz + hd * 0.5, handR: F(o.hand[0]) * 0.5, foot: F(o.foot[0]), sole: [F(o.foot[0]) * 0.72, F(o.foot[0]) * 0.28], legR: F(o.shin) / 2, thighR: F(o.thigh) / 2, armR: F(o.arm[1]) / 2, propLow: {},
      solids: [['chest', [0, (hipY + shY) / 2, lz(y(0.5)) + belly * 0.4], [Math.max(cw, ww, pw) / 2, (shY - hipY) * 0.62, Math.max(cd, wd, pd) / 2 + bust + belly * 0.5]], ['head', [0, hc, hz], [hw * 0.55, hs * 0.55, hd * 0.55]]] };
    // trunk: hips, waist, ribcage, shoulders, as deep as it is wide; 6 sides
    parts.push({ slot: S.body, geometry: loft([[hipY - F(0.03), 0.01, 0.01, 0], [hipY, pw / 2, pd / 2, 0], [y(0.38), ww / 2 + belly * 0.4, wd / 2 + belly * 0.5, lz(y(0.38)) + belly * 0.7], [y(0.74), Math.max(cw / 2, shX + ua0 * 0.2), cd / 2 + bust, lz(y(0.74)) + cd * 0.06 + bust], [y(0.94), shX + ua0 * 0.75, Math.max(cd * 0.38, ua0 * 1.2), sz], [y(1) + ua0 * 0.55, shX * 0.6 + F(0.01), Math.max(cd * 0.3, ua0), sz], [y(1) + ua0 * 0.55 + F(0.03), F(0.042), F(0.042), sz], [y(1) + ua0 * 0.55 + F(0.045), 0.01, 0.01, sz]], 6) }); // the shoulder ring reaches over both arm joints, so the arms grow out of the trunk
    parts.push({ slot: S.skin, geometry: loft([[shY + ua0 * 0.3, 0.01, 0.01, sz], [shY + ua0 * 0.4, F(0.033), F(0.036), sz], [neckY + F(0.035), F(0.03), F(0.033), hz - F(0.01)], [neckY + F(0.05), 0.01, 0.01, hz - F(0.01)]], 5) }); // neck, closed at both ends
    parts.push({ slot: 7, geometry: open(loft([[shY + ua0 * 0.5, F(0.06), F(0.058), sz + F(0.004)], [shY + ua0 * 0.55 + F(0.04), F(0.04), F(0.045), sz]], 5)) }); // collar
    if (o.belt) parts.push({ slot: 7, geometry: open(loft([[y(0.33), ww * 0.58 + belly * 0.4, wd * 0.59 + belly * 0.5, lz(y(0.38)) + belly * 0.7], [y(0.43), ww * 0.58 + belly * 0.4, wd * 0.59 + belly * 0.5, lz(y(0.38)) + belly * 0.7]], 6)) }); // belt: its own ring of 12 triangles, not paint
    if (o.fit != null) { // a buckle and buttons are their own small pieces with their own texture (left half the buckle, right half a button), as on the originals
      const trunk = parts[parts.length - (o.belt ? 4 : 3)].geometry, card = (w, h, yy, z, u0) => { const g = new THREE.PlaneGeometry(w, h).toNonIndexed(), uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setX(i, u0 + uv.getX(i) * 0.5); return at(g, 0, yy, z); };
      if (o.belt) parts.push({ slot: o.fit, double: true, geometry: card(F(0.062), F(0.05), y(0.38), (frontZ(parts[parts.length - 1].geometry, y(0.38)) ?? 0) + F(0.004), 0) });
      for (let i = 0; i < (o.buttons || 0); i++) { const yy = y(0.5 + (0.36 * i) / Math.max(1, o.buttons - 1)), z = frontZ(trunk, yy); if (z != null) parts.push({ slot: o.fit, double: true, geometry: card(F(0.03), F(0.03), yy, z + F(0.004), 0.5) }); }
    }
    if (o.skirt != null) { const hem = F(o.skirt), [hx, hdp] = o.hem.map(F); rig.skirt = { y: hem, top: [pw * 0.55, pd * 0.57], hem: [hx / 2, hdp / 2] }; parts.push({ slot: S.legs, bone: 'skirt', blend: [hipY, hem + (hipY - hem) * 0.6], double: true, geometry: loft([[hem, hx / 2, hdp / 2, -F(0.01), 0, 0.07], [hem + (hipY - hem) * 0.45, hx * 0.43, hdp * 0.43, 0, 0, 0.05], [hipY, pw * 0.55, pd * 0.57, 0, 0, 0.015], [y(0.36), ww * 0.53 + belly * 0.4, wd * 0.54 + belly * 0.5, lz(y(0.36)) + belly * 0.7], [y(0.4), 0.01, 0.01, lz(y(0.4))]], 8) }); }
    else parts.push({ slot: S.legs, geometry: loft([[hipY - F(0.062), 0.01], [hipY - F(0.055), Math.max(pw * 0.5, F(o.legX) + F(o.thigh) * 0.74), Math.max(pd * 0.5, F(o.thigh) * 0.76)], [hipY - F(0.01), Math.max(pw * 0.5, F(o.legX) + F(o.thigh) * 0.74), Math.max(pd * 0.5, F(o.thigh) * 0.76)], [y(0.1), pw * 0.53 + belly * 0.14, pd * 0.54 + belly * 0.2, belly * 0.2], [y(0.3), ww * 0.54 + belly * 0.4, wd * 0.56 + belly * 0.5, belly * 0.7], [y(0.33), 0.01, 0.01, belly * 0.7]], 6) });
    if (o.eye != null) { const [skin, eyes, mouth] = faceParts(hw, hs, hd, chin, true); parts.push({ ...head, slot: S.face, geometry: at(skin, 0, hc, hz) }, { ...head, slot: o.eye + 1, geometry: at(mouth, 0, hc, hz) }); for (const e of eyes) parts.push({ ...head, slot: o.eye, geometry: at(e, 0, hc, hz) }); }
    else parts.push({ ...head, slot: S.face, geometry: at(faceUV(skull(hw, hs, hd, chin, 8, true), hw, hs), 0, hc, hz) });
    features(parts, head, o, { hw, hs, hd, hc, hz }, false);
    for (const q of hairFor(o.hair, hw, hs, hd, chin, true, o.hairLen)) parts.push({ ...head, slot: S.hair, geometry: at(q, 0, hc, hz) });
    const [uaT, faT] = o.arm.map(F), ua = uaT / 2, fa = faT / 2, [l1, l2] = o.armLen.map(F), [hb, hl] = o.hand.map(F);
    const thR = F(o.thigh) / 2, knR = F(o.knee) / 2, shR = F(o.shin) / 2, [fl, fw] = o.foot.map(F), fh = F(0.032), arms = [];
    for (const s of [-1, 1]) {
      const A = { lean: 0.14, bend: 0.3, fwd: sl * 0.2, ...o.arms, ...(s > 0 ? o.armR : o.armL) }, lean = A.lean + o.pose[0], bend = Math.min(2.1, Math.max(0, A.bend + o.pose[1])); // past about 120 degrees the shared elbow ring would fold through itself
      const sh = [s * shX, shY - ua * 0.45, sz], arm = { bone: 'arm' + SD(s) }, hg = (g, lower) => hang(g, sh, s * lean, A.fwd, lower ? l1 : 0, bend, -s * (A.turn || 0)); // turn: the whole arm twisted about its own length, so a bent forearm crosses the body
      arms[s] = { ...arm, hg, l1, l2 }; armJoints(rig, SD(s), sh, s * lean, A.fwd, l1, l2, bend, -s * (A.turn || 0));
      // arm: two 4-sided tubes sharing the elbow ring; shoulder closed, wrist open under the cuff
      const [upper, fore, ring] = bent([[-l1 * 0.2, ua * (o.puff ? 1.6 : 1.2)], [ua * 0.3, ua * 1.0], [ua * 0.9, 0.01]], [[-l2 * 1.03, 0.01], [-l2, fa * 0.7], [-l2 * 0.4, fa * 1.12]], (ua + fa) * 0.47, 4, l1, bend); // closed at the wrist too, inside the hand
      parts.push({ ...arm, slot: S.body, double: true, geometry: hg(upper) }); // open at the elbow: drawn from both sides, so an arm folded right up never shows an inside
      const low = { bone: 'fore' + SD(s) }, hand = { bone: 'hand' + SD(s) };
      parts.push({ ...low, fixed: ring, slot: o.sleeves === false ? S.skin : S.body, double: true, geometry: hg(fore) }); // drawn from both sides, as the upper arm is: a tightly folded elbow shows no inside
      parts.push({ ...low, slot: 7, geometry: hg(open(loft([[-l2 * 1.02, fa * 0.84], [-l2 * 0.84, fa * 0.93]], 4)), true) }); // cuff
      const [palm, thumb] = handOf(hb, hl, fa, s, (s > 0 ? o.curlR : o.curlL) ?? o.curl ?? 0.5);
      parts.push({ ...hand, slot: S.hands, geometry: hg(at(palm, 0, -l2, 0), true) }, { ...hand, slot: S.hands, geometry: hg(at(thumb, 0, -l2, 0), true) });
      rig.grip[SD(s)] = hung([0, -l1 - (l2 + hl * 0.42) * Math.cos(bend), (l2 + hl * 0.42) * Math.sin(bend)], sh, s * lean, A.fwd, -s * (A.turn || 0)); // the middle of the palm: where a held thing sits
      const stride = o.skirt != null ? Math.min(1, Math.atan2(F(o.hem[1]) * 0.36 - F(o.shin), Math.max(0.01, hipY - Math.max(F(o.skirt), ankY))) / 0.5) : 1; // under a skirt the legs take steps short enough to stay inside the hem
      const lx = s * (o.skirt != null ? Math.min(F(o.legX), F(o.hem[0]) * 0.3 - F(o.shin) * 0.5) : F(o.legX)), leg = { bone: 'thigh' + SD(s) }, kn = kneeY - hipY, an = ankY - hipY; rig.hip[SD(s)] = [lx, hipY, 0]; rig.kn[SD(s)] = [lx, kneeY, 0]; rig.an[SD(s)] = [lx, ankY, 0]; rig.stride = stride;
      parts.push({ ...leg, slot: o.skirt != null ? S.skin : S.legs, geometry: at(loft([[kn - knR * 0.7, 0.01], [kn, knR], [kn * 0.45, thR], [-F(0.02), thR * 1.1], [F(0.01), 0.01]], 4), lx, hipY, 0) }); // thigh, down to the shared knee ring and closed below it: the cap is the kneecap when the leg folds
      const shinG = loft([[an - F(0.012), 0.01], [an, shR * 0.72], [kn - (kn - an) * 0.35, shR * 1.15, shR * 1.2, -shR * 0.25], [kn, knR], [kn + knR * 0.6, 0.01]], 4), calf = { bone: 'shin' + SD(s) };
      parts.push({ ...calf, fixed: ringOf(shinG, (x, yy) => yy > kn - 1e-5), slot: o.skirt != null || o.socks ? S.skin : S.legs, geometry: at(shinG, lx, hipY, 0) }); // shin with a calf
      parts.push({ ...calf, slot: 7, geometry: at(open(loft([[an - F(0.005), shR * 0.97], [an + F(0.035), shR * 0.9]], 4)), lx, hipY, 0) }); // boot top
      parts.push({ bone: 'foot' + SD(s), slot: S.feet, geometry: at(loft([[0, 0.01, 0.01, fl * 0.22], [0.004, fw * 0.5, fl * 0.5, fl * 0.22], [fh * 1.1, fw * 0.46, fl * 0.42, fl * 0.16], [ankY * 1.05, shR * 0.85, shR * 0.9, 0], [ankY * 1.12, 0.01, 0.01, 0]], 5).rotateY(s * 0.2), lx, 0, 0) }); // shoe: a 5-sided wedge, blunt toe
    }
    if (o.extras) o.extras(parts, { H, F, hs, hw, hd, hc, hz, sz, shX, shY, hipY, neckY, head, arms, cw, cd, pw, pd, y, rig }, seed);
    for (const g of hatFor(hat, hw, hs, hd)) parts.push({ ...head, slot: o.hatSlot, geometry: at(g, 0, hc, hz) });
    if (held !== 'none') { rig.carry.R = true; for (const [light, g] of heldFor(held, H)) parts.push({ bone: 'propR', slot: o.heldSlot + (light ? 1 : 0), geometry: g.translate(...rig.grip.R) }); }
    parts.rig = rig; return parts;
  }, { o: o0 });
}

/** Outfits: what the recipe builds (skirt or trousers, sleeves) and what the body, legs, shoes and trim are painted with.
 *  c: [main, second, trim] colours. */
export const OUTFITS = {
  work: { label: 'Work clothes', c: [[0.95, 0.8, 0.45], [0.86, 0.84, 0.8], [0.2, 0.32, 0.7]], folk: { skirt: null, sleeves: false, socks: true, puff: false }, toon: { pants: true } },
  tunic: { label: 'Tunic', c: [[0.25, 0.55, 0.25], [0.25, 0.55, 0.25], [0.5, 0.3, 0.12]], hem: 3, folk: { skirt: 0.36, hem: [0.24, 0.2], sleeves: true, socks: false, puff: false, belt: true }, toon: { pants: true } },
  dress: { label: 'Dress', c: [[0.55, 0.25, 0.2], [0.2, 0.42, 0.36], [0.92, 0.88, 0.75]], hem: 2, folk: { skirt: 0.17, hem: [0.26, 0.27], sleeves: true, puff: true }, toon: { pants: false } },
  robe: { label: 'Robe', c: [[0.42, 0.3, 0.52], [0.42, 0.3, 0.52], [0.85, 0.75, 0.4]], hem: 2, folk: { skirt: 0.03, hem: [0.36, 0.34], sleeves: true, puff: false }, toon: { pants: false } },
  armour: { label: 'Armour', plain: true, c: [[0.62, 0.66, 0.72], [0.42, 0.45, 0.52], [0.85, 0.7, 0.2]], folk: { skirt: null, sleeves: true, socks: false, puff: false }, toon: { pants: true } },
  overalls: { label: 'Shirt and overalls', plain: true, c: [[0.85, 0.15, 0.1], [0.16, 0.18, 0.62], [1, 0.8, 0.1]], folk: { skirt: null, sleeves: true, socks: false, puff: false }, toon: { pants: true } },
  sailor: { label: 'Striped shirt and trousers', bars: true, c: [[0.95, 0.95, 0.9], [0.2, 0.25, 0.5], [0.2, 0.3, 0.65]], folk: { skirt: null, sleeves: true, socks: false, puff: false, belt: true }, toon: { pants: true } },
  rags: { label: 'Rags', c: [[0.4, 0.34, 0.26], [0.3, 0.26, 0.2], [0.2, 0.16, 0.12]], folk: { skirt: 0.36, hem: [0.2, 0.17], sleeves: false, puff: false }, toon: { pants: false } },
};
const own = [['-', "The character's own"]];
/** Things to swap on a figure: [key, label, choices]. */
export const FEATURES = [
  ['hair', 'Hair', [...own, ...HAIR]], ['facial', 'Facial hair', [...own, ['none', 'None'], ['moustache', 'Moustache'], ['goatee', 'Goatee'], ['beard', 'Beard and moustache'], ['long', 'Long beard']]],
  ['eyes', 'Eyes', [...own, [0, 'Cartoon'], [1, 'Storybook'], [2, 'Glare']]], ['mouth', 'Mouth', [...own, [0, 'Grin'], [1, 'Lips'], [2, 'Fangs']]],
  ['nose', 'Nose', [...own, ['none', 'None'], ['ball', 'Round'], ['wedge', 'Wedge'], ['long', 'Long']]], ['ears', 'Ears', [...own, ['none', 'None'], ['round', 'Round'], ['point', 'Pointed']]],
  ['outfit', 'Outfit', [...own, ...Object.entries(OUTFITS).map(([k, v]) => [k, v.label])]],
];
/** How far forward a shape reaches on its centre line at a height: where a buckle or a button sits. */
function frontZ(g, yy) {
  const P = g.attributes.position; let best = null;
  for (let i = 0; i < P.count; i += 3) { const a = [P.getX(i), P.getY(i), P.getZ(i)], b = [P.getX(i + 1), P.getY(i + 1), P.getZ(i + 1)], c = [P.getX(i + 2), P.getY(i + 2), P.getZ(i + 2)];
    const d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]); if (Math.abs(d) < 1e-12) continue;
    const u = ((0 - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (yy - a[1])) / d, v = ((b[0] - a[0]) * (yy - a[1]) - (0 - a[0]) * (b[1] - a[1])) / d; if (u < 0 || v < 0 || u + v > 1) continue;
    const z = a[2] + u * (b[2] - a[2]) + v * (c[2] - a[2]); if (best == null || z > best) best = z; }
  return best;
}
/** Colours to swap: [key, label]. */
export const COLOURS = [['skinColor', 'Skin'], ['hairColor', 'Hair'], ['eyeColor', 'Eyes'], ['mainColor', 'Outfit'], ['secondColor', 'Outfit, second'], ['trimColor', 'Trim']];
export const PALETTES = { skinColor: [[0.98, 0.78, 0.6], [0.93, 0.78, 0.5], [0.8, 0.58, 0.4], [0.55, 0.36, 0.24], [0.36, 0.24, 0.17], [0.7, 0.72, 0.62], [0.55, 0.75, 0.5]], hairColor: [[0.45, 0.25, 0.1], [0.2, 0.12, 0.06], [0.08, 0.07, 0.07], [0.85, 0.7, 0.3], [0.72, 0.28, 0.1], [0.88, 0.88, 0.85], [0.3, 0.4, 0.75], [0.8, 0.3, 0.55]], eyeColor: [[0.2, 0.35, 0.75], [0.3, 0.3, 0.2], [0.2, 0.5, 0.3], [0.35, 0.22, 0.12], [0.5, 0.2, 0.6]] };
/** A colour with its hue turned (h: turns, 0 to 1) and its lightness scaled. */
function turnHue([r, g, b], h, tone = 1) {
  const a = h * Math.PI * 2, cs = Math.cos(a), sn = Math.sin(a), q = (1 - cs) / 3, w = sn / Math.sqrt(3), m = [cs + q, q - w, q + w];
  return [r * m[0] + g * m[1] + b * m[2], r * m[2] + g * m[0] + b * m[1], r * m[1] + g * m[2] + b * m[0]].map((v) => Math.max(0, Math.min(1, v * tone)));
}
/** One call makes a new individual: the measurements, features and colours of a character or monster, picked from its own sliders by a seed.
 *  The result is a `tweaks` object: pass it to build() for the shape and to restyle() for the textures. Townsfolk draw on the feature lists and
 *  palettes; creatures keep their plan and change proportions, size and colour. */
export function vary(a, seed) {
  let st = 0; const salt = [...(a.label || '')].reduce((s, ch) => (s * 31 + ch.charCodeAt(0)) % 9973, 7), r = () => { let v = (st = (st + 0x6d2b79f5) | 0); v = Math.imul(v ^ (v >>> 15), v | 1); v ^= v + Math.imul(v ^ (v >>> 7), v | 61); return ((v ^ (v >>> 14)) >>> 0) / 4294967296; }, // the kind is mixed in, so one number gives a different look to each kind
    any = (l) => l[Math.floor(r() * l.length) % l.length], t = {}; st = (Math.imul(seed | 0, 2654435761) ^ Math.imul(salt, 40503)) | 0; r(); r();
  for (const [k, , min, max, step, neutral] of a.tweaks || []) { const u = (r() + r() + r()) / 3, lo = neutral - (neutral - min) * 0.7, hi = neutral + (max - neutral) * 0.6; t[k] = Math.round((lo + (hi - lo) * u) / step) * step; }
  const R = a.build && a.build.o && a.build.o.real ? a.build.o : null;
  if (R) { // a realistic person: bodies differ a third as much as cartoon ones, the head, hat and held thing are each picked on their own, and the clothes come from the job's own short list
    for (const [k, , , , step, neutral] of a.tweaks || []) t[k] = Math.round((neutral + (t[k] - neutral) * (k === 'head' || k === 'hands' || k === 'feet' ? 0.15 : 0.4)) / step) * step;
    t.spread = 0; t.elbow = 0; t.slouch = Math.max(0, t.slouch || 0) * 0.5;
    t.hair = any(R.hairs || ['short', 'short', 'short', '', 'tuft', 'bun', 'long']); t.facial = any(['none', 'none', 'none', 'moustache', 'goatee', 'beard']); t.nose = any(['wedge', 'wedge', 'ball']); t.ears = 'round';
    t.skinColor = any(PALETTES.skinColor.slice(0, 5)); t.hairColor = any(PALETTES.hairColor.slice(0, 6)); t.eyeColor = any(PALETTES.eyeColor.slice(0, 4));
    const [m, s2, tr, hc] = any(R.palette); t.mainColor = m; t.secondColor = s2; t.trimColor = tr; t.hatColor = hc || m.map((x) => x * 0.8);
    t.hat = any(R.hats || ['none']); t.held = any(R.helds || ['none']);
    t.facial = 'none'; t.nose = 'real'; t.face = 1 + Math.floor(r() * 9000); t.beard = any([0, 0, 0, 0, 1, 1, 2, 3, 4]); // the face is a picture of its own, and hair on it is painted, not modelled
    return t;
  }
  if (a.swaps && !a.enemy) {
    for (const [k, , choices] of FEATURES) { const v = any(choices)[0]; if (v !== '-') t[k] = v; }
    for (const k in PALETTES) t[k] = any(PALETTES[k]);
    if (r() < 0.7) { const h = r(), col = (hh, s, v) => [0, 1, 2].map((i) => v * (1 - s + s * Math.min(1, Math.max(0, Math.abs(((hh + i / 3) % 1) * 6 - 3) - 1)))); t.mainColor = col(h, 0.65, 0.8); t.secondColor = col(h + 0.4, 0.5, 0.6); }
  } else { t.hue = a.swaps ? (r() - 0.5) * 0.3 : r(); t.tone = 0.8 + r() * 0.35; if (Math.abs(t.hue) < 0.02) t.hue = 0.02; }
  return t;
}
const SKINNED = new Set(['skin', 'faceskin', 'eye', 'mouth', 'hand', 'realface']);
/** The texture slots of a figure after swapping features: skin tone, hair and eye colour, eye and mouth style, outfit and its colours. */
export function restyle(c, k) {
  const slots = c.slots.map((sp) => (typeof sp === 'string' ? { material: sp } : { ...sp })), e = c.build.o && c.build.o.eye; if (!k) return slots;
  if (k.hue) for (const sp of slots) for (const f of ['colorA', 'colorB', 'colorC']) if (sp[f] && !(sp.material === 'eye' && f === 'colorC')) sp[f] = turnHue(sp[f], k.hue, k.tone); // a whole creature in another colour
  const real = !!(c.build.o && c.build.o.real); // a realistic person has one painted face (materials4.js realface) in place of a separate eye and mouth
  if (e == null && !real) return slots;
  if (real) { const f = slots[S.face]; if (k.face != null) f.seed = +k.face; if (k.beard != null) f.kind = +k.beard; if (k.hairColor) f.colorC = k.hairColor.map((x) => x * 0.8); }
  if (k.skinColor) for (const sp of slots) if (SKINNED.has(sp.material) && !sp.glove) sp.colorA = k.skinColor;
  if (k.hairColor) slots[S.hair].colorA = k.hairColor;
  if (k.eyeColor && e != null) slots[e].colorC = k.eyeColor;
  if (k.eyes != null && e != null) slots[e].kind = +k.eyes;
  if (k.mouth != null && e != null) slots[e + 1].kind = +k.mouth;
  const fit = OUTFITS[k.outfit];
  if (fit) { const [a, b, t] = fit.c, toon = c.label.includes('Mario'), seed = slots[S.legs].seed || 1;
    slots[S.body] = toon || fit.plain ? flat(a) : wear(a, fit.bars ? 1 : 0, t); slots[S.legs] = toon || fit.plain ? flat(b) : fit.hem ? wear(b, fit.hem, t, seed) : wear(b);
    slots[S.feet] = flat(t.map((v) => v * 0.6)); if (slots[7] && !toon) slots[7] = flat(t); }
  if (k.mainColor) slots[S.body].colorA = k.mainColor;
  if (k.secondColor) slots[S.legs].colorA = k.secondColor;
  if (k.hatColor && c.build.o.hatSlot != null) slots[c.build.o.hatSlot].colorA = k.hatColor;
  if (k.trimColor) { if (slots[7]) slots[7].colorA = k.trimColor; for (const i of [S.body, S.legs]) if (slots[i].kind && slots[i].material === 'garment') slots[i].colorB = k.trimColor; }
  return slots;
}
const SKIN = [0.98, 0.78, 0.6], face = (seed, skin = SKIN, eyes) => ({ material: 'visage', seed, colorA: skin, ...(eyes ? { colorC: eyes } : {}) });
/** The three face textures of a figure: head skin, eye, mouth. kind 0 cartoon, 1 storybook, 2 enemy. Use as slot 3 and the last two slots. */
const faces = (seed, kind, skin = SKIN, iris) => { const c = { seed, kind, colorA: skin, ...(iris ? { colorC: iris } : {}) }; return [{ material: 'faceskin', ...c }, { material: 'eye', ...c }, { material: 'mouth', ...c }]; };
/** Clothing as the townsfolk wear it: one graded colour. kind 1 vertical bars, 2 a motif band along the hem, 3 two lines along the hem, in colour b. */
const wear = (a, kind = 0, b, seed = 1) => ({ material: 'garment', colorA: a, ...(kind ? { kind, colorB: b, seed } : {}), ...(kind === 2 ? { w: 64, h: 64 } : {}) }), plain = (c) => wear(c), flat = (c) => tint('flatcolor', c);
const armOf = (d, s) => ({ pivot: [s * (d.sw * 0.47 + d.ar * 0.4), d.L + d.T * 0.9, d.sz || 0], anim: swing(s > 0 ? 0 : Math.PI, 0.55) });

/** An adult's measurements as fractions of the height. Head, legs, shoulders and hips are GoldenEye's measured averages (a head is 0.131 of the height,
 *  hips at 0.52, shoulders 0.21 apart, hip joints 0.10 apart). Chest, waist and limb thickness are the medians of its 42 bodies (analysis/goldeneye_bodies.py):
 *  a deep chest and thick limbs. Its arms are short (0.32 of the height, fingertips at 0.44); ours keep that fingertip height from a slightly higher shoulder. */
const REAL = { real: true, fit: 8, hatSlot: 9, heldSlot: 10, h: 1.78, neck: 0.869, shoulderY: 0.815, shoulderX: 0.106, hipY: 0.52, kneeY: 0.285, chest: [0.197, 0.14], waist: [0.155, 0.112], hips: [0.175, 0.122], headW: 0.094, headD: 0.112, chin: 0.8,
  arm: [0.066, 0.055], armLen: [0.14, 0.145], hand: [0.056, 0.08], thigh: 0.104, knee: 0.08, shin: 0.072, legX: 0.051, foot: [0.15, 0.066], hair: 'short', curl: 0.45, curlR: 1.3, arms: { lean: 0.1, bend: 0.22, fwd: 0.02 } };
/** The 12 texture slots of a realistic person: body, legs, skin, face, hair, shoes, hands, trim, fitting, hat, held thing (dark), held thing (light). */
const person = (main, second, boots, skin = [0.9, 0.72, 0.56]) => ({ slots: [wear(main), wear(second), tint('skin', skin), { material: 'realface', seed: 1, w: 32, h: 64, colorA: skin, colorC: [0.16, 0.1, 0.05] }, tint('hair', [0.2, 0.12, 0.06]), flat(boots), tint('hand', skin), flat(boots), { material: 'fitting', colorA: [0.75, 0.7, 0.5] }, flat(main.map((x) => x * 0.8)), flat([0.13, 0.13, 0.15]), flat([0.8, 0.8, 0.76])] });
export const CHARACTERS = {
  hero: { label: 'Hero (Mario 64 recipe)', character: true, slots: [flat([0.05, 0.55, 0.75]), flat([0.16, 0.18, 0.62]), tint('skin', SKIN), face(3), tint('hair', [0.45, 0.25, 0.1]), flat([0.45, 0.2, 0.08]), flat([1, 1, 1]), flat([1, 0.78, 0.05])],
    build: toon({ h: 1.2, head: 0.47, leg: 0.19, w: 0.38, hair: 'tuft', pants: true, stance: 1.25, arms: { lean: 0.55, bend: 0.9, fwd: 0.2 },
      extras(parts, d) { // scarf: a ring at the neck with a tail behind, and thick eyebrows as real geometry
        parts.push({ slot: 7, geometry: open(loft([[d.neck - d.T * 0.12, d.sw * 0.3, d.sw * 0.27], [d.neck + d.T * 0.02, d.sw * 0.34, d.sw * 0.31], [d.neck + d.T * 0.16, d.sw * 0.27, d.sw * 0.25]], 7)) });
        d.rig.tail = [0, d.neck, -d.sw * 0.25]; parts.push({ slot: 7, bone: 'tail', geometry: place(open(loft([[-d.T * 0.9, 0.01], [-d.T * 0.85, d.sw * 0.13, 0.012], [0, d.sw * 0.1, 0.012]], 4)), 0, d.neck, -d.sw * 0.27, 0, -0.5) });
      } }) },
  sprout: { label: 'Sprout villager (Mario 64 recipe)', character: true, slots: [flat([0.9, 0.22, 0.12]), flat([1, 1, 1]), tint('skin', SKIN), face(0), flat([0.25, 0.68, 0.2]), flat([0.42, 0.2, 0.08]), tint('skin', SKIN)],
    build: toon({ h: 0.95, head: 0.5, leg: 0.12, w: 0.42, hair: false, nose: false, headW: 1.12, belly: 1, arms: { lean: 1.0, bend: 0.5, fwd: 0.1 },
      extras(parts, d) { // leaf hat: a wide dome with a curled stalk
        parts.push({ ...d.head, slot: S.hair, geometry: at(open(loft([[d.hs * 0.12, d.hw * 0.66, d.hd * 0.66], [d.hs * 0.2, d.hw * 0.7, d.hd * 0.7], [d.hs * 0.45, d.hw * 0.5, d.hd * 0.5], [d.hs * 0.6, d.hw * 0.2, d.hd * 0.2], [d.hs * 0.64, 0.01]], 8)), 0, d.hc, 0) });
        parts.push({ ...d.head, slot: S.hair, geometry: place(spike(d.hs * 0.07, d.hs * 0.34, 4), 0, d.hc + d.hs * 0.58, 0, 0.5) });
      } }) },
  villager: { label: 'Carpenter (Ocarina recipe)', character: true, slots: [wear([0.95, 0.8, 0.45]), plain([0.86, 0.84, 0.8]), tint('skin', [0.93, 0.78, 0.5]), face(1, [0.93, 0.78, 0.5], [0.3, 0.3, 0.2]), tint('hair', [0.2, 0.12, 0.06]), flat([0.15, 0.25, 0.62]), tint('hand', [0.93, 0.78, 0.5]), flat([0.2, 0.32, 0.7]), { material: 'fitting', colorA: [0.85, 0.7, 0.25] }],
    // measured from the game's carpenter: a chest deeper than it is wide, arms as thick as the neck is long, hands two thirds of a head, baggy thighs over thin shins, long flat shoes
    build: folk({ fit: 8,  h: 1.45, neck: 0.775, shoulderY: 0.69, shoulderX: 0.15, hipY: 0.44, kneeY: 0.23, chest: [0.29, 0.3], waist: [0.29, 0.3], hips: [0.31, 0.31], belly: 0.8, slouch: 1, headW: 0.19, headD: 0.2, chin: 1,
      arm: [0.11, 0.095], armLen: [0.19, 0.14], hand: [0.13, 0.12], thigh: 0.17, knee: 0.1, shin: 0.07, legX: 0.1, foot: [0.24, 0.12], hair: 'short', sleeves: false, socks: true, arms: { lean: 0.3, bend: 0.55, fwd: 0.15 },
      facial: 'moustache', curl: 1.35, buttons: 3, extras(parts, d) {
        parts.push({ slot: 7, geometry: open(loft([[d.y(0.3), d.pw * 0.5, d.pd * 0.55, d.F(0.03)], [d.y(1.0), d.shX * 0.9, d.cd * 0.42, d.sz + d.F(0.01)], [d.y(1.02), 0.01, 0.01, d.sz]], 8).scale(0.5, 1, 1.04).translate(d.shX * 0.45, 0, 0)) }); } }) }, // sash over one shoulder
  woman: { label: 'Townswoman (Ocarina recipe)', character: true, slots: [wear([0.55, 0.25, 0.2]), wear([0.2, 0.42, 0.36], 2, [0.85, 0.8, 0.6], 1), tint('skin', SKIN), face(4, SKIN, [0.2, 0.35, 0.75]), tint('hair', [0.72, 0.28, 0.1]), plain([0.35, 0.18, 0.1]), tint('hand', SKIN), flat([0.92, 0.88, 0.75]), { material: 'fitting', colorA: [0.85, 0.7, 0.25] }],
    // measured from the game's townswoman: head a fifth of the height and wider than the ribcage, legs over half, a bell of a skirt, arms folded
    build: folk({ fit: 8,  h: 1.42, neck: 0.8, shoulderY: 0.715, shoulderX: 0.08, hipY: 0.55, kneeY: 0.31, chest: [0.14, 0.14], waist: [0.105, 0.1], hips: [0.17, 0.15], bust: 1, headW: 0.16, headD: 0.18,
      arm: [0.048, 0.04], armLen: [0.15, 0.12], hand: [0.055, 0.075], thigh: 0.05, shin: 0.045, foot: [0.15, 0.048], skirt: 0.17, hem: [0.26, 0.27], hair: 'long', ears: 'point', puff: true, arms: { lean: 0.1, bend: 1.4, fwd: -0.05, turn: 1.0 } }) },
  elder: { label: 'Elder (Ocarina recipe)', character: true, slots: [wear([0.42, 0.3, 0.52]), wear([0.42, 0.3, 0.52], 2, [0.85, 0.75, 0.4], 3), tint('skin', [0.9, 0.72, 0.58]), face(7, [0.9, 0.72, 0.58], [0.3, 0.3, 0.35]), tint('hair', [0.88, 0.88, 0.85]), plain([0.3, 0.2, 0.12]), tint('hand', [0.9, 0.72, 0.58]), flat([0.85, 0.75, 0.4]), tint('woodgrain', [0.5, 0.33, 0.16]), { material: 'fitting', colorA: [0.85, 0.7, 0.25] }],
    // small, big-headed, bent over a staff, robe to the floor
    build: folk({ fit: 9,  h: 1.15, neck: 0.74, shoulderY: 0.66, shoulderX: 0.1, hipY: 0.42, kneeY: 0.24, chest: [0.2, 0.2], waist: [0.19, 0.19], hips: [0.22, 0.2], slouch: 1.6, headW: 0.2, headD: 0.22, arm: [0.06, 0.055], armLen: [0.16, 0.13], hand: [0.075, 0.09],
      skirt: 0.03, hem: [0.36, 0.34], foot: [0.17, 0.07], hair: 'bun', beard: 0.8, curlR: 1.5, armR: { lean: 0.3, bend: 1.3, fwd: 0.45 }, armL: { lean: 0.15, bend: 0.8, fwd: -0.35 },
      extras(parts, d) { const [x, , z] = d.rig.grip.R, P = { bone: 'propR', slot: 8 }; d.rig.carry.R = true; parts.push({ ...P, geometry: at(open(cyl(0.02, 0.026, d.H * 1.05, 4, 1, 1)), x, d.H * 0.525, z) }); parts.push({ ...P, geometry: at(ball(0.055, 0.055, 0.055, 5, 3), x, d.H * 1.07, z) }); } }) }, // the staff stands in the hand that holds it
  knight: { label: 'Guard (Ocarina recipe)', character: true, ai: 'fighter', hp: 3, slots: [flat([0.62, 0.66, 0.72]), flat([0.42, 0.45, 0.52]), tint('skin', SKIN), face(10, SKIN, [0.3, 0.25, 0.2]), flat([0.72, 0.75, 0.8]), flat([0.2, 0.2, 0.24]), tint('hand', [0.4, 0.3, 0.2], { glove: true }), flat([0.85, 0.7, 0.2]), wear([0.72, 0.1, 0.1], 3, [0.9, 0.75, 0.2]), 'diamonds', tint('woodgrain', [0.5, 0.33, 0.16]), { material: 'fitting', colorA: [0.85, 0.7, 0.25] }],
    // broad, planted, chest out, spear arm bent
    build: folk({ fit: 11,  h: 1.6, neck: 0.815, shoulderY: 0.73, shoulderX: 0.13, hipY: 0.5, kneeY: 0.28, chest: [0.26, 0.21], waist: [0.19, 0.16], hips: [0.2, 0.17], headW: 0.15, headD: 0.17, chin: 0.9, arm: [0.085, 0.075], armLen: [0.18, 0.14], hand: [0.085, 0.09],
      thigh: 0.1, shin: 0.085, legX: 0.065, foot: [0.19, 0.085], hair: 'helmet', curlR: 1.5, curlL: 1.2, armR: { lean: 0.3, bend: 1.15, fwd: 0.1 }, armL: { lean: 0.35, bend: 0.95, fwd: 0.2 },
      extras(parts, d) {
        for (const s of [-1, 1]) parts.push({ bone: 'arm' + SD(s), slot: 4, geometry: at(ball(d.F(0.062), d.F(0.04), d.F(0.06), 6, 3), s * (d.shX + d.F(0.015)), d.shY + d.F(0.012), d.sz) }); // shoulder plates
        parts.push({ slot: 4, geometry: open(loft([[d.y(0.45), d.cw * 0.47, d.cd * 0.5, d.F(0.012)], [d.y(0.72), d.cw * 0.53, d.cd * 0.6, d.F(0.03)], [d.y(0.97), d.shX + d.F(0.018), d.cd * 0.42, d.F(0.005)]], 8)) }); // breastplate
        d.rig.skirt = { y: d.hipY - d.F(0.17), top: [d.pw * 0.55, d.pd * 0.56], hem: [d.pw * 0.62, d.pd * 0.62] }; parts.push({ slot: 8, bone: 'skirt', blend: [d.hipY, d.hipY - d.F(0.09)], geometry: open(loft([[d.hipY - d.F(0.17), d.pw * 0.62, d.pd * 0.62, 0, 0, 0.05], [d.y(0.2), d.pw * 0.53, d.pd * 0.54], [d.y(0.24), 0.01]], 8)) }); // tabard skirt
        const [x, , z] = d.rig.grip.R, e = d.rig.el.L, w = d.rig.wr.L; d.rig.carry.R = d.rig.carry.L = true;
        parts.push({ bone: 'propR', slot: 10, geometry: at(open(cyl(0.016, 0.016, d.H * 1.2, 4, 1, 1)), x, d.H * 0.6, z) }); parts.push({ bone: 'propR', slot: 4, geometry: at(spike(0.045, 0.2, 4), x, d.H * 1.2, z) }); // spear, in the fist
        d.rig.grip.L = [(e[0] + w[0]) / 2 - d.F(0.05), (e[1] + w[1]) / 2, (e[2] + w[2]) / 2 + d.F(0.025)]; parts.push({ bone: 'propL', slot: 9, geometry: place(open(cyl(d.F(0.13), d.F(0.13), 0.04, 8, 1, 1)), 0, 0, 0, Math.PI / 2, 0).rotateY(-1.1).translate(...d.rig.grip.L) }); // round shield, strapped to the forearm
      } }) },
  // ---- realistic people (GOLDENEYE.md): seven and a half heads tall on the same joints, a head, a hat and a held thing each picked on their own
  guard: { label: 'Soldier (realistic, Ocarina recipe)', character: true, ai: 'fighter', hp: 3, side: 'town', ...person([0.36, 0.4, 0.28], [0.3, 0.33, 0.24], [0.16, 0.14, 0.12]),
    build: folk({ ...REAL, belt: true, hat: 'beret', held: 'baton', hats: ['beret', 'beret', 'peaked', 'steel', 'steel', 'fur', 'forage', 'none'], helds: ['baton', 'baton', 'torch', 'radio', 'none'], hairs: ['short', 'short', 'short', ''],
      palette: [[[0.36, 0.4, 0.28], [0.3, 0.33, 0.24], [0.16, 0.14, 0.12], [0.5, 0.14, 0.12]], [[0.42, 0.42, 0.44], [0.3, 0.3, 0.33], [0.12, 0.12, 0.14]], [[0.2, 0.24, 0.36], [0.16, 0.18, 0.28], [0.1, 0.1, 0.12], [0.16, 0.18, 0.3]], [[0.55, 0.5, 0.36], [0.46, 0.42, 0.3], [0.3, 0.2, 0.12]]] }) },
  worker: { label: 'Technician (realistic, Ocarina recipe)', character: true, ...person([0.25, 0.36, 0.55], [0.25, 0.36, 0.55], [0.2, 0.16, 0.12]),
    build: folk({ ...REAL, h: 1.72, chest: [0.2, 0.145], waist: [0.175, 0.13], belly: 0.3, buttons: 3, hat: 'hardhat', held: 'wrench', hats: ['hardhat', 'hardhat', 'none', 'none', 'forage'], helds: ['wrench', 'clipboard', 'case', 'mug', 'torch', 'none', 'none'],
      palette: [[[0.25, 0.36, 0.55], [0.25, 0.36, 0.55], [0.2, 0.16, 0.12], [0.9, 0.7, 0.1]], [[0.8, 0.45, 0.12], [0.3, 0.3, 0.32], [0.14, 0.14, 0.16], [0.9, 0.9, 0.9]], [[0.4, 0.42, 0.4], [0.4, 0.42, 0.4], [0.2, 0.16, 0.12], [0.85, 0.3, 0.1]], [[0.5, 0.2, 0.16], [0.24, 0.24, 0.3], [0.14, 0.12, 0.1], [0.9, 0.7, 0.1]]] }) },
  clerk: { label: 'Clerk in a white coat (realistic, Ocarina recipe)', character: true, ...person([0.86, 0.86, 0.82], [0.26, 0.26, 0.3], [0.12, 0.1, 0.1]),
    build: folk({ ...REAL, h: 1.7, shoulderX: 0.098, chest: [0.18, 0.125], thigh: 0.092, buttons: 4, hat: 'none', held: 'clipboard', hats: ['none'], helds: ['clipboard', 'clipboard', 'mug', 'case', 'none'], hairs: ['short', 'short', 'bun', 'long', '', 'short'],
      palette: [[[0.86, 0.86, 0.82], [0.26, 0.26, 0.3], [0.12, 0.1, 0.1]], [[0.8, 0.84, 0.86], [0.34, 0.3, 0.24], [0.2, 0.14, 0.1]], [[0.62, 0.66, 0.6], [0.2, 0.22, 0.26], [0.12, 0.1, 0.1]]] }) },
  // someone to play as in a realistic world: bare-headed, empty-handed, so the hands are free to carry and to strike
  agent: { label: 'Visitor in a jacket (realistic, Ocarina recipe)', character: true, side: 'town', ...person([0.3, 0.3, 0.34], [0.42, 0.4, 0.36], [0.14, 0.12, 0.1]),
    build: folk({ ...REAL, h: 1.76, buttons: 2, hat: 'none', held: 'none', hats: ['none'], helds: ['none'], hairs: ['short', 'short', 'long', ''],
      palette: [[[0.3, 0.3, 0.34], [0.42, 0.4, 0.36], [0.14, 0.12, 0.1]], [[0.4, 0.26, 0.18], [0.24, 0.26, 0.32], [0.14, 0.1, 0.08]], [[0.2, 0.3, 0.26], [0.36, 0.34, 0.3], [0.12, 0.1, 0.1]]] }) },
  ghoul: { label: 'Ghoul enemy (Ocarina recipe)', character: true, enemy: true, ai: 'stalker', slots: [tint('skin', [0.7, 0.72, 0.62]), wear([0.3, 0.26, 0.2]), tint('skin', [0.7, 0.72, 0.62]), face(2, [0.7, 0.72, 0.62]), tint('hair', [0.2, 0.2, 0.2]), tint('skin', [0.62, 0.64, 0.55]), tint('hand', [0.62, 0.64, 0.55]), tint('skin', [0.6, 0.62, 0.53]), { material: 'fitting', colorA: [0.85, 0.7, 0.25] }],
    // measured from the game's undead: wide flat ribcage on a pinched waist, head hung forward of the chest, stick limbs, long hands
    build: folk({ fit: 8,  h: 1.5, neck: 0.78, shoulderY: 0.74, shoulderX: 0.135, hipY: 0.52, kneeY: 0.27, chest: [0.27, 0.15], waist: [0.14, 0.11], hips: [0.17, 0.13], slouch: 2.6, headW: 0.16, headD: 0.2, chin: 0.5,
      arm: [0.06, 0.05], armLen: [0.19, 0.19], hand: [0.07, 0.13], thigh: 0.085, shin: 0.05, legX: 0.05, foot: [0.17, 0.075], skirt: 0.4, hem: [0.2, 0.17], hair: false, sleeves: false, arms: { lean: 0.15, bend: 0.5, fwd: 0.55 } }) },
  bones: { label: 'Skeleton fighter (sword and shield)', character: true, enemy: true, ai: 'fighter', hp: 2, slots: [{ material: 'stripes', colorA: [0.9, 0.88, 0.78], colorB: [0.22, 0.2, 0.2] }, flat([0.86, 0.84, 0.74]), flat([0.9, 0.88, 0.78]), face(2, [0.92, 0.9, 0.8], [0.9, 0.2, 0.1]), flat([0.3, 0.3, 0.34]), flat([0.8, 0.78, 0.68]), tint('hand', [0.88, 0.86, 0.76]), flat([0.8, 0.78, 0.68]), { material: 'fitting', colorA: [0.6, 0.6, 0.62] }, flat([0.74, 0.77, 0.82]), tint('woodgrain', [0.42, 0.26, 0.14]), flat([0.5, 0.36, 0.2])],
    // a ribcage on a spine: everything thin but the chest and the skull; an old helmet, a notched sword and a board shield
    build: folk({ fit: 8, h: 1.62, neck: 0.8, shoulderY: 0.75, shoulderX: 0.13, hipY: 0.5, kneeY: 0.27, chest: [0.24, 0.16], waist: [0.07, 0.07], hips: [0.15, 0.1], slouch: 0.8, headW: 0.16, headD: 0.18, chin: 0.62,
      arm: [0.042, 0.036], armLen: [0.18, 0.17], hand: [0.07, 0.1], thigh: 0.05, shin: 0.04, legX: 0.055, foot: [0.17, 0.07], hair: 'helmet', sleeves: false, curlR: 1.5, curlL: 1.2, armR: { lean: 0.3, bend: 1.0, fwd: 0.25 }, armL: { lean: 0.35, bend: 1.0, fwd: 0.25 },
      extras(parts, d) {
        const [x, y, z] = d.rig.grip.R, e = d.rig.el.L, w = d.rig.wr.L; d.rig.carry.R = d.rig.carry.L = true;
        parts.push({ bone: 'propR', slot: 11, geometry: at(open(cyl(0.018, 0.018, 0.16, 4, 1, 1)), x, y, z) }); parts.push({ bone: 'propR', slot: 11, geometry: at(box(0.16, 0.03, 0.04), x, y + 0.09, z) }); // hilt and guard
        parts.push({ bone: 'propR', slot: 9, double: true, geometry: at(loft([[0, 0.045, 0.012], [0.5, 0.04, 0.01], [0.62, 0.005, 0.005]], 4), x, y + 0.1, z) }); // blade
        d.rig.grip.L = [(e[0] + w[0]) / 2 - d.F(0.05), (e[1] + w[1]) / 2, (e[2] + w[2]) / 2 + d.F(0.025)]; parts.push({ bone: 'propL', slot: 10, geometry: place(open(cyl(d.F(0.15), d.F(0.15), 0.04, 6, 1, 1)), 0, 0, 0, Math.PI / 2, 0).rotateY(-1.1).translate(...d.rig.grip.L) }); // board shield, strapped to the forearm
      } }) },
  ogre: { label: 'Ogre (big, slow, hits hard)', character: true, enemy: true, ai: 'brute', hp: 3, tall: 2.0, slots: [tint('skin', [0.48, 0.6, 0.36]), wear([0.36, 0.24, 0.14]), tint('skin', [0.48, 0.6, 0.36]), face(6, [0.5, 0.62, 0.38], [0.85, 0.7, 0.1]), tint('hair', [0.16, 0.12, 0.1]), tint('skin', [0.4, 0.5, 0.3]), tint('hand', [0.44, 0.56, 0.33]), wear([0.36, 0.24, 0.14]), { material: 'fitting', colorA: [0.7, 0.6, 0.3] }, tint('woodgrain', [0.4, 0.26, 0.13]), flat([0.6, 0.6, 0.62])],
    // a barrel on short legs: small head sunk between huge shoulders, arms to the knees, a belly, a club as long as a man's leg
    build: folk({ fit: 8, h: 2.05, neck: 0.83, shoulderY: 0.76, shoulderX: 0.2, hipY: 0.4, kneeY: 0.21, chest: [0.4, 0.3], waist: [0.36, 0.3], hips: [0.34, 0.27], belly: 0.5, slouch: 1.2, headW: 0.15, headD: 0.17, chin: 1.2,
      arm: [0.12, 0.11], armLen: [0.21, 0.2], hand: [0.13, 0.14], thigh: 0.13, shin: 0.11, legX: 0.1, foot: [0.2, 0.1], skirt: 0.24, hem: [0.42, 0.36], hair: 'short', sleeves: false, curlR: 1.5, armR: { lean: 0.35, bend: 0.7, fwd: 0.2 }, armL: { lean: 0.4, bend: 0.5, fwd: 0.1 },
      extras(parts, d) {
        const [x, y, z] = d.rig.grip.R; d.rig.carry.R = true;
        parts.push({ bone: 'propR', slot: 9, geometry: at(loft([[-0.12, 0.03], [0.1, 0.035], [0.7, 0.11], [0.85, 0.1], [0.9, 0.02]], 5), x, y, z) }); // club
        for (const [h, an] of [[0.6, 0], [0.72, 2.1], [0.66, 4.2], [0.8, 1]]) parts.push({ bone: 'propR', slot: 10, geometry: place(spike(0.03, 0.09, 3), x + Math.sin(an) * 0.09, y + h, z + Math.cos(an) * 0.09, -Math.cos(an) * 1.5, Math.sin(an) * 1.5) }); // nails in it
      } }) },
  robot: { label: 'Robot (Mario 64 recipe)', character: true, slots: [flat([0.85, 0.55, 0.1]), flat([0.35, 0.37, 0.42]), flat([0.5, 0.52, 0.56]), flat([0.78, 0.8, 0.84]), 'hazard', flat([0.25, 0.26, 0.3]), flat([0.35, 0.37, 0.42]), 'lantern', { material: 'face', seed: 4, colorA: [0.1, 0.9, 0.9] }, flat([0.05, 0.07, 0.1])],
    build: toon({ h: 1.3, head: 0.3, leg: 0.22, w: 0.6, thick: 0.9, headW: 1.25, hair: false, nose: false, ears: false, arms: { lean: 0.6, bend: 0.9, fwd: 0.1 },
      extras(parts, d) {
        parts.push({ ...d.head, slot: 9, geometry: at(ball(d.hw * 0.42, d.hs * 0.36, d.hd * 0.12, 6, 2), 0, d.hc, d.hd * 0.44) }); // dark screen
        parts.push({ ...d.head, slot: 8, double: true, geometry: at(new THREE.PlaneGeometry(d.hw * 0.72, d.hs * 0.62).toNonIndexed(), 0, d.hc, d.hd * 0.57) }); // glowing eyes on it
        parts.push({ ...d.head, slot: 2, geometry: at(open(cyl(0.012, 0.012, d.hs * 0.4, 4, 1, 1)), 0, d.hc + d.hs * 0.66, 0) });
        parts.push({ ...d.head, slot: 7, geometry: at(ball(0.055, 0.055, 0.055, 5, 3), 0, d.hc + d.hs * 0.9, 0) }); // glowing antenna tip
        parts.push({ slot: 4, geometry: open(loft([[d.L + d.T * 0.22, d.sw * 0.52, d.sw * 0.47, d.sw * 0.03], [d.L + d.T * 0.4, d.sw * 0.52, d.sw * 0.46, d.sw * 0.03]], 7)) }); // belt
      } }) },
  critter: { label: 'Burr enemy (Mario 64 recipe)', character: true, enemy: true, slots: [face(2, [0.8, 0.45, 0.15]), flat([0.3, 0.14, 0.05]), flat([0.25, 0.5, 0.12]), flat([1, 0.95, 0.8])],
    // Mario 64 enemies are a face with feet: one body shape that is mostly eyes, two loose shoes, no legs or arms.
    build: (seed, _shade, k) => {
      const r = 0.36 * (0.92 + hash(1, 9, seed) * 0.2) * knob(k)('height'), parts = [], fy = 0.09, cy = fy * 1.5 + r * 0.8, body = { bone: 'body' };
      const shape = () => loft([[-0.8, 0.02], [-0.7, 0.55], [-0.3, 0.95], [0.15, 1], [0.55, 0.72], [0.8, 0.3], [0.88, 0.02]].map(([y, q]) => [y * r, q * r, q * r * 0.95]), 8);
      const g = shape(), p = g.attributes.position, uv = g.attributes.uv;
      for (let i = 0; i < p.count; i++) { const x = p.getX(i), front = p.getZ(i) > -1e-5; uv.setXY(i, front ? Math.min(0.98, Math.max(0.02, x / (r * 2) + 0.5)) : x > 0 ? 0.98 : 0.02, Math.min(0.97, Math.max(0.03, (p.getY(i) + r * 0.25) / (r * 1.5) + 0.5))); }
      parts.push({ ...body, slot: 0, geometry: at(g, 0, cy, 0) });
      parts.push({ ...body, slot: 2, geometry: at(shell(shape(), (x, y, z) => z < -0.15 || y > 0.75, 1.08), 0, cy, 0) }); // burr shell over the back
      for (const [x, y, rz, rx] of [[0, 0.9, 0, -0.3], [-0.5, 0.6, 0.8, -0.7], [0.5, 0.6, -0.8, -0.7], [0, 0.4, 0, -1.3], [-0.6, 0, 1.2, -1.2], [0.6, 0, -1.2, -1.2]]) parts.push({ ...body, slot: 3, geometry: place(spike(r * 0.14, r * 0.42, 4), x * r, cy + y * r, -r * 0.35, rz, rx) });
      for (const s of [-1, 1]) parts.push({ slot: 1, bone: 'foot' + SD(s), geometry: at(loft([[-fy, 0.01], [-fy * 0.95, r * 0.3, r * 0.5], [0, r * 0.34, r * 0.55], [fy * 0.9, r * 0.2, r * 0.3, -r * 0.1], [fy, 0.01, 0.01, -r * 0.1]], 6), s * r * 0.5, fy, r * 0.2) });
      const { sin, abs, PI } = Math, sm = (t, a, b) => { const x = Math.max(0, Math.min(1, (t - a) / (b - a))); return x * x * (3 - 2 * x); }, bp = (t, a, b) => sin(PI * Math.max(0, Math.min(1, (t - a) / (b - a))));
      const feet = (n, ph, amp, lift) => { for (const s of [-1, 1]) { const f = n('foot' + SD(s)), a = ph + (s > 0 ? 0 : PI); f.z = amp * sin(a); f.y = lift * Math.max(0, Math.cos(a)); f.rx = -1.2 * amp * 4 * Math.cos(a) * 0.3; } };
      // a creature (anim.js): the lump and two loose shoes, as the game has it
      parts.rig = { H: r * 2.4, nodes: { root: [null, 0, 0, 0], body: ['root', 0, cy, 0], footR: ['root', r * 0.5, fy, r * 0.2], footL: ['root', -r * 0.5, fy, r * 0.2] }, clips: {
        idle: { label: 'Wait', fn(n, t) { const b = n('body'); b.y = 0.025 * sin(t * 2.4); b.rz = 0.05 * sin(t * 1.2); b.ry = 0.3 * sin(t * 0.7); } },
        move: { label: 'Waddle', move: 1, fn(n, t, c) { const b = n('body'), p = c.ph * 9; b.rz = 0.14 * sin(p); b.y = 0.035 * abs(sin(p)); feet(n, p, 0.1, 0.07); } },
        angry: { label: 'Charge (it has seen you)', move: 1, fn(n, t, c) { const b = n('body'), p = c.ph * 9; b.rx = 0.3; b.z = 0.05; b.rz = 0.1 * sin(p); b.y = 0.05 * abs(sin(p)); feet(n, p, 0.15, 0.1); } },
        hit: { label: 'Hit', dur: 0.4, fn(n, t) { const a = bp(t, 0, 0.4), b = n('body'); b.rx = -0.5 * a; b.z = -0.1 * a; b.rz = 0.15 * sin(t * 40) * a; } },
        die: { label: 'Beaten (flattened)', dur: 0.7, fn(n, t, c) { const a = sm(t, 0, 0.12), q = n('root'); c.P.gr = 2; q.sy = 1 - 0.85 * a; q.sx = q.sz = 1 + 0.35 * a; q.s = 1 - 0.9 * sm(t, 0.5, 0.7); for (const s of [-1, 1]) n('foot' + SD(s)).x = s * 0.08 * a; } },
      } };
      return parts;
    } },
};
// faces: slot 3 becomes plain head skin, and an eye and a mouth texture are added as the last two slots
for (const [name, kind] of [['hero', 0], ['sprout', 0], ['villager', 1], ['woman', 1], ['elder', 1], ['knight', 1], ['ghoul', 2], ['bones', 2], ['ogre', 1]]) { const c = CHARACTERS[name], f = c.slots[3], [skin, eye, mouth] = faces(f.seed, kind, f.colorA, f.colorC); c.build.o.eye = c.slots.length; c.slots[3] = skin; c.slots.push(eye, mouth); }
for (const c of Object.values(CHARACTERS)) { c.view = [[1.35, 1.15, 3.0], [0, 0.8, 0]]; c.tweaks = c === CHARACTERS.critter ? TWEAKS.slice(0, 1) : TWEAKS.filter((t) => t[0] !== 'slouch' || c.label.includes('Ocarina')); c.swaps = !!(c.build.o && c.build.o.eye != null); }
export { loft, ball, place, spike, pin, shell };
