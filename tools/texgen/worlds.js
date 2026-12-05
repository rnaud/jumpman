// Test worlds: small scenes assembled from the props in assets.js and the generated textures, to judge how the
// pieces look together. A world is just a big asset: its slots are every distinct texture it uses, so each one
// stays editable in the viewer, and the whole scene exports as one GLB.
import * as THREE from 'three';
import { ASSETS, bake, box, cyl, card, at, mapWorld } from './assets.js';
import './props2.js';
import { CHARACTERS } from './characters.js';
import { hash, util, MATERIALS, OVERLAYS } from './texgen.js';

const { sstep } = util;
const NO_AO = [-1e6, -1e6 + 1];

const BIG = new Set(['house', 'tower', 'wall', 'bridge', 'cliff', 'pillar', 'stairs', 'platform', 'well']);
const SHADOWED = new Set(['tree', 'pine', 'rock', 'crate', 'barrel', 'well', 'sign', 'lamp', 'torch', 'chest', 'treecard', 'pickup', 'pillar', 'gravestone', 'bench', 'stall', 'pipe', 'block']);
const TALL = new Set(['tree', 'pine', 'treecard']);
/** Round dark disc under a prop: the N64's stand-in for a real shadow. Vertex colour = how much light gets through. */
export function blobShadow(x, y, z, r, seg = 8) {
  const P = [], C = [];
  for (let i = 0; i < seg; i++) { const a0 = (i / seg) * Math.PI * 2, a1 = ((i + 1) / seg) * Math.PI * 2; P.push(x, y, z, x + Math.sin(a0) * r, y, z + Math.cos(a0) * r, x + Math.sin(a1) * r, y, z + Math.cos(a1) * r); C.push(0.45, 0.45, 0.5, 1, 1, 1, 1, 1, 1); }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); g.setAttribute('color', new THREE.Float32BufferAttribute(C, 3));
  return g;
}
const tiles = (spec) => { const s = typeof spec === 'string' ? { material: spec } : spec, m = MATERIALS[s.material]; return m.tile !== false && m.tileV !== false && !m.cutout && !(s.overlay && OVERLAYS[s.overlay]?.tileV === false); };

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
        const a = ASSETS[name] || CHARACTERS[name], ps = a.build(seed + n++ * 13), bb = new THREE.Box3();
        for (const p of ps) { p.geometry.computeBoundingBox(); bb.union(p.geometry.boundingBox); }
        for (const p of ps) {
          const g = p.geometry, spec = over[p.slot] ?? a.slots[p.slot], part = { geometry: g, slot: tex(spec), double: !!p.double, baked: true };
          g.scale(s, s, s);
          if (p.pivot) { // turning parts (sprites, limbs) keep their own position and are not rotated into the mesh
            const c = Math.cos(ry), sn = Math.sin(ry), [px, py, pz] = p.pivot.map((v) => v * s);
            g.translate(-px, -py, -pz); bake(g, shade, bb.min.y * s - py, bb.max.y * s - py);
            if (a.character) part.lit = true;
            Object.assign(part, { pos: [x + px * c + pz * sn, y + py, z - px * sn + pz * c], ry, billboard: p.billboard, bob: p.bob, anim: p.anim, nonsolid: true });
          } else {
            g.rotateY(ry); g.translate(x, y, z); bake(g, shade, y + bb.min.y * s, y + bb.max.y * s);
            if (a.character) { part.nonsolid = true; part.lit = true; }
            if (BIG.has(name) && tiles(spec)) { const uv = g.attributes.uv, k = def.texScale ?? 0.5; for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * k, uv.getY(i) * k); } // buildings use big texels, as level geometry does
          }
          parts.push(part);
        }
        if (SHADOWED.has(name) || a.character) parts.push({ shadow: true, geometry: blobShadow(x, y + 0.05, z, Math.max(0.35, 0.5 * Math.max(bb.max.x - bb.min.x, bb.max.z - bb.min.z) * s * (TALL.has(name) ? 0.55 : 1))) });
      },
      /** Painted backdrop all round the level: a cylinder that follows the camera. */
      sky(spec) { // a dome, so it also covers straight up: the picture runs from just below the horizon to about 50 degrees, and its top colour carries on to the zenith
        const g = new THREE.SphereGeometry(190, 16, 10).toNonIndexed(), p = g.attributes.position, uv = g.attributes.uv;
        for (let i = 0; i < p.count; i++) uv.setXY(i, uv.getX(i) * 4, (Math.asin(Math.max(-1, Math.min(1, p.getY(i) / 190))) + 0.2) / 1.05);
        parts.push({ sky: true, slot: tex(spec), geometry: bake(g, 0, ...NO_AO), double: true, baked: true, nonsolid: true });
      },
      /** Stepped ground the way the games build it: flat shelves joined by vertical cliffs, made of big polygons.
       *  map: square grid of digits (shelf number, row = z, column = x), '.' = no ground. heights[n] = height of shelf n.
       *  ramps: [[column, row, 'N'|'E'|'S'|'W']] tilts that cell up to its neighbour on that side.
       *  top(level) and cliff(level) give the textures; rep = world units per texture repeat; jitter bends the grid. */
      terraces({ map, cell = 5, heights, ramps = [], top, cliff, rep = 4, jitter = 0, base = -1, blend = null }) {
        const rows = map.trim().split(/\s+/), N = rows.length; for (const r of rows) if (r.length !== N) throw new Error('terrace map must be square: ' + r);
        const lv = (i, j) => (i < 0 || j < 0 || i >= N || j >= N || rows[j][i] === '.' ? null : +rows[j][i]);
        const vx = (i, j) => { const e = i <= 0 || j <= 0 || i >= N || j >= N ? 0 : jitter; return [(i - N / 2 + (hash(i, j, seed + 31) - 0.5) * e) * cell, (j - N / 2 + (hash(i, j, seed + 47) - 0.5) * e) * cell]; };
        const SIDE = { N: [0, -1, 0, 1, 3, 2], E: [1, 0, 1, 2, 0, 3], S: [0, 1, 2, 3, 1, 0], W: [-1, 0, 3, 0, 2, 1] }, CORNER = [[0, 0], [1, 0], [1, 1], [0, 1]];
        const rmp = {}; for (const [i, j, d] of ramps) rmp[i + ',' + j] = d;
        const H = (i, j) => { const l = lv(i, j); if (l === null) return null; const h = heights[l], c = [h, h, h, h], d = rmp[i + ',' + j]; if (d) { const [di, dj, a, b] = SIDE[d]; c[a] = c[b] = heights[lv(i + di, j + dj)]; } return c; };
        const bins = {}, bin = (spec, spec2) => { const k = tex(spec) + (spec2 ? '|' + tex(spec2) : ''); return bins[k] || (bins[k] = { P: [], U: [], K: [], M: [] }); };
        const pick = (f, l) => (typeof f === 'function' ? f(l) : f);
        for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
          const h = H(i, j); if (!h) continue;
          const l = lv(i, j), q = CORNER.map(([a, b], k) => { const [x, z] = vx(i + a, j + b); return [x, h[k], z]; }), t = bin(pick(top, l));
          // painted shadow at the foot of any taller neighbour, plus blotchy variation
          const k = CORNER.map(([a, b], c) => { let tall = 0; for (const [di, dj] of [[-1, -1], [0, -1], [-1, 0], [0, 0]]) { const o = H(i + a + di, j + b + dj); if (o && Math.max(...o) > h[c] + 0.6) tall = 1; } return (1 - shade * 0.5 * tall) * (1 - shade * 0.22 * hash(i + a, j + b, seed + 5)); });
          // a second ground texture faded in by a per-corner amount (paths, worn patches): the games blend at the vertices
          const lerp = (a, b, f) => a + (b - a) * f, pt = (s, tt) => [0, 1, 2].map((n) => lerp(lerp(q[0][n], q[1][n], s), lerp(q[3][n], q[2][n], s), tt)), kk = (s, tt) => lerp(lerp(k[0], k[1], s), lerp(k[3], k[2], s), tt);
          const bm = blend ? [0, 0.5, 1].map((tt) => [0, 0.5, 1].map((s) => { const p = pt(s, tt); return blend.at(p[0], p[2]); })) : null;
          if (bm && bm.flat().some((v) => v > 0.02)) {
            const tb = bin(pick(top, l), blend.spec);
            for (let b = 0; b < 2; b++) for (let a = 0; a < 2; a++) for (const [da, db] of [[0, 0], [0, 1], [1, 1], [0, 0], [1, 1], [1, 0]]) { const s = (a + da) / 2, tt = (b + db) / 2, p = pt(s, tt); tb.P.push(...p); tb.U.push(p[0] / rep, p[2] / rep); tb.K.push(kk(s, tt)); tb.M.push(bm[b + db][a + da]); }
          } else for (const c of [0, 3, 2, 0, 2, 1]) { t.P.push(...q[c]); t.U.push(q[c][0] / rep, q[c][2] / rep); t.K.push(k[c]); }
          for (const [di, dj, a, b, oa, ob] of Object.values(SIDE)) {
            const inside = i + di >= 0 && j + dj >= 0 && i + di < N && j + dj < N; if (!inside) continue; // no wall at the edge of the world
            const o = H(i + di, j + dj), lo = o ? [o[oa], o[ob]] : [base, base];
            if (!(h[a] > lo[0] + 0.01 || h[b] > lo[1] + 0.01) || h[a] < lo[0] - 0.01 || h[b] < lo[1] - 0.01) continue;
            const pa = q[a], pb = q[b], cs = pick(cliff, l), capped = !tiles(cs), top = [h[a], h[b]], ends = [pa, pb];
            const nx = (pb[2] - pa[2]), nz = -(pb[0] - pa[0]), flip = nx * di + nz * dj < 0; // face the lower side
            // a capped texture (grass or snow edge) is one band that follows the top edge, slopes included; anything below it is the plain material
            const band = (spec, y1, y0, vOf) => {
              if (y1[0] - y0[0] < 0.01 && y1[1] - y0[1] < 0.01) return;
              const w = bin(spec), v = [[0, y1[0]], [1, y1[1]], [1, y0[1]], [0, y0[0]]];
              for (const c of flip ? [0, 2, 1, 0, 3, 2] : [0, 1, 2, 0, 2, 3]) { const [e, y] = v[c], pt = ends[e]; w.P.push(pt[0], y, pt[2]); w.U.push((pt[0] + pt[2]) / rep, vOf(e, y)); w.K.push(1 - shade * 0.6 * Math.min(1, (top[e] - y) / Math.max(0.01, top[e] - lo[e]))); } // dark at the base
            };
            if (capped) {
              const mid = [Math.max(lo[0], top[0] - rep), Math.max(lo[1], top[1] - rep)];
              band(cs, top, mid, (e, y) => 1 - (top[e] - y) / rep); band(typeof cs === 'string' ? cs : { material: cs.material }, mid, lo, (e, y) => y / rep);
            } else band(cs, top, lo, (e, y) => y / rep);
          }
        }
        for (const [slot, b] of Object.entries(bins)) {
          const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(b.P, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute(b.U, 2)); g.computeVertexNormals();
          bake(g, shade, ...NO_AO); const c = g.attributes.color; for (let n = 0; n < c.count; n++) c.setXYZ(n, c.getX(n) * b.K[n], c.getY(n) * b.K[n], c.getZ(n) * b.K[n]);
          const [s1, s2] = slot.split('|').map(Number), part = { geometry: g, slot: s1, baked: true };
          if (s2 !== undefined && !Number.isNaN(s2)) { g.setAttribute('mixk', new THREE.Float32BufferAttribute(b.M, 1)); part.slot2 = s2; }
          parts.push(part);
        }
        api.h = (x, z) => { const l = lv(Math.floor(x / cell + N / 2), Math.floor(z / cell + N / 2)); return l === null ? base : heights[l]; };
        api.cell = (i, j, dx = 0, dz = 0) => [(i - N / 2 + 0.5) * cell + dx, heights[lv(i, j)], (j - N / 2 + 0.5) * cell + dz];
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
    // coloured light: the games paint shadows with a tint (blue, purple, brown), not grey, and much darker than you expect
    const L = def.light;
    if (L) for (const p of parts) {
      if (p.shadow || p.sky) continue;
      const c = p.geometry.attributes.color, q = p.geometry.attributes.position;
      for (let i = 0; i < c.count; i++) {
        const k = (c.getX(i) + c.getY(i)) / 2, t = Math.min(1, Math.max(0, (k - 0.4) / 0.5)), col = [0, 1, 2].map((n) => L.shade[n] + (L.sun[n] - L.shade[n]) * t * t * (3 - 2 * t));
        if (L.under) { const u = Math.max(0, 1 - Math.abs(q.getY(i) - L.under.y) / L.under.range); for (let n = 0; n < 3; n++) col[n] += L.under.color[n] * u; } // glow from lava or water below
        const m = Math.min(1, shade * 2); c.setXYZ(i, 1 + (col[0] - 1) * m, 1 + (col[1] - 1) * m, 1 + (col[2] - 1) * m);
      }
    }
    return { parts, specs };
  };
  return { label: def.label, world: true, style: def.style, sky: def.sky, fog: def.fog, view: def.view, spawn: def.spawn, lighting: def.lighting, light: def.light, get slots() { return this._slots || (this._slots = run(1, 0.5).specs); }, build: (seed, shade) => run(seed, shade).parts };
}

const subdivide = (pts, n = 4) => pts.flatMap((p, i) => (i === pts.length - 1 ? [p] : Array.from({ length: n }, (_, k) => [p[0] + ((pts[i + 1][0] - p[0]) * k) / n, p[1] + ((pts[i + 1][1] - p[1]) * k) / n])));

const pathTo = (pts, r0, r1) => (x, z) => { let d = 1e9; for (let i = 0; i < pts.length - 1; i++) { const [ax, az] = pts[i], [bx, bz] = pts[i + 1], t = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (z - az) * (bz - az)) / ((bx - ax) ** 2 + (bz - az) ** 2))); d = Math.min(d, Math.hypot(x - ax - (bx - ax) * t, z - az - (bz - az) * t)); } return 1 - sstep(r0, r1, d); };

export const WORLDS = {
  village: world({
    label: 'Village green', style: 'sm64', sky: 0x7db4e8, fog: [90, 260], lighting: 'camera', view: [[26, 30, 50], [0, 3, 0]], spawn: [-2, 6, 0.3],
    light: { sun: [1, 1, 0.96], shade: [0.42, 0.44, 0.58] },
    build(w) {
      w.terraces({ heights: [-0.9, 0, 2.4, 4.8, 7.2, 10.5, 14.5], rep: 4, top: (l) => (l === 0 ? 'sand' : l >= 5 ? 'grass' : 'grass'), cliff: (l) => (l >= 5 ? 'rock' : { material: 'dirt', overlay: 'grasstop', overlayAmount: 0.35 }),
        ramps: [[7, 2, 'E'], [7, 3, 'E'], [10, 2, 'E'], [10, 3, 'E'], [6, 4, 'N']],
        blend: { spec: 'dirt', at: pathTo([[-30, 2.5], [-12, 2.5], [-2.5, 5], [-2.5, -12.5], [-2.5, 5], [7.5, 2.5], [10, 22], [5, 35]], 0.9, 3.4) }, map: `
        66666666666666
        65555555555556
        65222222333446
        65222222333446
        65222211111446
        61111111111156
        61111111100156
        61111111100156
        61111111111156
        63111111111136
        33311111111333
        33331111113333
        33333333333333
        33333333333333` });
      w.sky('skyline');
      w.flat(15, -0.25, 0, 10, 10, 'water', 4);
      w.put('villager', -4, 0, 1.5, 1.2); w.put('critter', 6, 0, 10, -2); w.put('sign', 1.5, 0, 4, -0.3, 1); w.put('lamp', -6.5, 0, 3, 0, 1); w.put('lamp', 8, 0, -3.5, 0, 1);
      w.put('stall', -14, 0, 4, 0.5, 1); w.put('bench', -1, 0, 9, Math.PI, 1); w.put('chest', ...w.cell(3, 4, 0, 1), 0.4, 0.8); w.put('pipe', 4, 0, 20, 0, 1);
      for (const [x, z] of [[2, 8], [4, 9.5], [6, 11], [-8, -3], [16, -8]]) w.put('pickup', x, 0, z);
      for (const [i, j] of [[2, 0], [7, 0], [11, 0], [0, 4], [0, 7], [13, 9], [5, 12], [8, 13]]) { const [x, y, z] = w.cell(i, j, w.rnd(i + 30) * 3 - 1.5, w.rnd(j + 40) * 3 - 1.5); w.put('treecard', x, y, z, 0, 1.3 + w.rnd(i + j + 50) * 0.6); }
      w.put('well', -2, 0, -1);
      w.put('house', ...w.cell(2, 2, 1, 2), 0.3, 1.25); w.put('house', ...w.cell(4, 3, 2, 0), -0.4, 1.25, { 0: 'plaster', 1: 'thatch' });
      w.put('house', -12, 0, 12, Math.PI * 0.8, 1.25, { 0: 'blocks' });
      w.put('tower', ...w.cell(11, 2, 2.5, 3), 0, 2.4); // the landmark: visible from everywhere
      w.put('fence', -18, 0, 20, 0.1); w.flat(-12, 0.03, 22, 8, 5, 'flowers', 4);
      w.put('crate', -4.6, 0, -3.4, 0.5, 0.7); w.put('barrel', -5.6, 0, -2.6, 0, 0.75);
      w.put('bridge', 15, -0.3, 0, Math.PI / 2, 1.5);
      for (const [i, j] of [[1, 1], [5, 0], [9, 1], [12, 5], [12, 8], [1, 9], [0, 11], [12, 11], [3, 12], [10, 12]]) { const [x, y, z] = w.cell(i, j, w.rnd(i) * 2 - 1, w.rnd(j + 9) * 2 - 1); w.put((i + j) % 3 ? 'tree' : 'pine', x, y - 0.05, z, w.rnd(i + j) * 6, 1.5 + w.rnd(i * 7 + j) * 0.8); }
      w.put('tree', 4, 0, 14, 1, 1.6); w.put('tree', -20, 0, -3, 2, 1.4); w.put('bush', 7, 0, 9, 0, 0.8); w.put('rock', -9, 0, 5, 1, 0.6); w.put('rock', 6, 0, 18, 2, 1.1);
    },
  }),
  castle: world({
    label: 'Castle ruins', style: 'oot', sky: 0x9aa7b8, fog: [35, 110], view: [[26, 30, 52], [0, 3, 0]], spawn: [0, 24, 0],
    light: { sun: [1, 0.93, 0.8], shade: [0.2, 0.22, 0.36] },
    build(w) {
      const HT = [-1.4, 0, 1.8, 4.4, 7.5, 11.5], Y0 = HT[2];
      w.terraces({ heights: HT, rep: 4, jitter: 0.3, top: (l) => (l === 0 ? 'gravel' : l === 2 ? 'flagstone' : 'grass'), cliff: (l) => (l === 2 ? { material: 'blocks', overlay: 'moss', overlayAmount: 0.5 } : 'rock'),
        ramps: [[6, 10, 'N'], [7, 10, 'N']], blend: { spec: 'dirt', at: pathTo([[0, 35], [0, 18]], 1.2, 4) }, map: `
        55555555555555
        54444333344445
        54300000000345
        53022222222035
        53022222222035
        53022222222035
        53022222222035
        53022222222035
        53022222222035
        53022222222035
        53000011000035
        53311111111335
        44331111113344
        44433333333444` });
      w.sky({ material: 'skyline', colorA: [0.5, 0.55, 0.66], colorC: [0.3, 0.36, 0.34] });
      w.flat(0, -0.45, -2.5, 50, 45, 'water', 4);
      w.put('knight', 2.5, Y0, 9.5, 0.3); w.put('knight', -2.5, Y0, 9.5, -0.3); w.put('villager', -5, Y0, 2.5, 2);
      for (const x of [-1.9, 1.9]) w.put('torch', x, Y0, 13.2, 0, 1.3);
      w.put('arch', 0, 0, 27, 0, 1.2); w.put('sign', 3.5, 0, 24, -0.4, 1); w.put('chest', 6, Y0 + 1.5, -9.5, -0.6, 0.9);
      for (const [x, z] of [[-9, 22], [-11, 24.5], [-8, 26]]) w.put('gravestone', x, 0, z, w.rnd(x) - 0.5, 1);
      for (const [x, z] of [[0, 4], [0, 1], [0, -2]]) w.put('pickup', x, Y0, z);
      for (const [i, j] of [[2, 0], [6, 0], [11, 0], [0, 3], [13, 3], [0, 12], [13, 13], [6, 13]]) { const [x, y, z] = w.cell(i, j, w.rnd(i + 30) * 3 - 1.5, w.rnd(j + 40) * 3 - 1.5); w.put('treecard', x, y, z, 0, 1.4 + w.rnd(i + j + 50) * 0.6); }
      const Y = HT[2], put = (n, x, y, z, ...r) => w.put(n, x, y + Y, z, ...r), add = (g, spec, opt) => w.add(g.translate(0, Y, 0), spec, opt);
      const mossy = { 0: { material: 'blocks', overlay: 'moss', overlayAmount: 0.6 } }, viny = { 0: { material: 'brick', overlay: 'cracks', overlayAmount: 0.6 } };
      for (let s = 0; s < 4; s++) for (const o of [-7.4, 0, 7.4]) {
        if (s === 0 && o === 0) continue; // the gate
        const a = (s * Math.PI) / 2, c = Math.cos(a), sn = Math.sin(a);
        put('wall', o * c + 12 * sn, 0, 12 * c - o * sn, a, 1.12, (s + Math.round(o)) % 2 ? mossy : viny);
      }
      for (const [x, z, ry] of [[-7.4, -11.68, 0], [7.4, 11.68, Math.PI], [-11.68, 0, Math.PI / 2], [11.68, 7.4, -Math.PI / 2]]) add(at(card(5.4, 2.7, 2, 1), x, 1.45, z, ry), 'vines', { double: true });
      for (const [x, z] of [[-12, -12], [12, -12], [-12, 12], [12, 12]]) put('tower', x, 0, z, Math.atan2(-x, -z), 1.25);
      add(at(card(5.2, 2.6, 2, 1), 0, 1.3, 12), 'bars', { double: true }); add(at(box(6.5, 0.6, 1), 0, 3.1, 12), 'trim');
      add(at(box(9, 1.5, 6, 2), 0, 0.75, -8), 'blocks'); put('stairs', 0, 0, -3.75, 0, 1); w.flat(0, Y + 1.52, -8, 2.2, 5, 'carpet', 1.1);
      put('tower', 0, 1.5, -8.5, 0, 2.6, { 0: { material: 'blocks', overlay: 'cracks', overlayAmount: 0.5 } }); // the keep
      for (const x of [-3.4, 3.4]) for (const z of [-6.4]) put('pillar', x, 1.5, z, 0, 0.8, { 0: 'marble', 1: 'carved' });
      add(at(box(2, 2, 2, 2), 5.5, 1, 4), 'carved'); add(at(box(2.3, 0.5, 2.3), 5.5, 2.25, 4), 'glyphs');
      put('well', -6, 0, 4, 0.4, 0.9, { 0: { material: 'cobble', overlay: 'moss' }, 1: 'shingles' });
      put('crate', -8.5, 0, -3, 0.2, 0.7); put('crate', -7.3, 0, -3.6, 0.9, 0.55); put('barrel', -8.4, 0, -1.6, 0, 0.7);
      put('pillar', 3, 0, 8, 0, 0.9); put('pillar', -3, 0, 8, 0, 0.9);
      for (const [i, j] of [[1, 1], [4, 0], [9, 0], [12, 1], [0, 5], [13, 6], [0, 9], [13, 10], [1, 12], [12, 12], [3, 12], [10, 13]]) { const [x, y, z] = w.cell(i, j, w.rnd(i) * 2 - 1, w.rnd(j + 5) * 2 - 1); w.put((i + j) % 2 ? 'tree' : 'pine', x, y - 0.05, z, w.rnd(i + j) * 6, 1.6 + w.rnd(i * 5 + j) * 0.9); }
    },
  }),
  snow: world({
    label: 'Snow peak', style: 'bk', sky: 0xa9c4e6, fog: [35, 110], view: [[10, 34, 56], [0, 5, -4]], spawn: [0, 24, 0], texScale: 0.35,
    light: { sun: [1, 1, 1], shade: [0.2, 0.26, 0.55] },
    build(w) {
      const snowcap = (material, amount = 0.6) => ({ material, overlay: 'snowtop', overlayAmount: amount });
      w.terraces({ heights: [-0.6, 0, 2.6, 5.4, 8.4, 11.8, 16], rep: 6, jitter: 0.5, top: (l) => (l === 0 ? 'ice' : 'snow'), cliff: (l) => (l >= 4 ? 'rock' : { material: 'rock', overlay: 'cracks', overlayAmount: 0.4 }),
        blend: { spec: 'rock', at: (x, z) => sstep(0.62, 0.8, hash(Math.round(x / 2.5), Math.round(z / 2.5), 77)) },
        ramps: [[5, 7, 'W'], [4, 4, 'W'], [3, 3, 'N'], [9, 2, 'N'], [8, 9, 'E']], map: `
        66666666666666
        65555555555556
        65444444444456
        65433333333456
        65432222223456
        65432110023456
        65432110023456
        65432111123456
        65432211123456
        65433211233456
        65443211234456
        65543211234556
        66554311345566
        66655411455666` });
      w.sky({ material: 'skyline', colorA: [0.55, 0.7, 0.92], colorC: [0.75, 0.8, 0.9] });
      w.put('critter', 3, 0, 14, 2.6); w.put('villager', -2, 0, 9, 0.5, 1, { 0: { material: 'fur', colorA: [0.8, 0.8, 0.85] } }); w.put('sign', -3, 0, 20, 0.2, 1); w.put('lamp', 2.5, 0, 6, 0, 1);
      w.put('chest', ...w.cell(9, 1, 0, 1), 3, 0.9);
      for (const [x, z] of [[-1, 16], [-1, 13], [-4, 6], [1, 2]]) w.put('pickup', x, 0, z);
      w.put('house', ...w.cell(5, 4, 2, 0), 0.2, 1.3, { 0: { material: 'planks' }, 1: snowcap('shingles', 0.8) });
      w.put('tower', ...w.cell(6, 1, 2.5, 0), 0, 2.2, { 0: snowcap('blocks', 0.4) });
      w.put('bridge', 5, -0.2, -7.5, 0, 1.3); w.put('fence', -4, 0, 12, 0.3);
      w.put('crate', -5, 0, 4, 0.3, 0.65); w.put('barrel', -6.2, 0, 3.2, 0, 0.75);
      for (const [i, j] of [[4, 6], [3, 9], [10, 5], [2, 5], [11, 9], [9, 3], [2, 2], [12, 3], [1, 8], [12, 11], [7, 2]]) { const [x, y, z] = w.cell(i, j, w.rnd(i) * 2 - 1, w.rnd(j + 3) * 2 - 1); w.put('pine', x, y - 0.05, z, w.rnd(i + j) * 6, 1.5 + w.rnd(i * 3 + j) * 1, { 1: snowcap('grass', 0.7) }); }
      for (const [i, j, m] of [[6, 8, 'crystal'], [9, 6, 'rock'], [4, 3, 'crystal'], [10, 9, 'rock']]) { const [x, y, z] = w.cell(i, j, 1, -1); w.put('rock', x, y, z, i, 1 + w.rnd(i), { 0: m }); }
    },
  }),
  foundry: world({
    label: 'Lava foundry', style: 'bk', sky: 0x2a1410, fog: [28, 90], view: [[22, 26, 44], [0, 3, -2]], spawn: [0, 1.5, 0], texScale: 0.35,
    light: { sun: [1, 0.82, 0.62], shade: [0.16, 0.08, 0.2], under: { y: 0, range: 3.2, color: [0.9, 0.38, 0.06] } },
    build(w) {
      const crust = { material: 'rock', overlay: 'cracks', overlayAmount: 0.8 };
      w.terraces({ heights: [0, 1.2, 3, 6, 10, 15], rep: 6, jitter: 0.5, base: -0.3, top: crust, cliff: crust, map: `
        55555555555555
        54443333344445
        543..........5
        53...........5
        53...........5
        54...........5
        54...........5
        53...........5
        53...........5
        52...........5
        521..........5
        5321......1235
        54332111123345
        55555555555555` });
      w.sky({ material: 'skyline', colorA: [0.3, 0.08, 0.05], colorB: [0.9, 0.4, 0.1], colorC: [0.08, 0.04, 0.05] });
      w.flat(0, 0, 0, 70, 70, 'lava', 6);
      w.put('robot', 2, 1.25, 16, Math.PI); w.put('robot', -11, 1.25, 0.2, 1.2); w.put('chest', 0, 2.05, -9.6, 0, 0.9);
      for (const [x, z] of [[-2.2, 7.5], [2.2, 7.5], [-2.2, 19], [2.2, 19]]) w.put('torch', x, 1.25, z, 0, 1.2);
      for (const [x, z] of [[0, 9], [0, 12], [10.5, 5], [-11, -4]]) w.put('pickup', x, 1.25, z);
      w.put('pipe', 12, 1.2, 1, 0, 0.8, { 0: 'corrugated' });
      const deck = (x, z, sx, sz, h = 1.2) => { w.add(at(box(sx, h, sz, 3), x, h / 2, z), 'panel'); w.add(at(box(sx + 0.2, 0.25, sz + 0.2), x, h - 0.2, z), 'hazard'); w.add(at(box(sx - 0.3, 0.06, sz - 0.3, 3), x, h + 0.02, z), 'metal', { ao: NO_AO }); };
      deck(0, 0, 8, 8); deck(-11, -2, 6, 6); deck(10.5, 3, 6, 7); deck(0, -11, 7, 5, 2); deck(0, 13, 5, 14);
      const steel = { 0: 'corrugated', 1: 'metal' };
      w.put('bridge', -6, 0.75, -1, 0, 0.85, steel); w.put('bridge', 5.8, 0.75, 1.5, 0, 0.85, steel);
      for (let i = 0; i < 4; i++) { const h = 1.2 + 0.2 * (i + 1); w.add(mapWorld(at(box(2.4, h, 1.14), 0, h / 2, -4.56 - i * 1.125), 3), 'metal'); } // steps from the main deck up to the high one
      w.add(at(card(8, 1.1, 4, 1), -4.2, 1.75, 0, Math.PI / 2), 'lattice', { double: true });
      w.add(at(card(6, 1.1, 3, 1), -11, 1.75, -5), 'grate', { double: true });
      w.add(at(card(7, 1.1, 3.5, 1), 13.5, 1.75, 3, Math.PI / 2), 'lattice', { double: true });
      w.put('tower', -11, 1.2, -2.5, 0, 0.9, { 0: 'corrugated', 1: 'metal', 2: 'door', 3: 'nightwindows' });
      w.put('tower', 0, 2, -11.5, 0, 2.4, { 0: 'panel', 1: 'hazard', 2: 'door', 3: 'nightwindows' }); // the furnace stack, the landmark
      w.put('crate', 9, 1.2, 1.5, 0.3, 0.8); w.put('crate', 10.4, 1.2, 0.9, 1, 0.6); w.put('barrel', 12, 1.2, 4.6, 0, 0.8, steel); w.put('barrel', 2.4, 1.2, 2.4, 0, 0.8, steel);
      for (const [x, z, s] of [[-20, 8, 2.4], [18, -12, 3], [-16, -16, 2], [20, 14, 2.6]]) w.put('rock', x, -0.3, z, x, s, { 0: crust });
      w.add(at(cyl(0.5, 0.5, 30, 6, 3, 8), 0, 5, -18, 0, 0), 'metal');
    },
  }),
};
