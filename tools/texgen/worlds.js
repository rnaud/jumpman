// Test worlds: small scenes assembled from the props in assets.js and the generated textures, to judge how the
// pieces look together. A world is just a big asset: its slots are every distinct texture it uses, so each one
// stays editable in the viewer, and the whole scene exports as one GLB.
import * as THREE from 'three';
import { ASSETS, bake, box, cyl, card, at } from './assets.js';
import { hash, util } from './texgen.js';

const { sstep } = util;
const NO_AO = [-1e6, -1e6 + 1];

function world(def) {
  const run = (seed, shade) => {
    const parts = [], specs = [], keys = [];
    const tex = (spec) => { const s = typeof spec === 'string' ? { material: spec } : spec, k = JSON.stringify(s); let i = keys.indexOf(k); if (i < 0) { keys.push(k); specs.push(s); i = keys.length - 1; } return i; };
    let n = 0;
    const api = {
      seed, rnd: (i) => hash(i, 77, seed),
      /** Add raw geometry with a texture. opt.ao: [y0, y1] range for the darker base, opt.double for cutouts. */
      add(geometry, spec, opt = {}) {
        geometry.computeBoundingBox(); const b = geometry.boundingBox, ao = opt.ao || [b.min.y, b.max.y];
        bake(geometry, shade, ao[0], ao[1]); parts.push({ geometry, slot: tex(spec), double: !!opt.double, baked: true });
      },
      /** Place a prop from assets.js. over: { slotIndex: texture spec } replaces its default textures. */
      put(name, x, y, z, ry = 0, s = 1, over = {}) {
        const a = ASSETS[name], ps = a.build(seed + n++ * 13), bb = new THREE.Box3();
        for (const p of ps) { p.geometry.computeBoundingBox(); bb.union(p.geometry.boundingBox); }
        for (const p of ps) {
          const g = p.geometry; g.scale(s, s, s); g.rotateY(ry); g.translate(x, y, z);
          bake(g, shade, y + bb.min.y * s, y + bb.max.y * s);
          parts.push({ geometry: g, slot: tex(over[p.slot] ?? a.slots[p.slot]), double: !!p.double, baked: true });
        }
      },
      /** Height-field ground. Vertex colours get the blotchy hand-painted variation N64 terrain has. */
      terrain(size, seg, hf, spec, rep = 2) {
        const g = new THREE.PlaneGeometry(size, size, seg, seg); g.rotateX(-Math.PI / 2);
        const p = g.attributes.position, uv = g.attributes.uv;
        for (let i = 0; i < p.count; i++) { p.setY(i, hf(p.getX(i), p.getZ(i))); uv.setXY(i, p.getX(i) / rep, p.getZ(i) / rep); }
        g.computeVertexNormals(); bake(g, shade, ...NO_AO);
        const c = g.attributes.color;
        for (let i = 0; i < c.count; i++) { const k = 1 - shade * 0.3 * hash(Math.round(p.getX(i) * 3), Math.round(p.getZ(i) * 3), seed + 5); c.setXYZ(i, c.getX(i) * k, c.getY(i) * k, c.getZ(i) * k); }
        parts.push({ geometry: g, slot: tex(spec), baked: true });
      },
      /** Flat patch lying on the ground (pond, path square, carpet). */
      flat(x, y, z, w, d, spec, rep = 2) { const g = at(box(w, 0.04, d, rep), x, y, z); bake(g, shade * 0.3, ...NO_AO); parts.push({ geometry: g, slot: tex(spec), baked: true }); },
      /** Path strip that follows the ground. pts: [[x, z], ...] */
      ribbon(pts, width, hf, spec, rep = 2) {
        const P = [], U = []; let len = 0;
        const side = (i) => { const a = pts[Math.max(0, i - 1)], b = pts[Math.min(pts.length - 1, i + 1)], dx = b[0] - a[0], dz = b[1] - a[1], l = Math.hypot(dx, dz) || 1; return [(-dz / l) * width / 2, (dx / l) * width / 2]; };
        for (let i = 0; i < pts.length - 1; i++) {
          const a = pts[i], b = pts[i + 1], sa = side(i), sb = side(i + 1), l = Math.hypot(b[0] - a[0], b[1] - a[1]);
          const v = (q, s, k) => [q[0] + s[0] * k, hf(q[0] + s[0] * k, q[1] + s[1] * k) + 0.05, q[1] + s[1] * k];
          const a0 = v(a, sa, -1), a1 = v(a, sa, 1), b0 = v(b, sb, -1), b1 = v(b, sb, 1), va = len / rep, vb = (len + l) / rep, w = width / rep;
          P.push(...a0, ...a1, ...b1, ...a0, ...b1, ...b0); U.push(0, va, w, va, w, vb, 0, va, w, vb, 0, vb); len += l;
        }
        const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2)); g.computeVertexNormals();
        bake(g, shade * 0.3, ...NO_AO); parts.push({ geometry: g, slot: tex(spec), double: true, baked: true });
      },
    };
    def.build(api);
    return { parts, specs };
  };
  return { label: def.label, world: true, style: def.style, sky: def.sky, fog: def.fog, view: def.view, spawn: def.spawn, get slots() { return this._slots || (this._slots = run(1, 0.5).specs); }, build: (seed, shade) => run(seed, shade).parts };
}

const subdivide = (pts, n = 4) => pts.flatMap((p, i) => (i === pts.length - 1 ? [p] : Array.from({ length: n }, (_, k) => [p[0] + ((pts[i + 1][0] - p[0]) * k) / n, p[1] + ((pts[i + 1][1] - p[1]) * k) / n])));

export const WORLDS = {
  village: world({
    label: 'Village green', style: 'sm64', sky: 0x7db4e8, fog: [30, 90], view: [[17, 9, 21], [0, 1, 0]], spawn: [2, 6, 0.3],
    build(w) {
      const hf = (x, z) => sstep(9, 20, Math.hypot(x, z)) * (1.5 * Math.sin(x * 0.2 + 1) * Math.cos(z * 0.18) + 0.8 * Math.sin(x * 0.33 + z * 0.27) + 0.7);
      w.terrain(60, 30, hf, 'grass');
      w.ribbon(subdivide([[-24, 3], [-12, 1.5], [-3, 3.5], [6, 1.5], [14, -1], [24, -4]]), 2.2, hf, 'gravel');
      w.ribbon(subdivide([[-3, 3.5], [-1, 1.5]], 2), 1.6, hf, 'gravel');
      w.put('well', 0, 0, -0.5);
      w.put('house', -6, 0, -5.5, 0.3);
      w.put('house', 6.5, 0, -6, -0.4, 1, { 0: 'plaster', 1: 'thatch' });
      w.put('house', 5, 0, 8.5, Math.PI + 0.2, 1, { 0: 'blocks' });
      w.put('fence', -7, 0, 6.5, 0.1); w.put('fence', -1, 0, 7.2, 0.12);
      w.flat(-4, 0.03, 9.5, 6, 3.5, 'flowers');
      w.put('crate', -3.4, 0, -3.4, 0.5, 0.7); w.put('barrel', -2.4, 0, -4.2, 0, 0.75); w.put('barrel', 8.8, 0, -3.4, 0, 0.75);
      w.flat(13, 0.04, 5.5, 6, 5, 'water'); w.put('bridge', 13, -0.25, 5.5, 0.0, 1.15);
      for (let i = 0; i < 18; i++) { const a = (i / 18) * Math.PI * 2 + w.rnd(i) * 0.3, r = 15 + w.rnd(i + 40) * 9, x = Math.cos(a) * r, z = Math.sin(a) * r; if (Math.abs(z - 1) < 3 && Math.abs(x) > 10) continue; w.put(i % 3 ? 'tree' : 'pine', x, hf(x, z) - 0.05, z, w.rnd(i + 80) * 6, 0.9 + w.rnd(i + 120) * 0.6); }
      for (let i = 0; i < 7; i++) { const x = -12 + w.rnd(i + 200) * 24, z = -12 + w.rnd(i + 210) * 24; if (Math.hypot(x, z) < 4) continue; w.put(i % 2 ? 'bush' : 'rock', x, hf(x, z), z, w.rnd(i) * 6, i % 2 ? 0.8 : 0.5); }
      for (const x of [-12, -6, 0, 6, 12]) w.put('cliff', x, hf(x, -21) - 0.3, -21, 0, 1, { 0: { material: 'rock', overlay: 'grasstop', overlayAmount: 0.45 } });
    },
  }),
  castle: world({
    label: 'Castle ruins', style: 'oot', sky: 0x9aa7b8, fog: [22, 70], view: [[16, 11, 24], [0, 1.5, -1]], spawn: [0, 17, 0],
    build(w) {
      const hf = (x, z) => sstep(16, 26, Math.max(Math.abs(x), Math.abs(z))) * (1.2 * Math.sin(x * 0.25) * Math.cos(z * 0.2) + 0.5);
      w.terrain(70, 28, hf, 'grass');
      w.flat(0, 0.03, 0, 25, 25, 'flagstone');
      const mossy = { 0: { material: 'blocks', overlay: 'moss', overlayAmount: 0.6 } }, viny = { 0: { material: 'brick', overlay: 'cracks', overlayAmount: 0.6 } };
      for (let s = 0; s < 4; s++) for (const o of [-7.4, 0, 7.4]) {
        if (s === 0 && o === 0) continue; // the gate
        const a = (s * Math.PI) / 2, c = Math.cos(a), sn = Math.sin(a);
        w.put('wall', o * c + 12 * sn, 0, 12 * c - o * sn, a, 1.12, (s + Math.round(o)) % 2 ? mossy : viny);
      }
      // capped and hanging textures do not repeat vertically, so they go on cards mapped once top to bottom
      for (const [x, z, ry] of [[-7.4, -11.68, 0], [7.4, 11.68, Math.PI], [-11.68, 0, Math.PI / 2], [11.68, 7.4, -Math.PI / 2]]) w.add(at(card(5.4, 2.7, 2, 1), x, 1.45, z, ry), 'vines', { double: true });
      for (const [x, z] of [[-12, -12], [12, -12], [-12, 12], [12, 12]]) w.put('tower', x, 0, z, Math.atan2(-x, -z), 1.25);
      w.add(at(card(5.2, 2.6, 2, 1), 0, 1.3, 12), 'bars', { double: true });
      w.add(at(box(6.5, 0.6, 1), 0, 3.1, 12), 'trim');
      w.add(at(box(9, 1.5, 6), 0, 0.75, -8), 'blocks'); w.put('stairs', 0, 0, -3.75, 0, 1);
      w.flat(0, 1.52, -8, 2.2, 5, 'carpet', 1.1);
      for (const x of [-3.4, 3.4]) for (const z of [-9.8, -6.4]) w.put('pillar', x, 1.5, z, 0, 0.8, { 0: 'marble', 1: 'carved' });
      w.add(at(box(2, 2, 2, 2), 5.5, 1, 4), 'carved'); w.add(at(box(2.3, 0.5, 2.3), 5.5, 2.25, 4), 'glyphs');
      w.put('well', -6, 0, 4, 0.4, 0.9, { 0: { material: 'cobble', overlay: 'moss' }, 1: 'shingles' });
      w.put('crate', -8.5, 0, -3, 0.2, 0.7); w.put('crate', -7.3, 0, -3.6, 0.9, 0.55); w.put('barrel', -8.4, 0, -1.6, 0, 0.7);
      w.put('pillar', 3, 0, 8, 0, 0.9); w.put('pillar', -3, 0, 8, 0, 0.9); w.put('rock', 8, 0, -2, 1, 0.6);
      for (let i = 0; i < 14; i++) { const a = (i / 14) * Math.PI * 2 + 0.2, r = 21 + w.rnd(i) * 8, x = Math.cos(a) * r, z = Math.sin(a) * r; w.put(i % 2 ? 'tree' : 'pine', x, hf(x, z) - 0.05, z, w.rnd(i + 9) * 6, 1 + w.rnd(i + 30) * 0.7); }
    },
  }),
  snow: world({
    label: 'Snow peak', style: 'bk', sky: 0xa9c4e6, fog: [18, 75], view: [[18, 10, 20], [0, 1.5, 0]], spawn: [0, 11, 0],
    build(w) {
      const flatten = (x, z) => sstep(4, 9, Math.hypot(x - 4, z - 3)) * sstep(3, 7, Math.hypot(x + 7, z + 4));
      const hf = (x, z) => flatten(x, z) * (2.2 * Math.sin(x * 0.16 + 2) * Math.cos(z * 0.2) + 1.2 * Math.sin(x * 0.3 - z * 0.25) + 1.4) + sstep(14, 28, -z) * 5;
      const snowcap = (material, amount = 0.6) => ({ material, overlay: 'snowtop', overlayAmount: amount });
      w.terrain(64, 32, hf, 'snow');
      w.flat(4, 0.04, 3, 8, 6.5, 'ice');
      w.put('house', -7, 0, -4, 0.5, 1, { 0: { material: 'planks' }, 1: snowcap('shingles', 0.8) });
      w.put('fence', -6, hf(-6, 2.5), 2.5, 0.3); w.put('bridge', 4, -0.2, 3, 0.4, 1.2);
      w.put('crate', -4.2, 0, -1.4, 0.3, 0.65); w.put('barrel', -9.6, 0, -1.6, 0, 0.75);
      for (let i = 0; i < 20; i++) { const a = (i / 20) * Math.PI * 2 + w.rnd(i) * 0.25, r = 11 + w.rnd(i + 40) * 12, x = Math.cos(a) * r, z = Math.sin(a) * r; if (Math.hypot(x - 4, z - 3) < 6 || Math.hypot(x + 7, z + 4) < 5) continue; w.put('pine', x, hf(x, z) - 0.05, z, w.rnd(i + 80) * 6, 1 + w.rnd(i + 120) * 0.8, { 1: snowcap('grass', 0.7) }); }
      for (let i = 0; i < 5; i++) { const x = -3 + w.rnd(i + 300) * 16, z = 8 + w.rnd(i + 310) * 8; w.put('rock', x, hf(x, z), z, w.rnd(i) * 6, 0.8 + w.rnd(i + 5), { 0: i % 2 ? 'crystal' : 'rock' }); }
      for (const x of [-15, -9, -3, 3, 9, 15]) w.put('cliff', x, hf(x, -13) - 0.2, -13, 0, 1.15, { 0: snowcap('rock', 0.5), 1: 'snow' });
    },
  }),
  foundry: world({
    label: 'Lava foundry', style: 'bk', sky: 0x2a1410, fog: [16, 60], view: [[17, 11, 20], [0, 1.5, 0]], spawn: [0, 1.5, 0],
    build(w) {
      w.flat(0, 0, 0, 70, 70, 'lava', 3);
      const deck = (x, z, sx, sz, h = 1.2) => { w.add(at(box(sx, h, sz), x, h / 2, z), 'panel'); w.add(at(box(sx + 0.2, 0.25, sz + 0.2), x, h - 0.2, z), 'hazard'); w.add(at(box(sx - 0.3, 0.06, sz - 0.3), x, h + 0.02, z), 'metal', { ao: NO_AO }); };
      deck(0, 0, 8, 8); deck(-11, -2, 6, 6); deck(10.5, 3, 6, 7); deck(0, -11, 7, 5, 2);
      const steel = { 0: 'corrugated', 1: 'metal' };
      w.put('bridge', -6, 0.75, -1, 0, 0.85, steel); w.put('bridge', 5.8, 0.75, 1.5, 0, 0.85, steel);
      for (let i = 0; i < 4; i++) { const h = 1.2 + 0.2 * (i + 1); w.add(at(box(2.4, h, 1.14), 0, h / 2, -4.56 - i * 1.125), 'metal'); } // steps from the main deck up to the high one
      w.add(at(card(8, 1.1, 4, 1), 0, 1.75, 4), 'lattice', { double: true });
      w.add(at(card(6, 1.1, 3, 1), -11, 1.75, -5), 'grate', { double: true });
      w.add(at(card(7, 1.1, 3.5, 1), 13.5, 1.75, 3, Math.PI / 2), 'lattice', { double: true });
      for (const [x, z] of [[-3.3, -3.3], [3.3, -3.3], [-3.3, 3.3], [3.3, 3.3]]) w.put('pillar', x, 1.2, z, 0, 0.7, { 0: 'corrugated', 1: 'panel' });
      w.put('tower', -11, 1.2, -2.5, 0, 0.9, { 0: 'corrugated', 1: 'metal', 2: 'door', 3: 'nightwindows' });
      w.put('tower', 0, 2, -11.5, 0, 0.8, { 0: 'panel', 1: 'hazard', 2: 'door', 3: 'nightwindows' });
      w.put('crate', 9, 1.2, 1.5, 0.3, 0.8); w.put('crate', 10.4, 1.2, 0.9, 1, 0.6); w.put('barrel', 12, 1.2, 4.6, 0, 0.8, steel); w.put('barrel', 2.4, 1.2, 2.4, 0, 0.8, steel);
      const crust = { material: 'rock', overlay: 'cracks', overlayAmount: 0.8 };
      for (let i = 0; i < 9; i++) { const a = (i / 9) * Math.PI * 2 + 0.4, r = 16 + w.rnd(i) * 7; w.put('rock', Math.cos(a) * r, -0.2, Math.sin(a) * r, w.rnd(i + 3) * 6, 1.6 + w.rnd(i + 9) * 1.6, { 0: crust }); }
      for (const x of [-18, -12, -6, 0, 6, 12, 18]) w.add(at(box(6, 7, 3, 3), x, 3.5, -19 - Math.abs(x) * 0.15), crust);
      w.add(at(cyl(0.5, 0.5, 30, 8, 3, 15), 0, 3.6, -15, 0, 0), 'metal');
    },
  }),
};
