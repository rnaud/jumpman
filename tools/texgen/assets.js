// Crude N64-style props. Each asset is a handful of primitives with tiling UVs and baked vertex colours
// (on the N64 most of the lighting is painted into the vertices, see ANALYSIS.md).
// build(seed) returns parts: { geometry, slot, double? } where slot indexes the asset's texture slots.
// Every solid is closed (no open undersides), and one texture repeat covers UNIT world units on every face
// unless a part deliberately maps the whole image once (doors, windows, capped cliff sides).
import * as THREE from 'three';
import { hash } from './texgen.js';

const UNIT = 1;

/** Box with tiling UVs. ru / rv: world units per repeat along each face's U and V. */
export function box(w, h, d, ru = UNIT, rv = ru) {
  const g = new THREE.BoxGeometry(w, h, d).toNonIndexed(), uv = g.attributes.uv, n = g.attributes.normal;
  for (let i = 0; i < uv.count; i++) {
    const ax = Math.abs(n.getX(i)), ay = Math.abs(n.getY(i));
    const su = ax > 0.5 ? d : w, sv = ay > 0.5 ? d : h;
    uv.setXY(i, (uv.getX(i) * su) / ru, (uv.getY(i) * sv) / rv);
  }
  return g;
}
/** Re-map UVs from position, so pieces that touch share one continuous pattern (steps, stacked blocks).
 *  ru, rv: units per repeat across and up; rd: units per repeat on top faces, front to back. */
export function mapWorld(g, ru = UNIT, rv = ru, rd = ru) {
  const p = g.attributes.position, n = g.attributes.normal, uv = g.attributes.uv;
  for (let i = 0; i < uv.count; i++) {
    const ax = Math.abs(n.getX(i)), ay = Math.abs(n.getY(i));
    if (ay > 0.5) uv.setXY(i, p.getX(i) / ru, -p.getZ(i) / rd); else if (ax > 0.5) uv.setXY(i, p.getZ(i) / ru, p.getY(i) / rv); else uv.setXY(i, p.getX(i) / ru, p.getY(i) / rv);
  }
  return g;
}
/** Cylinder / cone. ur, vr: repeats around and along the side. Caps tile at UNIT like everything else. */
export function cyl(rt, rb, h, seg, ur, vr, open = false) {
  const g = new THREE.CylinderGeometry(rt, rb, h, seg, 1, open).toNonIndexed(), uv = g.attributes.uv, n = g.attributes.normal, p = g.attributes.position;
  for (let i = 0; i < uv.count; i++) {
    if (Math.abs(n.getY(i)) < 0.9) uv.setXY(i, uv.getX(i) * ur, uv.getY(i) * vr);
    else uv.setXY(i, p.getX(i) / UNIT, p.getZ(i) / UNIT);
  }
  return g;
}
/** Flat card showing the whole texture once (doors, windows, cutout sprites). */
export const card = (w, h, ur = 1, vr = 1) => { const g = new THREE.PlaneGeometry(w, h).toNonIndexed(), uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * ur, uv.getY(i) * vr); return g; };
export const at = (g, x, y, z, ry = 0, rx = 0) => { if (rx) g.rotateX(rx); if (ry) g.rotateY(ry); g.translate(x, y, z); return g; };

/** Lumpy sphere with wrap-around UVs (no seams between faces). */
function blob(r, seed, detail = 1, squash = 0.75, rough = 0.28) {
  const g = new THREE.IcosahedronGeometry(1, detail), p = g.attributes.position, uv = new Float32Array(p.count * 2), nn = new Float32Array(p.count * 3);
  const v = new THREE.Vector3(), reps = Math.max(2, Math.round((2 * Math.PI * r) / UNIT / 1.5));
  for (let i = 0; i < p.count; i++) {
    v.fromBufferAttribute(p, i);
    const k = 1 + (hash(Math.round(v.x * 50), Math.round(v.y * 50) * 7 + Math.round(v.z * 50) * 131, seed) - 0.5) * 2 * rough;
    uv.set([(Math.atan2(v.z, v.x) / (2 * Math.PI) + 0.5) * reps, (Math.asin(Math.max(-1, Math.min(1, v.y))) / Math.PI + 0.5) * Math.max(1, Math.round(reps / 2))], i * 2);
    v.multiplyScalar(r * k); v.y *= squash; p.setXYZ(i, v.x, v.y, v.z);
    const n = v.clone().normalize(); nn.set([n.x, n.y, n.z], i * 3);
  }
  for (let i = 0; i < p.count; i += 3) { // triangles that cross the wrap-around line
    const us = [uv[i * 2], uv[i * 2 + 2], uv[i * 2 + 4]], mx = Math.max(...us);
    for (let k = 0; k < 3; k++) if (mx - us[k] > reps / 2) uv[(i + k) * 2] += reps;
  }
  g.setAttribute('uv', new THREE.BufferAttribute(uv, 2)); g.setAttribute('normal', new THREE.BufferAttribute(nn, 3));
  return g;
}

/** Closed gable roof with eaves: ridge along Z, centred on x = 0. Returns the two slabs. */
function gableRoof(halfW, depth, wallTop, rise, over = 0.3, thick = 0.14) {
  const th = Math.atan2(rise, halfW), run = halfW + over, L = run / Math.cos(th), len = depth + 2 * over;
  return [1, -1].map((s) => {
    const g = box(len, thick, L); // U along the ridge, V down the slope
    g.rotateX(th); g.rotateY((s * Math.PI) / 2);
    g.translate((s * run) / 2, wallTop + rise - (run / 2) * Math.tan(th) + thick * 0.6, 0);
    return g;
  });
}
function gable(halfW, y0, rise, z, s) {
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute([-halfW * s, y0, z, halfW * s, y0, z, 0, y0 + rise, z], 3));
  g.setAttribute('uv', new THREE.Float32BufferAttribute([0, y0, 2 * halfW, y0, halfW, y0 + rise], 2)); g.computeVertexNormals();
  return g;
}

export const ASSETS = {
  plane: { label: 'Tiled ground', slots: ['grass'], build: () => [{ slot: 0, geometry: at(box(8, 0.2, 8), 0, -0.1, 0) }] },
  wall: { label: 'Wall', slots: ['brick', 'blocks'], build: () => [
    { slot: 0, geometry: at(box(5, 2.5, 0.5), 0, 1.25, 0) },
    { slot: 1, geometry: at(box(5.3, 0.3, 0.8), 0, 2.65, 0) },
    { slot: 1, geometry: at(box(0.8, 3, 0.8), -2.9, 1.5, 0) }, { slot: 1, geometry: at(box(0.8, 3, 0.8), 2.9, 1.5, 0) }] },
  cliff: { label: 'Cliff with grass cap', slots: [{ material: 'rock', overlay: 'grasstop', overlayAmount: 0.45 }, 'grass', 'rock'], build: () => [
    { slot: 0, geometry: at(box(6, 2, 2, 2, 2), 0, 1, 0) }, { slot: 1, geometry: at(box(6.02, 0.06, 2.02), 0, 2.02, 0) }, { slot: 2, geometry: at(box(6.02, 0.06, 2.02), 0, -0.02, 0) }] },
  stairs: { label: 'Stairs', slots: ['blocks'], // one course of blocks per step: risers and treads each show exactly one row, and the sides line up with them
    build: () => [0, 1, 2, 3, 4].map((i) => ({ slot: 0, geometry: mapWorld(at(box(2.4, 0.3 * (i + 1), 0.5), 0, 0.15 * (i + 1), 1 - 0.5 * i), 1.2, 0.6, 1) })) },
  crate: { label: 'Crate', slots: ['crate'], build: () => [{ slot: 0, geometry: at(box(1.5, 1.5, 1.5, 1.5), 0, 0.75, 0) }] },
  barrel: { label: 'Barrel', slots: [{ material: 'planks', rot: true }, 'metal'], build: () => [
    { slot: 0, geometry: at(cyl(0.55, 0.7, 0.8, 10, 4, 0.8), 0, 1.2, 0) }, { slot: 0, geometry: at(cyl(0.7, 0.55, 0.8, 10, 4, 0.8), 0, 0.4, 0) },
    { slot: 1, geometry: at(cyl(0.73, 0.73, 0.12, 10, 4, 0.12, true), 0, 0.8, 0) },
    { slot: 1, geometry: at(cyl(0.6, 0.63, 0.1, 10, 4, 0.1, true), 0, 1.5, 0) }, { slot: 1, geometry: at(cyl(0.63, 0.6, 0.1, 10, 4, 0.1, true), 0, 0.1, 0) }] },
  pillar: { label: 'Pillar', slots: ['blocks', 'tiles'], build: () => [
    { slot: 0, geometry: at(cyl(0.5, 0.5, 3, 8, 3, 3), 0, 1.8, 0) },
    { slot: 1, geometry: at(box(1.4, 0.3, 1.4), 0, 0.15, 0) }, { slot: 1, geometry: at(box(1.4, 0.3, 1.4), 0, 3.45, 0) }] },
  rock: { label: 'Rock', slots: ['rock'], build: (seed) => [
    { slot: 0, geometry: at(blob(1.1, seed, 0, 0.75, 0.2), 0, 0.6, 0) }, { slot: 0, geometry: at(blob(0.55, seed + 9, 0, 0.75, 0.2), 1.2, 0.3, 0.5) }] },
  tree: { label: 'Tree', slots: ['bark', 'grass'], build: (seed) => [
    { slot: 0, geometry: at(cyl(0.22, 0.34, 1.8, 5, 2, 1.8), 0, 0.9, 0) },
    { slot: 1, geometry: at(blob(1.3, seed, 0, 0.85, 0.14), 0, 2.5, 0) }, { slot: 1, geometry: at(blob(0.85, seed + 3, 0, 0.8, 0.14), 0.8, 2.0, 0.4) }] },
  pine: { label: 'Pine tree', slots: ['bark', 'grass'], build: () => [
    { slot: 0, geometry: at(cyl(0.2, 0.28, 1, 5, 2, 1), 0, 0.5, 0) },
    ...[0, 1, 2].map((i) => ({ slot: 1, geometry: at(cyl(0.02, 1.3 - i * 0.3, 1.4, 6, 5 - i, 1.4), 0, 1.4 + i * 0.85, 0) }))] },
  bush: { label: 'Bush (cutout cards)', slots: ['fern'], build: () => [0, 1, 2].map((i) => ({ slot: 0, double: true, geometry: at(card(2, 2), 0, 1, 0, (i * Math.PI) / 3) })) },
  fence: { label: 'Fence', slots: ['picket', { material: 'planks', rot: true }], build: () => [
    ...[-2, 0, 2].map((x) => ({ slot: 0, double: true, geometry: at(card(2, 1.2, 2, 1), x, 0.6, 0) })),
    ...[-3, -1, 1, 3].map((x) => ({ slot: 1, geometry: at(box(0.16, 1.35, 0.16), x, 0.675, 0) }))] },
  platform: { label: 'Floating island', slots: ['grass', { material: 'dirt', overlay: 'grasstop', overlayAmount: 0.4 }, 'rock'], build: () => [
    { slot: 0, geometry: at(cyl(2.4, 2.4, 0.1, 10, 5, 0.1), 0, 1.25, 0) },
    { slot: 1, geometry: at(cyl(2.4, 1.5, 1.2, 10, 8, 1, true), 0, 0.6, 0) }, { slot: 2, geometry: at(cyl(1.5, 0.15, 1.1, 10, 5, 1), 0, -0.55, 0) }] },
  house: { label: 'House', slots: ['brick', 'shingles', 'door', 'window'], build: () => [
    { slot: 0, geometry: at(box(3.4, 2, 3.2), 0, 1, 0) }, { slot: 0, geometry: gable(1.7, 2, 1.1, 1.6, 1) }, { slot: 0, geometry: gable(1.7, 2, 1.1, -1.6, -1) },
    ...gableRoof(1.7, 3.2, 2, 1.1).map((geometry) => ({ slot: 1, geometry })),
    { slot: 2, geometry: at(card(0.9, 1.5), 0, 0.75, 1.615) },
    { slot: 3, geometry: at(card(0.7, 0.7), -1.1, 1.25, 1.615) }, { slot: 3, geometry: at(card(0.7, 0.7), 1.1, 1.25, 1.615) },
    { slot: 3, geometry: at(card(0.7, 0.7), 1.715, 1.25, 0, Math.PI / 2) }, { slot: 3, geometry: at(card(0.7, 0.7), -1.715, 1.25, 0, -Math.PI / 2) }] },
  tower: { label: 'Tower', slots: ['blocks', 'shingles', 'door', 'window'], build: () => [
    { slot: 0, geometry: at(cyl(1.2, 1.3, 4, 12, 8, 4), 0, 2, 0) },
    { slot: 1, geometry: at(cyl(0.03, 1.65, 1.8, 12, 10, 2), 0, 4.9, 0) },
    { slot: 2, geometry: at(card(0.8, 1.4), 0, 0.7, 1.3) },
    ...[0, 1, 2, 3].map((i) => ({ slot: 3, geometry: at(at(card(0.55, 0.7), 0, 3, 1.235), 0, 0, 0, (i * Math.PI) / 2 + Math.PI / 4) }))] },
  well: { label: 'Well', slots: ['cobble', 'thatch', { material: 'planks', rot: true }, 'water'], build: () => [
    { slot: 0, geometry: at(cyl(0.95, 0.95, 0.8, 10, 6, 0.8), 0, 0.4, 0) },
    { slot: 3, geometry: at(cyl(0.72, 0.72, 0.02, 10, 1, 1), 0, 0.81, 0) },
    { slot: 2, geometry: at(box(0.14, 2.1, 0.14), -0.85, 1.05, 0) }, { slot: 2, geometry: at(box(0.14, 2.1, 0.14), 0.85, 1.05, 0) },
    ...gableRoof(0.95, 1.2, 2.0, 0.6, 0.2, 0.1).map((geometry) => ({ slot: 1, geometry }))] },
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
    col.set([lit, lit, lit * (1 - 0.08 * shade * (1 - d))], i * 3); // shadows lean slightly warm
  }
  geometry.setAttribute('color', new THREE.BufferAttribute(col, 3));
  return geometry;
}
