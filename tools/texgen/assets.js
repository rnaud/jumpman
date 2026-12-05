// Crude N64-style props. Each asset is a handful of primitives with tiling UVs and baked vertex colours
// (on the N64 most of the lighting is painted into the vertices, see ANALYSIS.md).
// build(seed) returns parts: { geometry, slot } where slot indexes the asset's texture slots.
import * as THREE from 'three';
import { hash } from './core.js';

const UNIT = 1; // world units covered by one texture repeat

function box(w, h, d, rep = UNIT) {
  const g = new THREE.BoxGeometry(w, h, d).toNonIndexed(), uv = g.attributes.uv, n = g.attributes.normal;
  for (let i = 0; i < uv.count; i++) {
    const ax = Math.abs(n.getX(i)), ay = Math.abs(n.getY(i));
    const su = ax > 0.5 ? d : w, sv = ay > 0.5 ? d : h;
    uv.setXY(i, (uv.getX(i) * su) / rep, (uv.getY(i) * sv) / rep);
  }
  return g;
}
function cyl(rt, rb, h, seg, ur, vr, open = false) {
  const g = new THREE.CylinderGeometry(rt, rb, h, seg, 1, open).toNonIndexed(), uv = g.attributes.uv, n = g.attributes.normal;
  for (let i = 0; i < uv.count; i++) if (Math.abs(n.getY(i)) < 0.9) uv.setXY(i, uv.getX(i) * ur, uv.getY(i) * vr);
  return g;
}
const at = (g, x, y, z, ry = 0, rx = 0) => { if (rx) g.rotateX(rx); if (ry) g.rotateY(ry); g.translate(x, y, z); return g; };

function blob(r, seed, detail = 1, squash = 0.75, rough = 0.28) {
  const g = new THREE.IcosahedronGeometry(1, detail), p = g.attributes.position, uv = new Float32Array(p.count * 2), nn = new Float32Array(p.count * 3);
  const v = new THREE.Vector3();
  for (let i = 0; i < p.count; i++) {
    v.fromBufferAttribute(p, i);
    const k = 1 + (hash(Math.round(v.x * 50), Math.round(v.y * 50) * 7 + Math.round(v.z * 50) * 131, seed) - 0.5) * 2 * rough;
    v.multiplyScalar(r * k); v.y *= squash; p.setXYZ(i, v.x, v.y, v.z);
    const n = v.clone().normalize(); nn.set([n.x, n.y, n.z], i * 3);
  }
  for (let i = 0; i < p.count; i += 3) { // planar UVs along each face's dominant axis
    const a = new THREE.Vector3().fromBufferAttribute(p, i), b = new THREE.Vector3().fromBufferAttribute(p, i + 1), c = new THREE.Vector3().fromBufferAttribute(p, i + 2);
    const fn = b.clone().sub(a).cross(c.clone().sub(a)), ax = Math.abs(fn.x), ay = Math.abs(fn.y), az = Math.abs(fn.z);
    for (let k = 0; k < 3; k++) {
      v.fromBufferAttribute(p, i + k);
      const [s, t] = ay >= ax && ay >= az ? [v.x, v.z] : ax >= az ? [v.z, v.y] : [v.x, v.y];
      uv.set([s / UNIT, t / UNIT], (i + k) * 2);
    }
  }
  g.setAttribute('uv', new THREE.BufferAttribute(uv, 2)); g.setAttribute('normal', new THREE.BufferAttribute(nn, 3));
  return g;
}

export const ASSETS = {
  plane: { label: 'Tiled ground', slots: ['grass'], build: () => [{ slot: 0, geometry: at(box(8, 0.2, 8), 0, -0.1, 0) }] },
  wall: { label: 'Wall', slots: ['brick', 'blocks'], build: () => [
    { slot: 0, geometry: at(box(5, 2.5, 0.5), 0, 1.25, 0) },
    { slot: 1, geometry: at(box(5.3, 0.3, 0.8), 0, 2.65, 0) },
    { slot: 1, geometry: at(box(0.8, 3, 0.8), -2.9, 1.5, 0) }, { slot: 1, geometry: at(box(0.8, 3, 0.8), 2.9, 1.5, 0) }] },
  crate: { label: 'Crate', slots: ['crate'], build: () => [{ slot: 0, geometry: at(box(1.5, 1.5, 1.5, 1.5), 0, 0.75, 0) }] },
  barrel: { label: 'Barrel', slots: ['planks', 'metal'], rot: [true, false], build: () => [
    { slot: 0, geometry: at(cyl(0.55, 0.7, 0.8, 10, 4, 0.8), 0, 1.2, 0) }, { slot: 0, geometry: at(cyl(0.7, 0.55, 0.8, 10, 4, 0.8), 0, 0.4, 0) },
    { slot: 1, geometry: at(cyl(0.73, 0.73, 0.12, 10, 4, 0.12, true), 0, 0.8, 0) },
    { slot: 1, geometry: at(cyl(0.6, 0.63, 0.1, 10, 4, 0.1, true), 0, 1.5, 0) }, { slot: 1, geometry: at(cyl(0.63, 0.6, 0.1, 10, 4, 0.1, true), 0, 0.1, 0) }] },
  pillar: { label: 'Pillar', slots: ['blocks', 'tiles'], build: () => [
    { slot: 0, geometry: at(cyl(0.5, 0.5, 3, 8, 3, 3), 0, 1.8, 0) },
    { slot: 1, geometry: at(box(1.4, 0.3, 1.4), 0, 0.15, 0) }, { slot: 1, geometry: at(box(1.4, 0.3, 1.4), 0, 3.45, 0) }] },
  rock: { label: 'Rock', slots: ['rock'], build: (seed) => [
    { slot: 0, geometry: at(blob(1.1, seed, 1), 0, 0.6, 0) }, { slot: 0, geometry: at(blob(0.55, seed + 9, 1), 1.2, 0.3, 0.5) }] },
  tree: { label: 'Tree', slots: ['bark', 'grass'], build: (seed) => [
    { slot: 0, geometry: at(cyl(0.22, 0.34, 1.8, 6, 2, 1.8, true), 0, 0.9, 0) },
    { slot: 1, geometry: at(blob(1.25, seed, 1, 0.85, 0.2), 0, 2.5, 0) }, { slot: 1, geometry: at(blob(0.8, seed + 3, 1, 0.8, 0.2), 0.7, 2.0, 0.4) }] },
  pine: { label: 'Pine tree', slots: ['bark', 'grass'], build: () => [
    { slot: 0, geometry: at(cyl(0.2, 0.28, 1, 6, 2, 1, true), 0, 0.5, 0) },
    ...[0, 1, 2].map((i) => ({ slot: 1, geometry: at(cyl(0.02, 1.3 - i * 0.3, 1.4, 7, 5 - i, 1.4, true), 0, 1.4 + i * 0.85, 0) }))] },
  bush: { label: 'Bush (cutout cards)', slots: ['leaves'], double: true, build: () => [0, 1, 2].map((i) => ({ slot: 0, geometry: at(box(2, 1.5, 0.001, 2), 0, 0.75, 0, (i * Math.PI) / 3) })) },
  platform: { label: 'Floating island', slots: ['grass', 'dirt'], build: () => [
    { slot: 0, geometry: at(cyl(2.4, 2.4, 0.3, 8, 5, 0.3), 0, 1.35, 0) },
    { slot: 1, geometry: at(cyl(2.4, 1.2, 1.2, 8, 8, 1.2, true), 0, 0.6, 0) }, { slot: 1, geometry: at(cyl(1.2, 0.2, 0.9, 8, 4, 0.9, true), 0, -0.45, 0) }] },
  house: { label: 'House', slots: ['brick', 'shingles', 'planks'], build: () => {
    const roof = new THREE.BufferGeometry(), w = 2.0, d = 1.9, y0 = 2, y1 = 3.3, L = Math.hypot(w, y1 - y0);
    const P = [], U = [], q = (a, b, c, e, ua, ub, uc, ue) => { P.push(...a, ...b, ...c, ...a, ...c, ...e); U.push(...ua, ...ub, ...uc, ...ua, ...uc, ...ue); };
    q([-w, y0, d], [0, y1, d], [0, y1, -d], [-w, y0, -d], [0, 0], [0, L], [2 * d, L], [2 * d, 0]);
    q([w, y0, -d], [0, y1, -d], [0, y1, d], [w, y0, d], [0, 0], [0, L], [2 * d, L], [2 * d, 0]);
    roof.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); roof.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2)); roof.computeVertexNormals();
    const gable = (z, s) => { const g = new THREE.BufferGeometry(); const a = [-1.7 * s, y0, z], b = [1.7 * s, y0, z], c = [0, y0 + 1.1, z]; g.setAttribute('position', new THREE.Float32BufferAttribute([...a, ...b, ...c], 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute([0, 0, 3.4, 0, 1.7, 1.1], 2)); g.computeVertexNormals(); return g; };
    return [{ slot: 0, geometry: at(box(3.4, 2, 3.2), 0, 1, 0) }, { slot: 0, geometry: gable(1.6, 1) }, { slot: 0, geometry: gable(-1.6, -1) },
      { slot: 1, geometry: roof }, { slot: 2, geometry: at(box(0.8, 1.4, 0.08), 0, 0.7, 1.62) }];
  } },
  bridge: { label: 'Plank bridge', slots: ['planks', 'bark'], build: () => [
    { slot: 0, geometry: at(box(5, 0.15, 1.6), 0, 0.5, 0) },
    ...[-2.3, 2.3].flatMap((x) => [-0.75, 0.75].map((z) => ({ slot: 1, geometry: at(cyl(0.1, 0.1, 1.5, 5, 1, 1.5), x, 0.75, z) }))),
    ...[-0.75, 0.75].map((z) => ({ slot: 1, geometry: at(box(4.6, 0.1, 0.1), 0, 1.35, z) }))] },
};

/** Paint N64-style lighting into vertex colours: one directional light, ambient, and a darker base. */
export function bake(geometry, shade = 0.5, y0 = 0, y1 = 3) {
  const p = geometry.attributes.position, n = geometry.attributes.normal, col = new Float32Array(p.count * 3);
  const L = new THREE.Vector3(-0.45, 0.8, 0.4).normalize();
  for (let i = 0; i < p.count; i++) {
    const d = Math.max(0, n.getX(i) * L.x + n.getY(i) * L.y + n.getZ(i) * L.z);
    const ao = 0.55 + 0.45 * Math.min(1, Math.max(0, (p.getY(i) - y0) / Math.max(0.001, y1 - y0)));
    const lit = (1 - shade) + shade * (0.35 + 0.65 * d) * ao;
    col.set([lit, lit, lit * (1 - 0.08 * shade * (1 - d))], i * 3); // shadows lean slightly warm-to-cool
  }
  geometry.setAttribute('color', new THREE.BufferAttribute(col, 3));
  return geometry;
}
