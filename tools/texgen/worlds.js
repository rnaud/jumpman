// Test worlds: small scenes assembled from the props in assets.js and the generated textures, to judge how the
// pieces look together. A world is just a big asset: its slots are every distinct texture it uses, so each one
// stays editable in the viewer, and the whole scene exports as one GLB.
import * as THREE from 'three';
import { ASSETS, bake, box, cyl, card, at, mapWorld } from './assets.js';
import './props2.js';
import './props3.js';
import { family, AUTO } from './props4.js';
import { CHARACTERS, restyle, vary } from './characters.js';
import { MONSTERS } from './monsters.js';
import { hash, util, MATERIALS, OVERLAYS } from './texgen.js';
import { BIOMES, buildOutdoor, buildIndoor } from './worldgen.js';

const { sstep } = util;
const NO_AO = [-1e6, -1e6 + 1];

const BIG = new Set(['house', 'tower', 'wall', 'bridge', 'cliff', 'pillar', 'stairs', 'platform', 'well']);
const SHADOWED = new Set(['mcrate', 'fueldrum', 'locker', 'terminal', 'cardbox', 'boxstack', 'desk', 'chair', 'cabinet', 'shelf', 'barrier', 'tree', 'pine', 'rock', 'crate', 'barrel', 'well', 'sign', 'lamp', 'torch', 'chest', 'treecard', 'pickup', 'pillar', 'gravestone', 'bench', 'stall', 'pipe', 'block', 'haybale', 'haystack', 'cart', 'woodpile', 'stump', 'log', 'mushroom', 'scarecrow', 'flagpole', 'planter', 'sack', 'anvil', 'fruitcrate', 'statue', 'brokenpillar', 'rubble', 'cage', 'coffin', 'bonepile', 'deadtree', 'candelabra', 'tomb', 'weaponrack', 'snowman', 'igloo', 'icicles', 'sled', 'tent', 'gear', 'tank', 'chimney', 'valve', 'console', 'drum', 'campfire', 'brazier', 'pole', 'boat']);
const TALL = new Set(['tree', 'pine', 'treecard', 'deadtree', 'flagpole', 'pole']), NOSHADOW = new Set(['gem', 'coin', 'heart', 'amb', 'fire']);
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
    const parts = [], specs = [], keys = [], ents = [], chars = []; let half = 35, spawn = null;
    const tex = (spec) => { const s = typeof spec === 'string' ? { material: spec } : spec, k = JSON.stringify(s); let i = keys.indexOf(k); if (i < 0) { keys.push(k); specs.push(s); i = keys.length - 1; } return i; };
    let n = 0; const pools = [], ladders = [];
    const api = {
      seed, rnd: (i) => hash(i, 77, seed),
      /** Where the player starts, for a world that works it out as it is built. */
      spawnAt(x, z, yaw = 0) { spawn = [x, z, yaw]; },
      /** Add raw geometry with a texture. opt.ao: [y0, y1] range for the darker base, opt.double for cutouts. */
      add(geometry, spec, opt = {}) {
        geometry.computeBoundingBox(); const b = geometry.boundingBox, ao = opt.ao || [b.min.y, b.max.y];
        bake(geometry, shade, ao[0], ao[1]); parts.push({ geometry, slot: tex(spec), double: !!opt.double, baked: true, nonsolid: !!opt.nonsolid, tint: opt.tint, tintBack: opt.tintBack, front: opt.front });
      },
      /** Place a prop from assets.js. over: { slotIndex: texture spec } replaces its default textures. */
      put(name, x, y, z, ry = 0, s = 1, over = {}, ent = null) {
        if (AUTO.has(name)) over = { ...family(name, Math.floor(hash(Math.round(x * 7), Math.round(z * 7), seed + 5) * 60)), ...over }; // crates, barrels, pots, banners: one mesh, a different member of its family at each spot
        const id = ent ? ents.push({ name, x, y, z, ry, s, ...ent }) - 1 : null; // ent: this placement moves or reacts at run time (see app.js), so its pieces stay separate
        const a = ASSETS[name] || CHARACTERS[name] || MONSTERS[name], k = ent && ent.vary != null ? vary(a, ent.vary) : undefined, ps = a.build(seed + n++ * 13, undefined, k), slots = k ? restyle(a, k) : a.slots, bb = new THREE.Box3(); // vary: a different individual of the same kind
        for (const p of ps) { p.geometry.computeBoundingBox(); bb.union(p.geometry.boundingBox); }
        const ci = ps.rig ? chars.push({ rig: ps.rig, s, x, y, z, ry, ent: id }) - 1 : null; // a figure with a skeleton is posed bone by bone at run time (anim.js)
        for (const p of ps) {
          const g = p.geometry, spec = over[p.slot] ?? slots[p.slot], part = { geometry: g, slot: tex(spec), double: !!(p.double || g.userData.double), baked: true };
          g.scale(s, s, s);
          if (ent) part.ent = id;
          if (ci != null) { bake(g, shade, bb.min.y * s, bb.max.y * s); parts.push(Object.assign(part, { char: ci, bone: p.bone, fixed: p.fixed, blend: p.blend && p.blend.map((v) => v * s), lit: true, nonsolid: true })); continue; }
          if (p.pivot || ent) { // turning parts (sprites, limbs) keep their own position and are not rotated into the mesh
            const c = Math.cos(ry), sn = Math.sin(ry), [px, py, pz] = (p.pivot || [0, 0, 0]).map((v) => v * s); part.piv = [px, py, pz];
            const [jx, jy, jz] = p.joint ? p.joint.map((v) => v * s) : [px, py, pz]; // a forearm or shin is kept relative to its elbow or knee
            if (p.joint) Object.assign(part, { off: [jx - px, jy - py, jz - pz], bend: p.bend, lag: p.lag, fixed: p.fixed });
            g.translate(-jx, -jy, -jz); bake(g, shade, bb.min.y * s - jy, bb.max.y * s - jy);
            if (a.character) part.lit = true;
            Object.assign(part, { pos: [x + px * c + pz * sn, y + py, z - px * sn + pz * c], ry, billboard: p.billboard, bob: p.bob, anim: p.anim, spin: p.spin, sway: p.sway, tag: p.tag, nonsolid: !(ent && ent.solid) || !!p.billboard });
          } else {
            g.rotateY(ry); g.translate(x, y, z); bake(g, shade, y + bb.min.y * s, y + bb.max.y * s);
            if (a.character) { part.nonsolid = true; part.lit = true; }
            if (BIG.has(name) && tiles(spec)) { const uv = g.attributes.uv, k = def.texScale ?? 0.5; for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * k, uv.getY(i) * k); } // buildings use big texels, as level geometry does
          }
          parts.push(part);
        }
        const R = Math.max(0.35, 0.5 * Math.max(bb.max.x - bb.min.x, bb.max.z - bb.min.z) * s * (TALL.has(name) ? 0.55 : 1));
        if (ent) { if (!NOSHADOW.has(ent.kind)) parts.push({ shadow: true, geometry: blobShadow(0, 0, 0, R), pos: [x, y + 0.05, z], ent: id, piv: [0, 0.05, 0] }); }
        else if (SHADOWED.has(name) || a.character) parts.push({ shadow: true, geometry: blobShadow(x, y + 0.05, z, R) });
        return id;
      },
      /** Things that live: gems to collect, people who wander and talk, enemies that chase, signs to read. */
      gem(x, y, z) { api.put('pickup', x, y, z, 0, 1, {}, { kind: 'gem' }); },
      npc(name, x, y, z, ry = 0, o = {}, over = {}) { api.put(name, x, y, z, ry, o.s || 1, over, { kind: 'npc', roam: 0, ...o }); },
      enemy(name, x, y, z, o = {}) { api.put(name, x, y, z, o.ry || 0, o.s || 1, o.over || {}, { kind: 'enemy', roam: 5, ...o }); },
      sign(x, y, z, ry, say) { api.put('sign', x, y, z, ry, 1, {}, { kind: 'sign', say }); },
      /** A solid piece that moves: kind 'lift' glides back and forth along path, 'door' slides to path[1] when the player is near. */
      mover(geometry, spec, o) {
        geometry.computeBoundingBox(); bake(geometry, shade, geometry.boundingBox.min.y - 1, geometry.boundingBox.max.y);
        const id = ents.push({ kind: 'lift', period: 6, ...o, x: o.path[0][0], y: o.path[0][1], z: o.path[0][2] }) - 1;
        parts.push({ geometry, slot: tex(spec), baked: true, pos: o.path[0], ent: id, piv: [0, 0, 0] });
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
      terraces({ map, cell = 5, heights, ramps = [], top, cliff, rep = 4, jitter = 0, base = -1, blend = null, grow = null }) {
        let rows = map.trim().split(/\s+/); const pad = grow ? grow.pad : 0, outer = [];
        if (grow) { // widen the level: the authored map becomes the middle, and rolling shelves are generated round it out to a rim wall
          const n0 = rows.length, M = n0 + 2 * pad, cellN = (a, b) => hash(a, b, seed + 91), mix = (a, b, t) => a + (b - a) * t;
          const noise = (i, j) => { const x = i / 2.6, y = j / 2.6, a = Math.floor(x), b = Math.floor(y), fx = x - a, fy = y - b; return mix(mix(cellN(a, b), cellN(a + 1, b), fx), mix(cellN(a, b + 1), cellN(a + 1, b + 1), fx), fy); };
          const L = (i, j) => {
            const ii = i - pad, jj = j - pad; if (ii >= 1 && jj >= 1 && ii < n0 - 1 && jj < n0 - 1) return rows[jj][ii];
            if (i === 0 || j === 0 || i === M - 1 || j === M - 1) return String(grow.rim);
            if (grow.holes && noise(i + 40, j + 17) < grow.holes) return '.';
            const e = Math.min(i, j, M - 1 - i, M - 1 - j) / pad, v = noise(i, j) * 0.8 + Math.max(0, 1 - e) * 0.35;
            return String(Math.max(grow.lo, Math.min(grow.hi, grow.lo + Math.floor(v * (grow.hi - grow.lo + 1)))));
          };
          const big = Array.from({ length: M }, (_, j) => Array.from({ length: M }, (_, i) => L(i, j)).join(''));
          ramps = ramps.map(([i, j, d]) => [i + pad, j + pad, d]); const taken = new Set(ramps.map(([i, j]) => i + ',' + j)), at2 = (i, j) => (i < 0 || j < 0 || i >= M || j >= M || big[j][i] === '.' ? null : +big[j][i]);
          for (let j = 1; j < M - 1; j++) for (let i = 1; i < M - 1; i++) {
            const ii = i - pad, jj = j - pad, l = at2(i, j); if (l === null || (ii >= 1 && jj >= 1 && ii < n0 - 1 && jj < n0 - 1)) continue;
            let ramp = false;
            for (const [d, di, dj] of [['N', 0, -1], ['E', 1, 0], ['S', 0, 1], ['W', -1, 0]]) if (!ramp && at2(i + di, j + dj) === l + 1 && at2(i - di, j - dj) === l && !taken.has((i + di) + ',' + (j + dj)) && hash(i, j, seed + 13) < (grow.ramps ?? 0.45)) { ramps.push([i, j, d]); taken.add(i + ',' + j); ramp = true; }
            if (!ramp && l < grow.rim) outer.push([i - pad, j - pad]);
          }
          rows = big;
        }
        const N = rows.length; half = (N * cell) / 2; for (const r of rows) if (r.length !== N) throw new Error('terrace map must be square: ' + r);
        const lv = (i, j) => (i < 0 || j < 0 || i >= N || j >= N || rows[j][i] === '.' ? null : +rows[j][i]);
        const vx = (i, j) => { const e = i <= 0 || j <= 0 || i >= N || j >= N ? 0 : jitter; return [(i - N / 2 + (hash(i, j, seed + 31) - 0.5) * e) * cell, (j - N / 2 + (hash(i, j, seed + 47) - 0.5) * e) * cell]; };
        const SIDE = { N: [0, -1, 0, 1, 3, 2], E: [1, 0, 1, 2, 0, 3], S: [0, 1, 2, 3, 1, 0], W: [-1, 0, 3, 0, 2, 1] }, CORNER = [[0, 0], [1, 0], [1, 1], [0, 1]];
        const rmp = {}; for (const [i, j, d] of ramps) rmp[(grow ? i : i) + ',' + j] = d;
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
        api.on = (x, z) => lv(Math.floor(x / cell + N / 2), Math.floor(z / cell + N / 2)) !== null;
        api.h = (x, z) => { const l = lv(Math.floor(x / cell + N / 2), Math.floor(z / cell + N / 2)); return l === null ? base : heights[l]; };
        api.cell = (i, j, dx = 0, dz = 0) => [(i + pad - N / 2 + 0.5) * cell + dx, heights[lv(i + pad, j + pad)], (j + pad - N / 2 + 0.5) * cell + dz];
        /** Scatter over the generated outer shelves: fn(x, y, z, n) is called for count flat cells picked at random. */
        api.scatter = (count, fn, salt = 0) => { const pool = outer.slice(); for (let n = 0; n < count && pool.length; n++) { const [i, j] = pool.splice(Math.floor(hash(n, salt, seed + 201) * pool.length), 1)[0]; fn(...api.cell(i, j, (hash(n, salt + 1, seed) - 0.5) * cell * 0.6, (hash(n, salt + 2, seed) - 0.5) * cell * 0.6), n); } };
      },
      /** Flat patch lying on the ground (pond, path square, carpet). */
      flat(x, y, z, w, d, spec, rep = 2) { const g = at(box(w, 0.04, d, rep), x, y, z); bake(g, shade * 0.3, ...NO_AO); parts.push({ geometry: g, slot: tex(spec), baked: true }); },
      /** Water deep enough to swim in: a surface you pass through, and the area it covers (the ground under it must be dug out by the terraces). */
      water(x, y, z, w, d, rep = 4) { const g = at(box(w, 0.04, d, rep), x, y, z); bake(g, shade * 0.3, ...NO_AO); parts.push({ geometry: g, slot: tex('water'), baked: true, nonsolid: true }); pools.push({ x0: x - w / 2, x1: x + w / 2, z0: z - d / 2, z1: z + d / 2, y: y + 0.02 }); },
      /** A ladder standing against a wall at (x, z), from y to y + h. ry: the way it faces, out from the wall. */
      ladder(x, y, z, h, ry = 0) {
        const wood = { material: 'woodgrain', colorA: [0.5, 0.33, 0.16] }, one = (g) => api.add(g.rotateY(ry).translate(x, y, z), wood, { nonsolid: true, ao: [y - 1, y + h] });
        for (const s of [-1, 1]) one(at(box(0.06, h + 0.25, 0.06), s * 0.24, (h + 0.25) / 2, 0.1));
        for (let r = 0.3; r < h; r += 0.34) one(at(box(0.48, 0.045, 0.045), 0, r, 0.1));
        ladders.push({ x, z, y0: y, y1: y + h, nx: Math.sin(ry), nz: Math.cos(ry) });
      },
      /** Many different individuals at once: count of them, kinds taken in turn from names, each varied by its own number. o as for enemy() or npc(). */
      crowd(names, count, layer, o = {}) { api.scatter(count, (x, y, z, i) => { const name = names[i % names.length], opt = { ...o, vary: (o.from || 1) + i, ...(o.says ? { say: o.says[i % o.says.length] } : {}) }; if (o.kind === 'npc') api.npc(name, x, y, z, i * 2.4, opt); else api.enemy(name, x, y, z, opt); }, layer); },
      /** What the big games fill their levels with (WORLDS.md): things that answer when touched. All of these are run by app.js.
       *  loot: a number = that many coins, or 'heart' or 'gem'; it stays hidden until the thing is broken, opened or hit. */
      coin(x, y, z, o = {}) { return api.put('coin', x, y ?? api.h(x, z), z, 0, 1, {}, { kind: 'coin', ...o }); },
      heart(x, y, z, o = {}) { return api.put('heart', x, y ?? api.h(x, z), z, 0, 1, {}, { kind: 'heart', ...o }); },
      /** Coins in a formation, the way the games lead you along: 'line', 'ring', 'arc' (a jump's path) or 'stack'. o: n, r (spacing or radius), ry, h (arc height). */
      coins(shape, x, y, z, o = {}) {
        const n = o.n || 5, r = o.r || 1.3, ry = o.ry || 0, sx = Math.sin(ry), sz = Math.cos(ry), extra = o.flag ? { hid: true, flag: o.flag } : {};
        for (let i = 0; i < n; i++) {
          const t = n > 1 ? i / (n - 1) : 0, a = (i / n) * Math.PI * 2;
          const [px, py, pz] = shape === 'ring' ? [x + Math.cos(a) * r, 0, z + Math.sin(a) * r] : shape === 'stack' ? [x, i * 0.7, z] : [x + sx * r * (i - (n - 1) / 2), shape === 'arc' ? Math.sin(t * Math.PI) * (o.h || 2) : 0, z + sz * r * (i - (n - 1) / 2)];
          if (y == null && !api.on(px, pz)) continue; // not over a hole
          api.coin(px, (y ?? api.h(px, pz)) + py, pz, extra);
        }
      },
      loot(id, x, y, z, what) { if (!what) return; const n = typeof what === 'number' ? what : 1, kind = typeof what === 'number' ? 'coin' : what; for (let i = 0; i < n; i++) api.put(kind === 'gem' ? 'pickup' : kind, x + (n > 1 ? Math.cos(i * 2.4) * 0.45 : 0), y, z + (n > 1 ? Math.sin(i * 2.4) * 0.45 : 0), 0, 1, {}, { kind, hid: true, owner: id }); },
      /** Something that breaks when punched, kicked, pounded or hit by a throw: 'pot', 'jar', 'tuft', 'crate', 'bonepile', 'snowman', 'icicles'... */
      breakable(name, x, y, z, o = {}) { y = y ?? api.h(x, z); const id = api.put(name, x, y, z, o.ry || 0, o.s || 1, o.over || {}, { kind: 'break', rad: name === 'tuft' ? 0 : 0.42, ...o }); api.loot(id, x, y, z, o.loot); return id; },
      /** A pot you can also lift and throw; it smashes where it lands. */
      pot(x, y, z, loot) { y = y ?? api.h(x, z); const id = api.put('pot', x, y, z, 0, 1, {}, { kind: 'carry', fragile: true, rad: 0.4 }); api.loot(id, x, y, z, loot); return id; },
      chest(x, y, z, ry = 0, loot = 5) { y = y ?? api.h(x, z); const id = api.put('treasure', x, y, z, ry, 1, {}, { kind: 'chest', solid: true }); api.loot(id, x + Math.sin(ry) * 1.2, y, z + Math.cos(ry) * 1.2, loot); return id; },
      /** A floating block: hit it from below, pound it from above or punch it. up = how far above the ground it hangs. */
      prize(x, y, z, loot = 3, up = 2.25) { y = (y ?? api.h(x, z)) + up; const id = api.put('prize', x, y, z, 0, 1, {}, { kind: 'prize', solid: true }); api.loot(id, x, y + 0.95, z, loot); return id; },
      /** A floor button sets a flag: for good, for hold seconds (a ticking timer), or with hold 'while' only as long as something stands on it. Gates and hidden coins listen for the flag. */
      button(x, y, z, flag, hold) { return api.put('button', x, y ?? api.h(x, z), z, 0, 1, {}, { kind: 'button', flag, hold }); },
      gate(x, y, z, ry, flag, w = 3.2, h = 3, spec = { material: 'diamonds', colorA: [0.36, 0.37, 0.42] }) { api.mover(at(box(w, h, 0.3, 1.6), 0, h / 2, 0, ry), spec, { kind: 'gate', flag, path: [[x, y, z], [x, y + h - 0.25, z]] }); },
      spring(x, y, z, power = 16) { return api.put('spring', x, y ?? api.h(x, z), z, 0, 1, {}, { kind: 'spring', power }); },
      /** A post to pound into the ground, three pounds, for what is under it. */
      post(x, y, z, loot = 5) { y = y ?? api.h(x, z); const id = api.put('post', x, y, z, 0, 1, {}, { kind: 'post', solid: true }); api.loot(id, x, y + 0.2, z, loot); return id; },
      /** Fire that burns: 'campfire', 'brazier' or 'flamejet'. period: seconds of a full on and off cycle (none = always lit). */
      fire(name, x, y, z, o = {}) { return api.put(name, x, y ?? api.h(x, z), z, 0, o.s || 1, {}, { kind: 'fire', rad: name === 'brazier' ? 0.28 : 0, ...o }); },
      /** Small animals with no part in the game: 'butterfly', 'firefly', 'bird' (flies off when you come near) or 'fish' (jumps out of the water at y). */
      flock(type, x, y, z, n = 4, r = 3) { y = y ?? api.h(x, z); for (let i = 0; i < n; i++) api.put(type, x, y, z, 0, 1, {}, { kind: 'amb', r, i }); },
      hen(x, y, z) { return api.put('hen', x, y ?? api.h(x, z), z, 0, 1, {}, { kind: 'carry', alive: true, roam: 3 }); },
      /** A pole to climb, h tall. Jump at it from any side. */
      pole(x, y, z, h = 5) { y = y ?? api.h(x, z); api.put('pole', x, y, z, 0, h / 5.1); ladders.push({ x, z, y0: y, y1: y + h, pole: true, nx: 0, nz: 1 }); },
      /** A plume of smoke or steam from a point. */
      smoke(x, y, z, o = {}) { ents.push({ kind: 'smoke', x, y, z, ...o }); },
      /** A prop set down on the ground at (x, z), whatever height the ground is there. */
      drop(name, x, z, ry = 0, s = 1, over = {}) { return api.put(name, x, api.h(x, z), z, ry, s, over); },
      /** Member v of a prop family (props4.js): the same mesh with its own picture and paint. ent as for put. */
      fam(name, x, y, z, ry = 0, v = 0, s = 1, ent = null) { return api.put(name, x, y ?? api.h(x, z), z, ry, s, family(name, v), ent); },
      /** A steel door in a wall running at angle ry. flag: stays shut until that flag is set, then rolls up; without one it slides aside when someone comes near. */
      door(x, y, z, ry, v = 0, flag = null, w = 1.5, h = 2.4) {
        const g = at(box(w, h, 0.12, w, h), 0, h / 2, 0, ry), spec = family('sdoor', v)[0];
        api.mover(g, spec, flag ? { kind: 'gate', flag, path: [[x, y, z], [x, y + h - 0.2, z]] } : { kind: 'door', path: [[x, y, z], [x + Math.cos(ry) * (w - 0.1), y, z - Math.sin(ry) * (w - 0.1)]] });
      },
      /** A wall of plates from (x0, z0) to (x1, z1): one plate every `plate` metres, most plain, some with a vent, hatch, stripe or number. tint multiplies the light on it, so one grey texture serves every room; back is the tint of the far face (with the wall drawn left to right and +z towards you, tint is the near face and back the far one). */
      plates(x0, z0, x1, z1, o = {}) {
        const h = o.h ?? 3.4, pw = o.plate ?? 1.7, len = Math.hypot(x1 - x0, z1 - z0), n = Math.max(1, Math.round(len / pw)), ry = Math.atan2(-(z1 - z0), x1 - x0), y = o.y ?? 0, rows = Math.max(1, Math.round(h / pw));
        for (let i = 0; i < n; i++) for (let r = 0; r < rows; r++) {
          const t = (i + 0.5) / n, k = hash(i + Math.round(x0 * 7 + z0 * 13), r + 3, seed + 11), kind = r > 0 ? 0 : k < 0.6 ? 0 : k < 0.72 ? 1 : k < 0.82 ? 2 : k < 0.92 ? 3 : 4;
          api.add(at(box(len / n, h / rows, o.t ?? 0.4, len / n, h / rows), x0 + (x1 - x0) * t, y + (r + 0.5) * (h / rows), z0 + (z1 - z0) * t, ry), { material: o.material || 'plate', kind, ...(o.spec || {}) }, { tint: o.tint, tintBack: o.back, front: [Math.sin(ry), Math.cos(ry)], ao: [y - 1.2, y + h] });
        }
      },
      /** A ceiling over a rectangle: one sheet that faces down, so a camera above the room looks straight through it. Light panels every `lights` metres. */
      ceiling(x0, z0, x1, z1, y, o = {}) {
        const sheet = (cx, cz, w, d, yy, rep) => { const g = new THREE.PlaneGeometry(w, d).toNonIndexed(), uv = g.attributes.uv; if (rep) for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * (w / rep), uv.getY(i) * (d / rep)); g.rotateX(Math.PI / 2); g.translate(cx, yy, cz); return g; };
        const w = Math.abs(x1 - x0), d = Math.abs(z1 - z0), cx = (x0 + x1) / 2, cz = (z0 + z1) / 2, every = o.lights ?? 5, nx = Math.max(1, Math.round(w / every)), nz = Math.max(1, Math.round(d / every));
        api.add(sheet(cx, cz, w, d, y, o.rep ?? 1.7), o.spec || { material: 'plate', kind: 0 }, { tint: o.tint, nonsolid: true, ao: [y - 9, y + 1] });
        if (every) for (let i = 0; i < nx; i++) for (let j = 0; j < nz; j++) api.add(sheet(cx - w / 2 + ((i + 0.5) * w) / nx, cz - d / 2 + ((j + 0.5) * d) / nz, 1.2, 0.6, y - 0.02), 'lightpanel', { nonsolid: true, ao: [y - 9, y + 1] });
      },
      /** A person at work: 'seat' on a chair, 'desk' seated and typing, 'work' standing at a console, 'guard' on sentry. They stay put and look round at you. */
      staff(name, x, y, z, ry, clip, o = {}) { api.npc(name, x, y, z, ry, { post: clip, sit: clip === 'seat' || clip === 'desk' ? 0.5 : 0, ...o }); }, // sit: how high the seat is
      /** Something the player can pick up, carry and throw. */
      carry(name, x, y, z, s = 0.55) { return api.put(name, x, y ?? api.h(x, z), z, 0, s, {}, { kind: 'carry' }); },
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
    for (const p of parts) if (p.tint) { const c = p.geometry.attributes.color, nr = p.geometry.attributes.normal; for (let i = 0; i < c.count; i++) { const t = p.tintBack && nr.getX(i) * p.front[0] + nr.getZ(i) * p.front[1] < -0.5 ? p.tintBack : p.tint; c.setXYZ(i, c.getX(i) * t[0], c.getY(i) * t[1], c.getZ(i) * t[2]); } } // one grey texture, many rooms: the room's colour is in the vertices (GOLDENEYE.md)
    parts.ents = ents; parts.chars = chars; parts.half = half; parts.pools = pools; parts.ladders = ladders;
    return { parts, specs, spawn };
  };
  // a seeded world is a different place for every number: its textures are listed and its ground built for the number it holds (app.js sets .seed)
  return { label: def.label, world: true, style: def.style, sky: def.sky, fog: def.fog, view: def.view, spawn: def.spawn, hero: def.hero, lighting: def.lighting, light: def.light, seeded: !!def.seeded, seed: 1,
    get slots() { const s = def.seeded ? this.seed : 1; if (this._for !== s) { this._slots = run(s, 0.5).specs; this._for = s; } return this._slots; },
    build(seed, shade) { const r = run(def.seeded ? this.seed : seed, shade); if (r.spawn) this.spawn = r.spawn; return r.parts; } };
}

const subdivide = (pts, n = 4) => pts.flatMap((p, i) => (i === pts.length - 1 ? [p] : Array.from({ length: n }, (_, k) => [p[0] + ((pts[i + 1][0] - p[0]) * k) / n, p[1] + ((pts[i + 1][1] - p[1]) * k) / n])));

const pathTo = (pts, r0, r1) => (x, z) => { let d = 1e9; for (let i = 0; i < pts.length - 1; i++) { const [ax, az] = pts[i], [bx, bz] = pts[i + 1], t = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (z - az) * (bz - az)) / ((bx - ax) ** 2 + (bz - az) ** 2))); d = Math.min(d, Math.hypot(x - ax - (bx - ax) * t, z - az - (bz - az) * t)); } return 1 - sstep(r0, r1, d); };

export const WORLDS = {
  village: world({
    label: 'Village green', style: 'sm64', sky: 0x7db4e8, fog: [90, 260], lighting: 'camera', view: [[40, 48, 82], [0, 3, 0]], spawn: [-2, 6, 0.3],
    light: { sun: [1, 1, 0.96], shade: [0.42, 0.44, 0.58] },
    build(w) {
      w.terraces({ heights: [-2.5, 0, 2.4, 4.8, 7.2, 10.5, 14.5], rep: 4, top: (l) => (l === 0 ? 'sand' : l >= 5 ? 'grass' : 'grass'), cliff: (l) => (l >= 5 ? 'rock' : { material: 'dirt', overlay: 'grasstop', overlayAmount: 0.35 }),
        ramps: [[7, 2, 'E'], [7, 3, 'E'], [10, 2, 'E'], [10, 3, 'E'], [6, 4, 'N']], grow: { pad: 5, lo: 1, hi: 5, rim: 6 },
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
      w.water(15, -0.25, 0, 10, 10); w.ladder(-8, 0, -10, 2.4, 0); w.carry('crate', 0.5, 0, 3.5); w.carry('crate', 1.6, 0, 4.2); w.carry('barrel', -4.5, 0, 5);
      w.npc('villager', -4, 0, 1.5, 1.2, { roam: 3, say: 'Welcome to the green. There are gems all the way out to the rim.' }); w.npc('woman', -11, 0, 8, 2, { roam: 2, say: 'Mind the burrs. Land on them from above.' });
      w.npc('sprout', 3, 0, -4, 0, { roam: 4, say: 'Jump again the moment you land, three times running, and you go really high!' }); w.enemy('critter', 6, 0, 10); w.enemy('worm', -6, 0, 16); w.enemy('plant', 9, 0, 5, { roam: 0 }); w.enemy('slime', -3, 0, 12, { roam: 3 }); w.enemy('spitter', 12, 0, 14, { roam: 0 }); w.enemy('digger', -12, 0, 14, { roam: 4 });
      w.sign(1.5, 0, 4, -0.3, 'Hold Shift and press Space while running for a long jump. Standing still, it is a backflip.');
      w.mover(box(3, 0.4, 3, 1, 1), 'planks', { path: [[-8, 0, -8.3], [-8, 2.2, -8.3]], period: 7 }); // lift up to the houses
      w.scatter(16, (x, y, z, n) => w.put(n % 3 ? 'treecard' : 'tree', x, y - 0.05, z, n, 1.4 + (n % 4) * 0.25), 1); w.scatter(7, (x, y, z, n) => w.put(n % 2 ? 'rock' : 'bush', x, y, z, n, 0.8 + (n % 3) * 0.3), 2);
      w.scatter(14, (x, y, z) => w.gem(x, y, z), 3); w.scatter(9, (x, y, z, n) => w.enemy(['critter', 'beetle', 'worm', 'slime', 'digger', 'spitter'][n % 6], x, y, z, { roam: n % 6 === 5 ? 0 : 5, vary: n + 1 }), 4);
      w.crowd(['villager', 'woman', 'sprout', 'elder', 'woman', 'villager'], 7, 6, { kind: 'npc', roam: 3, from: 20, says: ['Lovely day for it.', 'Have you seen the pond? You can swim in it now.', 'The guard keeps the burrs off the green. Mostly.', 'Crates can be thrown, you know.'] });
      w.npc('knight', 5, 0, 9, 0, { fights: true, roam: 5, say: 'I keep the burrs off the green.' }); w.npc('knight', -9, 0, 13, 2, { fights: true, roam: 5, vary: 4, say: 'Stay behind me if anything bites.' }); w.scatter(2, (x, y, z, n) => w.put('house', x, y, z, n * 2, 1.2, n ? { 0: 'plaster', 1: 'thatch' } : {}), 5); w.put('lamp', -6.5, 0, 3, 0, 1); w.put('lamp', 8, 0, -3.5, 0, 1);
      w.put('stall', -14, 0, 4, 0.5, 1); w.put('bench', -1, 0, 9, Math.PI, 1); w.staff('villager', -0.5, 0, 9.12, Math.PI, 'seat', { sit: 0.55, say: 'I sit here and watch the pond. It is a living.' }); w.staff('woman', -14.43, 0, 3.21, 0.5, 'work', { say: 'Fruit, pots, sacks. Mind the pots.' }); w.put('pipe', 4, 0, 20, 0, 1);
      // lived in (WORLDS.md): things to collect that lead you on, things that break, open and answer, small animals, and the clutter of a place where people work
      { const [cx, cy, cz] = w.cell(3, 4, 0, 1); w.chest(cx, cy, cz, 0.4, 5); }
      w.coins('line', 0, null, 9, { n: 5, r: 1.4 }); w.coins('ring', -2, null, -1, { n: 8, r: 2.3 }); w.coins('line', 15, 1.25, 0, { n: 5, r: 1.5 }); w.coins('stack', 9.55, null, 10.4, { n: 5 });
      w.scatter(9, (x, y, z, n) => w.coins(['ring', 'line', 'arc'][n % 3], x, null, z, { n: 5, r: 1.0, ry: n * 1.3, h: 1.6 }), 7);
      w.pot(-5.3, null, -4.2, 1); w.pot(-3.9, null, -4.4); w.pot(-12.6, null, 5.6, 1); w.pot(-11.9, null, 6.3); w.breakable('jar', -13.2, null, 6.6, { loot: 'heart' }); w.breakable('crate', -10.5, null, 2.5, { s: 0.6, loot: 2 });
      w.scatter(34, (x, y, z, n) => w.breakable('tuft', x, y, z, { ry: n, s: 0.9 + (n % 3) * 0.2, loot: n % 5 === 0 ? 1 : n % 13 === 6 ? 'heart' : 0 }), 8);
      for (const [x, z] of [[7, 12.5], [8.2, 13.4], [6.4, 14], [9, 12], [-7, 10.5], [-8.3, 11.2], [-6.6, 12]]) w.breakable('tuft', x, null, z, { ry: x, loot: x === 9 ? 1 : 0 });
      w.prize(3, null, 6.5, 3); w.prize(-6, null, 15, 'heart'); w.post(2, null, 14.5, 5); w.post(-15, null, 9, 'heart'); w.spring(-10.5, null, -2);
      w.button(11, null, -7, 'green', 9); w.coins('ring', 11, null, -7, { n: 8, r: 3, flag: 'green' });
      w.fire('campfire', -9.5, null, 9); w.smoke(-9.5, 1.1, 9, { rise: 1.2, life: 2.5, every: 0.5 }); w.drop('log', -9.3, 10.7, 0.2, 0.8); w.drop('stump', -11, 8.6, 0, 0.8);
      w.pole(9, null, 10, 5.2); w.flock('butterfly', -12, null, 22, 5, 3.5); w.flock('butterfly', 7, null, 13, 3, 2.5); w.flock('bird', 2, null, 11.5, 4, 2.5); w.flock('bird', -15, null, 16, 3, 2); w.flock('fish', 15, -0.25, 0, 3, 4);
      w.hen(-11, null, 7); w.hen(-9, null, 6.6); w.hen(-10, null, 5.5);
      w.scatter(1, (x, y, z) => w.put('windmill', x, y, z, 2.4, 1.25), 9); w.drop('haystack', -16.5, 17, 0, 1); w.drop('haybale', -14.2, 18, 0.4); w.drop('haybale', -13.7, 19.1, 1.2); w.drop('scarecrow', -10.5, 21.5, 2.6); w.drop('gate', -21.6, 19.6, 0.1);
      w.drop('cart', -12.4, 8.2, 0.8); w.drop('sack', -15.6, 5.4, 0.3); w.drop('fruitcrate', -13.2, 2.6, 0.5); w.drop('fruitcrate', -15.2, 2.2, 0.2); w.drop('woodpile', -14.6, 11.2, 0.8); w.drop('anvil', -10.2, 13.6, 1); w.drop('washing', -15.4, 14.4, 0.9); w.drop('planter', -7.4, 4.2, 1.2); w.drop('flagpole', 1.5, -6.5);
      w.put('dock', 12.2, -0.52, 4.4, 0, 1); w.put('boat', 16.5, -0.3, 2.6, 0.7, 1); for (const [x, z] of [[13, -3], [17.5, -2.2], [14.6, 3.4], [18.2, 1.2]]) w.put('lilypad', x, -0.23, z, x, 1); for (const [x, z] of [[10.6, -4], [10.5, 3.8], [19.4, -3.6], [19.5, 3], [15, 4.6]]) w.put('reeds', x, -0.3, z, x, 1);
      w.scatter(6, (x, y, z, n) => w.put(['stump', 'log', 'mushroom'][n % 3], x, y, z, n, 0.8 + (n % 2) * 0.3), 10); w.scatter(5, (x, y, z, n) => (n % 2 ? w.pot(x, y, z, 1) : w.breakable('crate', x, y, z, { s: 0.6, loot: 2 })), 11); w.scatter(3, (x, y, z, n) => w.flock(n ? 'butterfly' : 'bird', x, y, z, 4, 3), 12);
      for (const [x, z] of [[2, 8], [4, 9.5], [6, 11], [-8, -3], [16, -8]]) w.gem(x, 0, z);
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
    label: 'Castle ruins', style: 'oot', sky: 0x9aa7b8, fog: [45, 150], view: [[40, 48, 84], [0, 3, 0]], spawn: [0, 24, 0],
    light: { sun: [1, 0.93, 0.8], shade: [0.2, 0.22, 0.36] },
    build(w) {
      const HT = [-2.7, 0, 1.8, 4.4, 7.5, 11.5], Y0 = HT[2];
      w.terraces({ heights: HT, rep: 4, jitter: 0.3, top: (l) => (l === 0 ? 'gravel' : l === 2 ? 'flagstone' : 'grass'), cliff: (l) => (l === 2 ? { material: 'blocks', overlay: 'moss', overlayAmount: 0.5 } : 'rock'),
        ramps: [[6, 10, 'N'], [7, 10, 'N']], grow: { pad: 5, lo: 1, hi: 4, rim: 5 }, blend: { spec: 'dirt', at: pathTo([[0, 35], [0, 18]], 1.2, 4) }, map: `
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
      w.water(0, -0.45, -2.5, 60, 55); w.ladder(2, 0, 30.26, 1.8, Math.PI); w.carry('crate', 2.5, 0, 26); w.carry('crate', -2.5, 0, 26.5);
      w.staff('knight', 2.5, Y0, 9.5, 0.3, 'guard', { fights: true, say: 'The gate opens for anyone who walks up to it.' }); w.staff('knight', -2.5, Y0, 9.5, -0.3, 'guard', { fights: true, say: 'Keep clear of the graveyard after dark.' }); w.npc('elder', -5, Y0, 2.5, 2, { roam: 2.5, say: 'The keep has stood empty for a hundred years.' }); w.npc('woman', 4, Y0, 1, 1, { roam: 3, say: 'I only came for water from the well.' });
      w.enemy('ghoul', -9, 0, 24, { roam: 4 }); w.enemy('ghost', -12, 0, 21, { roam: 3 }); w.enemy('bat', -6, 0, 20, { roam: 5 }); w.enemy('bones', -10, 0, 17, { roam: 3 }); w.enemy('ogre', -14, 0, 26, { roam: 3 });
      w.scatter(16, (x, y, z, n) => w.put(n % 2 ? 'pine' : 'tree', x, y - 0.05, z, n, 1.6 + (n % 4) * 0.3), 1); w.scatter(6, (x, y, z, n) => w.put(n % 2 ? 'rock' : 'gravestone', x, y, z, n, 1), 2);
      w.scatter(12, (x, y, z) => w.gem(x, y, z), 3); w.scatter(7, (x, y, z, n) => w.enemy(['ghoul', 'spider', 'ghost', 'bat', 'bones'][n % 5], x, y, z, { roam: 4, vary: n + 1 }), 4);
      w.npc('knight', -5, 0, 19, 2.5, { fights: true, roam: 4, vary: 7, say: 'They come out of the graveyard. We put them back.' }); w.npc('knight', -7, 0, 27, 1, { fights: true, roam: 4, vary: 9, say: 'Hold the line!' });
      for (const x of [-1.9, 1.9]) w.put('torch', x, Y0, 13.2, 0, 1.3);
      w.put('arch', 0, 0, 27, 0, 1.2); w.sign(3.5, 0, 24, -0.4, 'Castle ahead. Run at a wall, jump, and jump again as you touch it to kick off.');
      // lived in (WORLDS.md)
      w.chest(3.4, Y0 + 1.5, -6.2, -0.5, 5); w.fire('brazier', 2.4, Y0, -2.6); w.fire('brazier', -2.4, Y0, -2.6); w.fire('brazier', 3.4, 0, 28.2); w.fire('brazier', -3.4, 0, 28.2);
      for (const x of [-5.5, 5.5]) w.put('banner', x, Y0, -11.5, 0, 1); w.put('statue', 8.6, Y0, -4.5, -1.2, 1); w.put('statue', -8.6, Y0, 8.6, 2.2, 1); w.put('weaponrack', 6, Y0, 10.9, Math.PI, 1);
      w.pot(-9.7, Y0, -2.2, 1); w.pot(-9.5, Y0, -4.6); w.breakable('jar', -10.4, Y0, -3.4, { loot: 'heart' }); w.pot(9.6, Y0, 9.4, 1); w.pot(8.7, Y0, 10.2, 1);
      w.put('candelabra', 1.7, Y0 + 1.52, -5.4, 0, 1); w.put('candelabra', -1.7, Y0 + 1.52, -5.4, 0, 1); w.prize(-4, Y0, 6.5, 3); w.pole(8, Y0, 6.5, 6); w.coins('stack', 8.55, Y0, 6.9, { n: 6 });
      w.coins('line', 0, 0, 23.6, { n: 5, r: 1.5 }); w.coins('ring', 5.5, Y0, 4, { n: 8, r: 2.4 }); w.coins('line', 0, Y0, 8, { n: 4, r: 1.4 }); w.scatter(8, (x, y, z, n) => w.coins(['ring', 'line', 'arc'][n % 3], x, null, z, { n: 5, r: 1.0, ry: n * 1.3, h: 1.6 }), 7);
      w.put('tomb', -12.5, 0, 21.6, 0.3, 1); w.put('coffin', -7.4, 0, 23.4, 1.1, 1); for (const [x, z, l] of [[-10.4, 21.8, 1], [-13.6, 23.6, 0], [-8.8, 25.2, 1], [-12, 27, 'heart']]) w.breakable('bonepile', x, 0, z, { ry: x, loot: l });
      w.put('deadtree', -15.4, 0, 22.8, 1, 1.3); w.put('deadtree', -6.4, 0, 21.2, 3, 1.1); w.put('ironfence', -5.2, 0, 22.4, Math.PI / 2, 1); w.put('ironfence', -5.2, 0, 25.6, Math.PI / 2, 1); w.put('cage', -13.9, 0, 25.4, 0, 1.1); w.flock('firefly', -10.5, 0, 22, 7, 4.5);
      w.post(3.6, 0, 21, 5); w.prize(-2.5, 0, 22, 'heart'); w.spring(6.2, 0, 22.6); w.put('cobweb', -1.95, 2.4, 27, 0, 1); w.put('cobweb', 1.95, 2.4, 27, Math.PI, 1);
      // a vault in the graveyard: its gate stays up only while something heavy is on the button, so a crate has to be carried there
      { const vx = 10.5, vz = 26.8, wall = { material: 'blocks', overlay: 'moss', overlayAmount: 0.5 }; w.add(at(box(0.5, 3, 3.6, 2), vx - 1.85, 1.5, vz), wall); w.add(at(box(0.5, 3, 3.6, 2), vx + 1.85, 1.5, vz), wall); w.add(at(box(4.2, 3, 0.5, 2), vx, 1.5, vz + 1.9), wall); w.add(at(box(4.4, 0.4, 4.2, 2), vx, 3.2, vz), 'shingles');
        w.gate(vx, 0, vz - 1.7, 0, 'vault', 3.2, 3); w.button(vx + 3.6, 0, vz - 3, 'vault', 'while'); w.chest(vx, 0, vz + 0.6, Math.PI, 'gem'); w.sign(vx - 3.2, 0, vz - 3, 0.3, 'The vault opens while something heavy rests on the button.'); }
      w.scatter(26, (x, y, z, n) => w.breakable('tuft', x, y, z, { ry: n, loot: n % 5 === 0 ? 1 : 0 }), 8); w.scatter(7, (x, y, z, n) => w.put(['rubble', 'brokenpillar', 'deadtree', 'statue'][n % 4], x, y, z, n, 1), 10); w.scatter(4, (x, y, z, n) => (n % 2 ? w.pot(x, y, z, 1) : w.breakable('bonepile', x, y, z, { loot: 2 })), 11); w.scatter(2, (x, y, z) => w.flock('firefly', x, y, z, 5, 4), 12);
      for (const [x, z] of [[-9, 22], [-11, 24.5], [-8, 26]]) w.put('gravestone', x, 0, z, w.rnd(x) - 0.5, 1);
      for (const [x, z] of [[0, 4], [0, 1], [0, -2]]) w.gem(x, Y0, z);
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
      w.mover(box(5.2, 2.7, 0.3, 2, 1), 'door', { kind: 'door', path: [[0, Y + 1.35, 12], [0, Y + 4.2, 12]] }); add(at(box(6.5, 0.6, 1), 0, 3.1, 12), 'trim');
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
  depot: world({
    label: 'Depot (indoors, doors and rooms)', style: 'ge', hero: 'agent', sky: 0x2a323c, fog: [70, 220], view: [[24, 34, 40], [0, 0, -8]], spawn: [0, 22, 0], texScale: 0.5,
    light: { sun: [1.25, 1.22, 1.15], shade: [0.5, 0.54, 0.64] },
    build(w) {
      w.terraces({ heights: [-1, 0, 4.2], rep: 5, top: 'concrete', cliff: 'concrete', map: `
        22222222222222
        21111111111112
        21111111111112
        21111111111112
        21111111111112
        21111111111112
        21111111111112
        21111111111112
        21111111111112
        21111111111112
        21111111111112
        21111111111112
        21111111111112
        22222222222222` });
      w.sky({ material: 'gradient', colorA: [0.1, 0.12, 0.16], colorB: [0.02, 0.03, 0.05] });
      // rooms: a corridor up the middle, two rooms each side, a vault at the far end. Each room has its own tint on the same grey plates.
      const TAN = [1, 0.9, 0.72], OLIVE = [0.8, 0.96, 0.74], BLUE = [0.74, 0.86, 1.05], RUST = [1.05, 0.78, 0.62], OUT = [0.84, 0.85, 0.88], HALL = [0.98, 0.98, 0.96], GOLD = [1.05, 0.95, 0.66], D = 0.75;
      const P = (x0, z0, x1, z1, tint, back) => w.plates(x0, z0, x1, z1, { tint, back }); // tint is the face on the left of the direction of travel seen from above with +z towards the viewer, back the other
      const lintel = (x, z, ry, tint, back) => w.add(at(box(2 * D, 1, 0.4, 2 * D, 1), x, 2.9, z, ry), { material: 'plate', kind: 3 }, { tint, tintBack: back, front: [Math.sin(ry), Math.cos(ry)], ao: [-1, 3.4] });
      P(-18, 6, -2, 6, OUT, TAN); P(-2, 6, -D, 6, OUT, HALL); P(D, 6, 2, 6, OUT, HALL); P(2, 6, 18, 6, OUT, BLUE); lintel(0, 6, 0, OUT, HALL);
      P(-18, -24, -2, -24, OLIVE, OUT); P(-2, -24, 2, -24, GOLD, OUT); P(2, -24, 18, -24, RUST, OUT);
      P(-18, -24, -18, -6, OUT, OLIVE); P(-18, -6, -18, 6, OUT, TAN); P(18, -24, 18, -6, RUST, OUT); P(18, -6, 18, 6, BLUE, OUT);
      for (const [sx, a, b] of [[-1, TAN, OLIVE], [1, BLUE, RUST]]) {
        const x = 2 * sx, Q = (z0, z1, room, hall = HALL) => (sx < 0 ? P(x, z0, x, z1, hall, room) : P(x, z0, x, z1, room, hall));
        Q(6, D, a); Q(-D, -6, a); Q(-6, -12 + D, b); Q(-12 - D, -16, b); Q(-16, -24, b, GOLD);
        lintel(x, 0, Math.PI / 2, sx < 0 ? HALL : a, sx < 0 ? a : HALL); lintel(x, -12, Math.PI / 2, sx < 0 ? HALL : b, sx < 0 ? b : HALL);
        if (sx < 0) P(x, -6, -18, -6, b, a); else P(x, -6, 18, -6, a, b);
      }
      P(-2, -16, -D, -16, HALL, GOLD); P(D, -16, 2, -16, HALL, GOLD); lintel(0, -16, 0, HALL, GOLD);
      const DIM = (t, f = 1.5) => t.map((c) => c * f); // a ceiling is in shade, so its tint is raised to read as lit from below
      w.ceiling(-18, -6, -2, 6, 3.4, { tint: DIM(TAN) }); w.ceiling(2, -6, 18, 6, 3.4, { tint: DIM(BLUE) }); w.ceiling(-18, -24, -2, -6, 3.4, { tint: DIM(OLIVE) }); w.ceiling(2, -24, 18, -6, 3.4, { tint: DIM(RUST) }); w.ceiling(-2, -16, 2, 6, 3.4, { tint: DIM(HALL), lights: 4.4 }); w.ceiling(-2, -24, 2, -16, 3.4, { tint: DIM(GOLD), lights: 4 });
      w.flat(0, 0.03, -9, 3.6, 30, 'tread', 1.8); w.flat(0, 0.035, 6, 1.5, 0.8, 'hazard', 0.75); w.flat(0, 0.035, -16, 1.5, 0.8, 'hazard', 0.75);
      for (const z of [0, -12]) for (const x of [-2, 2]) w.flat(x, 0.035, z, 0.8, 1.5, 'hazard', 0.75);
      for (const z of [3, -3, -9, -14]) w.add(at(box(4.0, 0.25, 0.3, 1.1, 0.25), 0, 3.26, z), 'hazard', { nonsolid: true, ao: [0, 3.6] });
      // doors: the front, barracks, control room and machine hall open as you come; the store needs the switch in the control room, the vault needs a weight on the plate in the machine hall
      w.door(0, 0, 6, 0, 0); w.door(-2, 0, 0, Math.PI / 2, 1); w.door(2, 0, 0, Math.PI / 2, 2); w.door(2, 0, -12, Math.PI / 2, 3); w.door(-2, 0, -12, Math.PI / 2, 4, 'store'); w.door(0, 0, -16, 0, 5, 'vault');
      for (const [x, z, ry, v] of [[-1.5, 6.25, 0, 3], [1.5, 6.25, 0, 0], [-1.78, 1.4, Math.PI / 2, 8], [1.78, 1.4, -Math.PI / 2, 13], [-1.78, -10.6, Math.PI / 2, 1], [1.78, -10.6, -Math.PI / 2, 18], [1.2, -15.78, 0, 5], [-1.78, -4, Math.PI / 2, 2], [1.78, -8, -Math.PI / 2, 7]]) w.fam('wallsign', x, 1.9, z, ry, v);
      w.put('beacon', -1.78, 2.75, -12, Math.PI / 2); w.put('beacon', 0, 2.75, -15.78, 0); w.put('wallvent', 1.78, 2.4, 4, -Math.PI / 2); w.put('wallvent', -1.78, 2.4, -8, Math.PI / 2);
      // barracks (west, front): lockers, desks, a television
      for (let i = 0; i < 9; i++) { const z = 4.6 - i * 0.5, id = w.fam('locker', -17.5, 0, z, Math.PI / 2, i * 5 + (i > 5 ? 1 : 0), 1, i === 3 || i === 7 ? { kind: 'break', rad: 0.4, solid: true } : null); if (i === 3 || i === 7) w.loot(id, -16.6, 0, z, i === 3 ? 3 : 'heart'); }
      for (const [x, z, ry] of [[-10, 3.5, 0], [-6.5, -3, Math.PI]]) { w.put('desk', x, 0, z, ry); w.put('chair', x, 0, z + (ry ? 0.7 : -0.7), ry); } // a chair faces its desk, and whoever is posted there is put on the same spot
      w.put('tvset', -10.3, 0.86, 3.5, 0.3, 0.8); w.fam('cabinet', -14, 0, 5.4, Math.PI, 0); w.fam('cabinet', -13.4, 0, 5.4, Math.PI, 1); w.fam('shelf', -9, 0, -5.5, 0, 1);
      w.fam('cardbox', -4, 0, 4.6, 0.3, 2, 1, { kind: 'break', rad: 0.4 }); w.fam('cardbox', -4.9, 0, 4.9, 1.1, 0, 1, { kind: 'break', rad: 0.4 }); w.put('boxstack', -15.5, 0, -4.4, 0.4);
      w.npc('guard', -12, 0, 0, 1, { roam: 2.5, vary: 3, say: 'Locker 44 and locker 61 have something in them. Hit them.' }); w.staff('guard', -10, 0, 2.8, 0, 'seat', { vary: 12 }); w.staff('clerk', -6.5, 0, -2.3, Math.PI, 'desk', { vary: 4 }); w.coins('line', -8, null, 0.5, { n: 5, r: 1.2, ry: Math.PI / 2 });
      // control room (east, front): terminals along the wall, screens above, the switch for the store
      for (let i = 0; i < 6; i++) { w.fam('terminal', 5 + i * 2.1, 0, 5.3, Math.PI, i); w.fam('monitor', 5 + i * 2.1, 2.5, 5.75, Math.PI, i + 2); }
      for (let i = 0; i < 4; i++) w.fam('monitor', 17.75, 1.9, 3.5 - i * 1.6, -Math.PI / 2, i * 3 + 1);
      for (const [x, z] of [[8, 0], [12.5, 0], [8, -3.4], [12.5, -3.4]]) { w.put('desk', x, 0, z, Math.PI); w.put('chair', x, 0, z + 0.75, Math.PI); }
      w.button(15.5, null, -3.5, 'store'); w.fam('wallsign', 15.5, 1.6, -5.78, 0, 6); w.fam('cabinet', 17.4, 0, -4.8, -Math.PI / 2, 2); w.npc('clerk', 10.5, 0, 2.2, 0, { roam: 2, vary: 2, say: 'The store door is worked from the floor switch by the arrow.' }); for (const [i, v] of [[0, 1], [2, 5], [3, 8], [5, 11]]) w.staff('worker', 5 + i * 2.1, 0, 4.42, 0, 'work', { vary: v }); for (const [x, z, v] of [[8, 0.75, 6], [12.5, -2.65, 9], [8, -2.65, 14]]) w.staff('clerk', x, 0, z, Math.PI, 'desk', { vary: v });
      w.coins('line', 6, null, 2.8, { n: 6, r: 1.5 });
      // store (west, back): crates in rows, drums, boxes on shelves; one crate you can carry
      for (let i = 0; i < 14; i++) { const cx = -15.5 + (i % 5) * 2.6, cz = -9 - Math.floor(i / 5) * 3.4, up = i % 4 === 1; const id = w.fam('mcrate', cx, 0, cz, (i % 3) * 0.2, i, 1, { kind: 'break', rad: 0.5, solid: true }); if (i % 3 === 0) w.loot(id, cx, 0, cz, i % 2 ? 'heart' : 3); if (up) w.fam('mcrate', cx + 0.95, 0, cz, 0.1, i + 7); }
      for (let i = 0; i < 7; i++) w.fam('fueldrum', -16.9 + (i % 4) * 0.72, 0, -22.6 + Math.floor(i / 4) * 0.74, i, i, 1, { kind: 'break', rad: 0.34, solid: true });
      w.fam('shelf', -9, 0, -23.4, 0, 2); w.fam('shelf', -6.6, 0, -23.4, 0, 3); w.put('boxstack', -4.2, 0, -22.6, 1); w.put('boxstack', -3.6, 0, -18.4, 2.2); w.carry('crate', -5, 0, -9.5); w.coins('ring', -10, null, -20.5, { n: 8, r: 1.6 });
      // machine hall (east, back): tanks, a gear, steam; the plate that holds the vault open
      w.put('tank', 14.5, 0, -20, 0, 1.1); w.put('tank', 14.5, 0, -15.5, 0, 0.9); w.put('gear', 17.4, 2.2, -10, -Math.PI / 2, 1.2); w.put('valve', 6, 0, -23, 0, 1); w.put('girder', 9.5, 0, -18, 0.2, 1);
      w.smoke(6.2, 1.2, -22.6, { rise: 1.6, life: 1.6, every: 0.35 }); w.fire('flamejet', 10.5, null, -22.5, { period: 4 });
      w.button(8, null, -10, 'vault', 'while'); w.fam('wallsign', 8, 1.6, -6.22, Math.PI, 15); w.put('barrier', 5.2, 0, -14.5, Math.PI / 2); w.fam('fueldrum', 4.2, 0, -22.4, 0, 3); w.fam('fueldrum', 4.9, 0, -22.9, 1, 4);
      w.enemy('robot', 12.5, 0, -19, { roam: 2.5, vary: 5 }); w.staff('worker', 6, 0, -21.9, Math.PI, 'work', { vary: 17, say: 'That machine has gone wrong. Keep it off the plate.' }); w.staff('guard', 0, 0, -14.6, 0, 'guard', { fights: true, vary: 30 });
      // vault
      w.chest(0, 0, -22.6, 0, 8); w.coins('line', 0, null, -19.5, { n: 4, r: 1.1, ry: Math.PI / 2 }); w.put('beacon', -1.78, 2.4, -20, Math.PI / 2); w.put('beacon', 1.78, 2.4, -20, -Math.PI / 2);
      // yard: stacked crates, drums, barriers, a guard post
      for (let i = 0; i < 10; i++) { const x = -22 + (i % 5) * 1.05 + Math.floor(i / 5) * 0.3, z = 14 + Math.floor(i / 5) * 1.1; w.fam('mcrate', x, i > 7 ? 0.9 : 0, i > 7 ? 14.3 : z, i * 0.07, i + 3); }
      for (let i = 0; i < 6; i++) w.fam('fueldrum', 21 + (i % 3) * 0.7, 0, 10 + Math.floor(i / 3) * 0.7, i, i + 2, 1, { kind: 'break', rad: 0.34, solid: true });
      w.put('barrier', -4, 0, 12, 0.1); w.put('barrier', 4, 0, 12, -0.1); w.put('barrier', 12, 0, 20, 0.6); w.put('boxstack', 8, 0, 8.2, 0.3); w.put('boxstack', -9, 0, 8, 2);
      for (let i = 0; i < 5; i++) w.fam('cardbox', 15 + (i % 3) * 0.8, 0, 24 + Math.floor(i / 3) * 0.8, i, i, 1, { kind: 'break', rad: 0.4 });
      w.put('lamp', -6, 0, 9, 0, 1.2); w.put('lamp', 6, 0, 9, 0, 1.2); w.put('lamp', -20, 0, 24, 0, 1.2); w.put('lamp', 20, 0, 24, 0, 1.2);
      w.sign(2.4, 0, 19.5, -0.4, 'The store is locked from the control room. The vault at the end of the corridor opens only while something heavy sits on the plate in the machine hall.');
      w.staff('guard', -1.6, 0, 7.2, 0, 'guard', { fights: true, vary: 1, say: 'Front door opens by itself. Mind the machines.' }); w.staff('guard', 1.6, 0, 7.2, 0, 'guard', { fights: true, vary: 7 }); w.npc('guard', -12, 0, 16, 1, { fights: true, roam: 6, vary: 21 }); w.npc('guard', 12, 0, 20, 2, { fights: true, roam: 6, vary: 16 }); w.npc('worker', 18, 0, 13, 0, { roam: 3, vary: 3, say: 'Those drums are for the machine hall. Do not kick them.' });
      w.coins('ring', 0, null, 16, { n: 8, r: 2.4 }); w.coins('line', -14, null, 20, { n: 5, r: 1.4 }); w.coins('arc', 14, null, 14, { n: 5, r: 1.4, h: 1.6 });
      w.enemy('robot', -15, 0, 22, { roam: 5, vary: 2 }); w.enemy('beetle', 18, 0, 17, { vary: 3 }); w.enemy('slime', -24, 0, 9, { vary: 4 }); w.spring(24, null, 26); w.prize(-12, null, 12, 3); w.pot(10, null, 26, 1);
    },
  }),
  snow: world({
    label: 'Snow peak', style: 'bk', sky: 0xa9c4e6, fog: [45, 150], view: [[16, 54, 90], [0, 5, -4]], spawn: [0, 24, 0], texScale: 0.35,
    light: { sun: [1, 1, 1], shade: [0.2, 0.26, 0.55] },
    build(w) {
      const snowcap = (material, amount = 0.6) => ({ material, overlay: 'snowtop', overlayAmount: amount });
      w.terraces({ heights: [-0.6, 0, 2.6, 5.4, 8.4, 11.8, 16], rep: 6, jitter: 0.5, top: (l) => (l === 0 ? 'ice' : 'snow'), cliff: (l) => (l >= 4 ? 'rock' : { material: 'rock', overlay: 'cracks', overlayAmount: 0.4 }),
        blend: { spec: 'rock', at: (x, z) => sstep(0.62, 0.8, hash(Math.round(x / 2.5), Math.round(z / 2.5), 77)) },
        ramps: [[5, 7, 'W'], [4, 4, 'W'], [3, 3, 'N'], [9, 2, 'N'], [8, 9, 'E']], grow: { pad: 5, lo: 2, hi: 5, rim: 6 }, map: `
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
      w.sky({ material: 'skyline', colorA: [0.55, 0.7, 0.92], colorC: [0.75, 0.8, 0.9] }); w.ladder(-4.07, 0, 22, 2.6, Math.PI / 2); w.carry('crate', 1.5, 0, 22.5); w.carry('crate', -1.5, 0, 21.5);
      w.enemy('critter', 3, 0, 14); w.npc('villager', -2, 0, 9, 0.5, { roam: 3, say: 'Cold enough for you? The summit is past the bridge.' }, { 0: { material: 'fur', colorA: [0.8, 0.8, 0.85] } }); w.npc('sprout', 2, 0, 4, 0, { roam: 3, say: 'Press Shift in the air to slam down.' });
      w.sign(-3, 0, 20, 0.2, 'Snow peak. Grab a ledge by jumping at it, then push forward to climb up.');
      w.scatter(18, (x, y, z, n) => w.put('pine', x, y - 0.05, z, n, 1.5 + (n % 4) * 0.3, { 1: snowcap('grass', 0.7) }), 1); w.scatter(6, (x, y, z, n) => w.put('rock', x, y, z, n, 1 + (n % 3) * 0.4, { 0: n % 2 ? 'crystal' : 'rock' }), 2);
      w.scatter(12, (x, y, z) => w.gem(x, y, z), 3); w.scatter(9, (x, y, z, n) => w.enemy(['critter', 'block', 'beetle', 'slime', 'spitter', 'ogre'][n % 6], x, y, z, n % 6 === 3 ? { over: { 0: { material: 'flatcolor', colorA: [0.6, 0.85, 0.95] }, 1: { material: 'eye', kind: 0, colorA: [0.6, 0.85, 0.95], colorC: [0.1, 0.1, 0.2] } } } : n % 6 === 5 ? { roam: 3, vary: n, over: { 0: { material: 'fur', colorA: [0.85, 0.87, 0.92] }, 2: { material: 'fur', colorA: [0.85, 0.87, 0.92] } } } : { vary: n + 1 }), 4); w.put('lamp', 2.5, 0, 6, 0, 1);
      { const [cx, cy, cz] = w.cell(9, 1, 0, 1); w.chest(cx, cy, cz, 3, 5); }
      // lived in (WORLDS.md)
      w.coins('line', 0.6, 0, 19.5, { n: 5, r: 1.4 }); w.coins('ring', 2, 0, 3.6, { n: 8, r: 2.2 }); w.scatter(9, (x, y, z, n) => w.coins(['ring', 'line', 'arc'][n % 3], x, null, z, { n: 5, r: 1.0, ry: n * 1.3, h: 1.6 }), 7);
      w.breakable('snowman', -3, 0, 14, { loot: 1, ry: 0.4 }); w.breakable('snowman', 4.4, 0, 7.6, { loot: 'heart', ry: -0.6 }); w.scatter(5, (x, y, z, n) => w.breakable('snowman', x, y, z, { ry: n, loot: n % 2 ? 2 : 0 }), 9);
      w.scatter(10, (x, y, z, n) => w.breakable('icicles', x, y, z, { ry: n, loot: n % 3 === 0 ? 1 : 0, rad: 0.5 }), 8); w.scatter(10, (x, y, z, n) => w.put('snowdrift', x, y, z, n, 0.8 + (n % 3) * 0.3), 10); w.scatter(2, (x, y, z, n) => w.put(n ? 'tent' : 'igloo', x, y, z, n * 2 + 1, 1.1), 11);
      w.pot(-4, 0, 5, 1); w.pot(-3.2, 0, 3.4, 'heart'); w.drop('sled', -3.4, 7.4, 0.8); w.drop('woodpile', -6.6, 6, 1.3, 1, { 0: snowcap('woodgrain', 0.5) }); w.fire('campfire', 1.6, 0, 9.6); w.smoke(1.6, 1.1, 9.6, { rise: 1.2, life: 2.5, every: 0.5 }); w.put('log', 3.3, 0, 10.6, 1.1, 0.8, { 0: snowcap('bark', 0.6) });
      w.prize(-1.5, 0, 11.5, 3); w.prize(3, 0, 17, 'heart'); w.post(-2.5, 0, 2.6, 5); w.spring(3.8, 0, 20); w.flock('bird', 1.5, 0, 13, 4, 2.5); w.put('flagpole', 3.6, 0, 22.6, 0, 1, { 1: { material: 'curtain', colorA: [0.2, 0.4, 0.8] } });
      w.button(-1.5, 0, 16.5, 'drift', 9); w.coins('ring', -1.5, 0, 16.5, { n: 8, r: 2.1, flag: 'drift' }); w.pole(3.4, 0, 14.6, 5.2); w.coins('stack', 3.95, 0, 15, { n: 5 });
      for (const [x, z] of [[-1, 16], [-1, 13], [-4, 6], [1, 2]]) w.gem(x, 0, z);
      w.put('house', ...w.cell(5, 4, 2, 0), 0.2, 1.3, { 0: { material: 'planks' }, 1: snowcap('shingles', 0.8) });
      w.put('tower', ...w.cell(6, 1, 2.5, 0), 0, 2.2, { 0: snowcap('blocks', 0.4) });
      w.put('bridge', 5, -0.2, -7.5, 0, 1.3); w.put('fence', -4, 0, 12, 0.3);
      w.put('crate', -5, 0, 4, 0.3, 0.65); w.put('barrel', -6.2, 0, 3.2, 0, 0.75);
      for (const [i, j] of [[4, 6], [3, 9], [10, 5], [2, 5], [11, 9], [9, 3], [2, 2], [12, 3], [1, 8], [12, 11], [7, 2]]) { const [x, y, z] = w.cell(i, j, w.rnd(i) * 2 - 1, w.rnd(j + 3) * 2 - 1); w.put('pine', x, y - 0.05, z, w.rnd(i + j) * 6, 1.5 + w.rnd(i * 3 + j) * 1, { 1: snowcap('grass', 0.7) }); }
      for (const [i, j, m] of [[6, 8, 'crystal'], [9, 6, 'rock'], [4, 3, 'crystal'], [10, 9, 'rock']]) { const [x, y, z] = w.cell(i, j, 1, -1); w.put('rock', x, y, z, i, 1 + w.rnd(i), { 0: m }); }
    },
  }),
  foundry: world({
    label: 'Lava foundry', style: 'bk', sky: 0x2a1410, fog: [40, 130], view: [[38, 44, 76], [0, 3, -2]], spawn: [0, 1.5, 0], texScale: 0.35,
    light: { sun: [1, 0.82, 0.62], shade: [0.16, 0.08, 0.2], under: { y: 0, range: 3.2, color: [0.9, 0.38, 0.06] } },
    build(w) {
      const crust = { material: 'rock', overlay: 'cracks', overlayAmount: 0.8 };
      w.terraces({ heights: [0, 1.2, 3, 6, 10, 15], rep: 6, jitter: 0.5, base: -0.3, top: crust, cliff: crust, grow: { pad: 5, lo: 1, hi: 4, rim: 5, holes: 0.42 }, map: `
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
      w.sky({ material: 'skyline', colorA: [0.3, 0.08, 0.05], colorB: [0.9, 0.4, 0.1], colorC: [0.08, 0.04, 0.05] }); w.carry('crate', 1.5, 0.02, -5); w.carry('crate', -1.5, 0.02, -4.5);
      w.flat(0, 0, 0, 122, 122, 'lava', 6);
      w.npc('robot', 2, 1.25, 16, Math.PI, { roam: 1.5, say: 'UNIT 7. The moving decks run on a fixed timetable. Do not fall.' }); w.npc('robot', -11, 1.25, 0.2, 1.2, { say: 'FURNACE STACK IS NORTH. LAVA IS EVERYWHERE ELSE.' });
      w.mover(box(3, 0.4, 3, 1, 1), 'hazard', { path: [[15.5, 1, 3], [25, 1, 3]], period: 8 }); w.mover(box(3, 0.4, 3, 1, 1), 'hazard', { path: [[-15.5, 1, -2], [-26, 1, -2]], period: 9 }); w.mover(box(3, 0.4, 3, 1, 1), 'hazard', { path: [[0, 1, 21.5], [0, 3.2, 28]], period: 7 });
      w.scatter(14, (x, y, z) => w.gem(x, y, z), 3); w.scatter(8, (x, y, z, n) => w.put(n % 3 ? 'rock' : 'crate', x, y, z, n, 1 + (n % 3) * 0.4, n % 3 ? { 0: crust } : {}), 2); w.scatter(4, (x, y, z, n) => w.enemy(n % 2 ? 'ember' : 'slime', x, y, z, n % 2 ? { roam: 0 } : { roam: 3, over: { 0: { material: 'flatcolor', colorA: [0.95, 0.35, 0.1] }, 1: { material: 'eye', kind: 0, colorA: [0.95, 0.35, 0.1], colorC: [0.2, 0.05, 0.02] } } }), 4); w.scatter(5, (x, y, z, n) => (n % 2 ? w.enemy('chomper', x, y, z, { vary: n + 1 }) : w.enemy('critter', x, y, z, { over: { 0: { material: 'visage', seed: 2, colorA: [0.75, 0.2, 0.1] } } })), 4);
      // lived in (WORLDS.md): machines that move, fire on a timer, things to collect over the gaps
      const D = 1.25; w.chest(0, D, 19.3, Math.PI, 5); w.fire('flamejet', -1.3, D, 11, { period: 3 }); w.fire('flamejet', 1.3, D, 15, { period: 3.6 }); w.put('girder', 0, D, 17, 0, 1); w.put('gear', -3.4, D, 3.5, 0, 1); w.put('gear', -9, D, 0.6, Math.PI / 2, 0.8);
      w.put('tank', -9.4, D, -4, 0, 0.7); w.put('valve', 12.6, D, 5.6, Math.PI, 1); w.put('crane', 12.4, D, -0.2, Math.PI, 0.9); w.fam('terminal', 12.7, D, 2.6, -Math.PI / 2, 2); w.fam('wallsign', 12.2, D + 2.2, 4.2, -Math.PI / 2, 0); w.put('vent', 2.7, D, -1, 0, 1); w.smoke(2.7, 1.45, -1, { color: [0.9, 0.9, 0.95], rise: 2.6, life: 1.1, every: 0.12 });
      for (const [x, z, l] of [[-12.6, 0.3, 1], [-13, -0.7, 0], [-3, -3, 1]]) w.breakable('fueldrum', x, D, z, { loot: l, over: family('fueldrum', Math.round(x * 3 + 40)) }); // one drum mesh, a different paint and label each (props4.js)
      w.coins('line', -6, 1.55, -1, { n: 4, ry: Math.PI / 2, r: 1.1 }); w.coins('line', 5.8, 1.55, 1.5, { n: 4, ry: Math.PI / 2, r: 1.1 }); w.coins('line', 0, D, 13, { n: 7, r: 1.6 }); w.coins('line', 20, 1.5, 3, { n: 5, ry: Math.PI / 2, r: 1.7 }); w.coins('line', -20.5, 1.5, -2, { n: 5, ry: Math.PI / 2, r: 1.7 });
      w.prize(-2.4, D, -1.5, 3); w.prize(10.5, D, 4.5, 'heart'); w.spring(2.8, D, 3); w.pole(8.3, D, 5.8, 5.5); w.coins('stack', 8.85, D, 6.2, { n: 5 });
      // a way out over the lava: three plates that drop away under you, then a turntable with the prize on it
      for (let i = 0; i < 3; i++) w.mover(box(2, 0.3, 2, 1, 1), 'hazard', { kind: 'fall', path: [[5.6 + i * 2.5, 1.2 + i * 0.25, -3 - i * 2.3]] });
      w.mover(cyl(2.0, 2.0, 0.4, 10, 6, 0.4), { material: 'diamonds', colorA: [0.45, 0.4, 0.36] }, { kind: 'spin', rate: 0.6, path: [[12.6, 1.9, -10.4]] }); w.gem(12.6, 2.2, -10.4); w.coins('ring', 12.6, 2.15, -10.4, { n: 6, r: 1.5 });
      w.button(-12.4, D, -4.2, 'deck', 10); w.coins('arc', 0, 2.2, -5.6, { n: 6, r: 1.0, h: 1.4, flag: 'deck' });
      w.scatter(3, (x, y, z, n) => { w.put('chimney', x, y, z, 0, 1.5); w.smoke(x, y + 7.9, z, { color: [0.3, 0.26, 0.26], rise: 2.2, life: 4, every: 0.25 }); }, 9); w.scatter(7, (x, y, z, n) => w.coins(['ring', 'line', 'arc'][n % 3], x, null, z, { n: 5, r: 1.0, ry: n * 1.3, h: 1.6 }), 7); w.scatter(5, (x, y, z, n) => (n % 2 ? w.put('tank', x, y, z, n, 0.8) : w.breakable(n % 4 ? 'fueldrum' : 'mcrate', x, y, z, { loot: 2, over: family(n % 4 ? 'fueldrum' : 'mcrate', n) })), 10);
      for (const [x, z] of [[9, -6], [-7, 8], [8, 12], [-18, 3], [-6, -14]]) w.smoke(x, 0.2, z, { color: [1, 0.5, 0.1], rise: 1.8, life: 1.4, every: 0.6 });
      for (const [x, z] of [[-2.2, 7.5], [2.2, 7.5], [-2.2, 19], [2.2, 19]]) w.put('torch', x, 1.25, z, 0, 1.2);
      for (const [x, z] of [[0, 9], [0, 12], [10.5, 5], [-11, -4]]) w.gem(x, 1.25, z);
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
  // worlds made from a number (worldgen.js): a new place for every seed, checked to be walkable before anything is put in it
  ...Object.fromEntries(Object.entries(BIOMES).map(([k, B]) => ['gen_' + k, world({ label: B.label, style: B.style, sky: B.sky, fog: B.fog, lighting: B.lighting, light: B.light, texScale: B.texScale, seeded: true, view: [[44, 58, 92], [0, 3, 0]], build: (w) => buildOutdoor(w, B) })])),
  gen_depot: world({ label: 'Generated: depot', style: 'ge', hero: 'agent', sky: 0x2a323c, fog: [70, 220], texScale: 0.5, seeded: true, view: [[24, 34, 40], [0, 0, -8]], light: { sun: [1.25, 1.22, 1.15], shade: [0.5, 0.54, 0.64] }, build: (w) => buildIndoor(w, { at, box }) }),
};
