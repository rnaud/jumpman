// Worlds made from a number. Two planners (open country on stepped ground; a building of rooms off a corridor) and the dressing for each biome.
// The planners are plain arithmetic with no drawing in them, so they can be run and checked by the thousand (worldgen.test.mjs).
//
// The order of work follows what hand-built levels do (WORLDGEN.md): big land masses first; then the few places that matter, each put where it is
// because of the others (a safe start, a camp a short walk away, the landmark far off and high up, a puzzle off the road, a secret as far from the
// road as the ground allows); then the roads between them, which decide where the ramps go; then a check that every place can be walked to and
// back from; and only then the trees, coins and creatures, which may never stand on a road or a reserved place. Each stage draws its numbers from
// its own stream, so changing the trees does not move the camp.

const TAU = Math.PI * 2;
/** A stream of numbers in 0..1 named by a seed and a word. */
export function stream(seed, name) {
  let h = 2166136261 ^ (seed | 0); for (let i = 0; i < name.length; i++) { h ^= name.charCodeAt(i); h = Math.imul(h, 16777619); }
  let s = h | 0; const r = () => { let v = (s = (s + 0x6d2b79f5) | 0); v = Math.imul(v ^ (v >>> 15), v | 1); v ^= v + Math.imul(v ^ (v >>> 7), v | 61); return ((v ^ (v >>> 14)) >>> 0) / 4294967296; };
  r(); r(); return Object.assign(r, { int: (a, b) => a + Math.floor(r() * (b - a + 1)), pick: (l) => l[Math.floor(r() * l.length) % l.length], chance: (p) => r() < p });
}
const cellHash = (i, j, s) => { let h = Math.imul(i * 374761393 + j * 668265263 + s * 2147483647, 1274126177); h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
/** Smooth noise on a grid of the given spacing. */
const noise = (x, y, s) => { const a = Math.floor(x), b = Math.floor(y), fx = x - a, fy = y - b, u = fx * fx * (3 - 2 * fx), v = fy * fy * (3 - 2 * fy), m = (p, q, t) => p + (q - p) * t; return m(m(cellHash(a, b, s), cellHash(a + 1, b, s), u), m(cellHash(a, b + 1, s), cellHash(a + 1, b + 1, s), u), v); };
const DIRS = [['N', 0, -1], ['E', 1, 0], ['S', 0, 1], ['W', -1, 0]];

/** Lay out one open-country world. B: the biome (see BIOMES). Returns null if this attempt cannot be made to work. */
function attemptOutdoor(seed, attempt, B) {
  const N = B.size || 18, TOP = B.heights.length - 1, salt = [...B.label].reduce((n, c) => n + c.charCodeAt(0), 0), key = seed * 131 + attempt * 7919 + salt * 31, T = stream(seed, B.label + ':terrain:' + attempt), S = stream(seed, B.label + ':sites:' + attempt); // the same number is a different place in each kind of country
  const inside = (i, j) => i >= 0 && j >= 0 && i < N && j < N, edge = (i, j) => Math.min(i, j, N - 1 - i, N - 1 - j), d2 = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);
  // where the start and the landmark go decides the lie of the land: low and open at one end, rising to the far corner
  const side = T.int(0, 3), turn = ([i, j]) => [[i, j], [N - 1 - j, i], [N - 1 - i, N - 1 - j], [j, N - 1 - i]][side];
  const home = turn([T.int(4, N - 5), N - 4]), summit = turn([T.int(3, N - 4), T.int(3, 5)]);
  if (d2(home, summit) < N * 0.5) return null;
  const lv = Array.from({ length: N }, () => new Array(N).fill(1)), rim = new Set();
  for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
    const e = edge(i, j);
    if (e === 0 || (e <= 2 && noise(i / 2.3, j / 2.3, key + 5) > (e === 1 ? 0.42 : 0.7) && d2([i, j], home) > 3.5)) { lv[j][i] = TOP; rim.add(i + ',' + j); continue; } // a wall of uneven thickness, so the edge of the world is not a square
    const dh = d2([i, j], home), ds = d2([i, j], summit);
    let h = 1 + (B.relief ?? 2.3) * noise(i / 4.6, j / 4.6, key) + 1.1 * noise(i / 2.2, j / 2.2, key + 1) - 0.9 + (TOP - 2.2) * Math.exp(-(ds * ds) / 14);
    h = 1 + (h - 1) * (1 - Math.exp(-(dh * dh) / 16)); // level ground round the start
    lv[j][i] = Math.max(1, Math.min(TOP - 1, Math.round(h)));
  }
  // a pond, a frozen lake or pools of lava: a blob with a wavy edge, away from the start and the landmark
  const wet = new Set(); let lake = null;
  const blobs = B.holes ? T.int(4, 6) : B.lake ? 1 : 0;
  for (let n = 0; n < blobs; n++) {
    let c = null; for (let k = 0; k < 40 && !c; k++) { const q = [T.int(3, N - 4), T.int(3, N - 4)]; if (d2(q, home) > 4.5 && d2(q, summit) > 4 && (B.holes || d2(q, home) < 9)) c = q; }
    if (!c) continue; const r = B.holes ? 1.3 + T() * 1.5 : 1.8 + T() * 1.2, ph = T() * TAU; if (!B.holes) lake = { c, r };
    for (let j = 1; j < N - 1; j++) for (let i = 1; i < N - 1; i++) { const a = Math.atan2(j - c[1], i - c[0]); if (d2([i, j], c) < r * (1 + 0.25 * Math.sin(3 * a + ph)) && !rim.has(i + ',' + j) && d2([i, j], home) > 3 && d2([i, j], summit) > 2.5) wet.add(i + ',' + j); }
  }
  for (const k of wet) { const [i, j] = k.split(',').map(Number); lv[j][i] = 0; for (const [, di, dj] of DIRS) if (inside(i + di, j + dj) && !wet.has((i + di) + ',' + (j + dj)) && !rim.has((i + di) + ',' + (j + dj))) lv[j + dj][i + di] = 1; } // the shore is one low shelf
  // no shelves one cell wide: big flat forms, as the games build them
  for (let pass = 0; pass < 2; pass++) for (let j = 1; j < N - 1; j++) for (let i = 1; i < N - 1; i++) {
    if (rim.has(i + ',' + j) || wet.has(i + ',' + j)) continue; const near = DIRS.map(([, di, dj]) => [i + di, j + dj]).filter(([a, b]) => !rim.has(a + ',' + b) && !wet.has(a + ',' + b)).map(([a, b]) => lv[b][a]);
    if (near.length >= 3 && near.filter((v) => v === lv[j][i]).length === 0) { near.sort((a, b) => a - b); lv[j][i] = near[near.length >> 1]; }
  }
  const dry = (i, j) => inside(i, j) && !rim.has(i + ',' + j) && !wet.has(i + ',' + j), reserved = new Map();
  const claim = (c, what, r = 1) => { for (let b = -r; b <= r; b++) for (let a = -r; a <= r; a++) { if (!dry(c[0] + a, c[1] + b)) return false; } for (let b = -r; b <= r; b++) for (let a = -r; a <= r; a++) { lv[c[1] + b][c[0] + a] = lv[c[1]][c[0]]; reserved.set((c[0] + a) + ',' + (c[1] + b), what); } return true; };
  const free = (c, r = 1) => { for (let b = -r; b <= r; b++) for (let a = -r; a <= r; a++) if (!dry(c[0] + a, c[1] + b) || reserved.has((c[0] + a) + ',' + (c[1] + b))) return false; return true; };
  lv[home[1]][home[0]] = 1; if (!claim(home, 'home') || !free(summit)) return null;
  lv[summit[1]][summit[0]] = Math.max(lv[summit[1]][summit[0]], Math.min(TOP - 1, 3)); claim(summit, 'summit');
  // the other places are scored against the ones already there
  const best = (score, r = 1) => { let top = -1e9, at = null; for (let j = 2; j < N - 2; j++) for (let i = 2; i < N - 2; i++) { if (!free([i, j], r)) continue; const s = score([i, j]) + S() * 0.6; if (s > top) { top = s; at = [i, j]; } } return at; };
  const camp = best((c) => -Math.abs(d2(c, home) - 4.2) * 2 - Math.abs(lv[c[1]][c[0]] - 1) * 3 - (d2(c, summit) < d2(home, summit) ? 0 : 2)); if (!camp || d2(camp, home) > 7) return null; claim(camp, 'camp');
  const puzzle = best((c) => -Math.abs(d2(c, home) - d2(home, summit) * 0.55) - Math.abs(d2(c, summit) - d2(home, summit) * 0.55) + Math.min(3, lineDist(c, home, summit))); if (!puzzle) return null; claim(puzzle, 'puzzle');
  // roads: the cheapest way over the ground, where a step up or down costs a ramp
  const pass = (i, j) => dry(i, j) || (B.lake === 'ice' && wet.has(i + ',' + j) && !rim.has(i + ',' + j)), road = new Set(), ramps = new Map(), routes = [];
  // Each state is a cell and the way it was entered, because a ramp is a corridor: you come onto it straight and leave it straight. A step up needs the
  // ramp under the cell you are leaving, so you must already be moving that way; a step down puts the ramp under the cell you arrive on, so the next
  // step carries straight on. No road steps on or off the side of a ramp, where the slope would leave half a wall.
  const axis = (k, di, dj) => { const d = ramps.get(k); if (!d) return true; const [, ri, rj] = DIRS.find((q) => q[0] === d); return ri * dj - rj * di === 0; };
  const walk = (from, to) => {
    const id = (i, j, d, m) => ((j * N + i) * 5 + d) * 2 + m, D = new Map([[id(from[0], from[1], 4, 0), 0]]), prev = new Map(), heap = [[0, from[0], from[1], 4, 0]]; let end = null;
    const push = (e) => { heap.push(e); let n = heap.length - 1; while (n > 0) { const p = (n - 1) >> 1; if (heap[p][0] <= heap[n][0]) break; [heap[p], heap[n]] = [heap[n], heap[p]]; n = p; } };
    const pop = () => { const top = heap[0], last = heap.pop(); if (heap.length) { heap[0] = last; let n = 0; for (;;) { let m = n; const l = 2 * n + 1, r = l + 1; if (l < heap.length && heap[l][0] < heap[m][0]) m = l; if (r < heap.length && heap[r][0] < heap[m][0]) m = r; if (m === n) break; [heap[m], heap[n]] = [heap[n], heap[m]]; n = m; } } return top; };
    while (heap.length) { const [c, i, j, din, must] = pop(), me = id(i, j, din, must); if (c > (D.get(me) ?? 1e9)) continue; if (i === to[0] && j === to[1] && !must) { end = me; break; }
      for (let d = 0; d < 4; d++) { const [, di, dj] = DIRS[d], a = i + di, b = j + dj, k = a + ',' + b, here = i + ',' + j; if (!pass(a, b) || (must && d !== din) || !axis(here, di, dj) || !axis(k, di, dj)) continue;
        const dl = lv[b][a] - lv[j][i]; let m = 0;
        if (dl > 0) { if (d !== din || must || reserved.has(here) || (ramps.has(here) && ramps.get(here) !== DIRS[d][0])) continue; }
        else if (dl < 0) { if (reserved.has(k) || (ramps.has(k) && ramps.get(k) !== DIRS[(d + 2) % 4][0])) continue; m = 1; }
        else if (ramps.has(here) || ramps.has(k)) continue; // level with a ramp cell beside it means crossing its foot or its top edge: only along it, which is never level
        const what = reserved.get(k), al = Math.abs(dl), n = c + 1 + (al === 0 ? 0 : al === 1 ? 2.5 : 2.5 + 16 * (al - 1)) + (road.has(k) ? -0.4 : 0) + (what && !(a === to[0] && b === to[1]) && what !== reserved.get(from + '') ? 1.5 : 0) + cellHash(a, b, key + 9) * 0.5, nid = id(a, b, d, m);
        if (n < (D.get(nid) ?? 1e9)) { D.set(nid, n); prev.set(nid, [me, i, j]); push([n, a, b, d, m]); } } }
    if (end === null) return null; const path = [to]; let at = end; while (prev.has(at)) { const [p, i, j] = prev.get(at); path.unshift([i, j]); at = p; } return path;
  };
  const lay = (from, to) => {
    let path = null;
    for (let tries = 0; tries < 14; tries++) { // a step of more than one shelf is cut down to one (a notch in the cliff where the road goes through), and the road is found again over the new ground
      path = walk(from, to); if (!path) return false; let cut = false;
      for (let n = 1; n < path.length && !cut; n++) { const [a, b] = path[n - 1], [c, d] = path[n], k = c + ',' + d, dl = lv[d][c] - lv[b][a]; if (Math.abs(dl) < 2) continue; if (reserved.has(k) || wet.has(k) || ramps.has(k)) return false; lv[d][c] = lv[b][a] + Math.sign(dl); cut = true; }
      if (!cut) break; if (tries === 13) return false;
    }
    for (let n = 1; n < path.length; n++) { const a = path[n - 1], b = path[n], la = lv[a[1]][a[0]], lb = lv[b[1]][b[0]]; if (la === lb) continue; const lo = la < lb ? a : b, hi = la < lb ? b : a, d = DIRS.find(([, di, dj]) => lo[0] + di === hi[0] && lo[1] + dj === hi[1])[0]; if (reserved.has(lo + '') || (ramps.has(lo + '') && ramps.get(lo + '') !== d)) return false; ramps.set(lo + '', d); }
    for (const c of path) road.add(c + ''); routes.push(path); return true;
  };
  if (!lay(home, camp) || !lay(camp, summit)) return null;
  const main = routes[0].concat(routes[1].slice(1)); let fork = main[0], fd = 1e9; for (const c of main) { const d = d2(c, puzzle); if (d < fd && !reserved.has(c + '')) { fd = d; fork = c; } }
  if (!lay(fork, puzzle)) return null;
  // ramps where a road changes shelf; then a few more elsewhere so the high ground is not all dead ends
  for (const [k, d] of ramps) { const [i, j] = k.split(',').map(Number), [, di, dj] = DIRS.find((q) => q[0] === d); if (lv[j + dj][i + di] !== lv[j][i] + 1) return null; } // carving later on the road may have undone an earlier ramp
  // a ramp is a corridor: a road may only run along it, never step on or off its side, where the slope leaves half a wall (found by walking the roads in play)
  for (const path of routes) for (let n = 1; n < path.length; n++) for (const c of [path[n - 1], path[n]]) { const d = ramps.get(c + ''); if (!d) continue; const [, di, dj] = DIRS.find((q) => q[0] === d), mi = path[n][0] - path[n - 1][0], mj = path[n][1] - path[n - 1][1]; if (mi * dj - mj * di !== 0) return null; }
  for (const [k, d] of ramps) { const [i, j] = k.split(',').map(Number), [, di, dj] = DIRS.find((q) => q[0] === d), foot = (i - di) + ',' + (j - dj); if (!pass(i - di, j - dj)) return null; const fl = lv[j - dj][i - di]; if (!(fl === lv[j][i] || (fl === lv[j][i] - 1 && ramps.get(foot) === d))) return null; }
  for (let j = 2; j < N - 2; j++) for (let i = 2; i < N - 2; i++) { const k = i + ',' + j; if (!dry(i, j) || reserved.has(k) || ramps.has(k) || road.has(k)) continue;
    for (const [d, di, dj] of DIRS) if (dry(i + di, j + dj) && dry(i - di, j - dj) && lv[j + dj][i + di] === lv[j][i] + 1 && lv[j - dj][i - di] === lv[j][i] && !ramps.has((i + di) + ',' + (j + dj)) && cellHash(i, j, key + 21) < 0.3) { ramps.set(k, d); break; } }
  // can every place be walked to, and home again? Up needs a ramp; down is a drop.
  const up = (i, j, a, b) => { const d = DIRS.find(([, di, dj]) => i + di === a && j + dj === b)[0]; return ramps.get(i + ',' + j) === d; };
  const flood = (from, back) => { const seen = new Map([[from + '', 0]]), q = [from]; while (q.length) { const [i, j] = q.shift(), n = seen.get(i + ',' + j);
    for (const [, di, dj] of DIRS) { const a = i + di, b = j + dj; if (!pass(a, b) || seen.has(a + ',' + b)) continue; const dl = lv[b][a] - lv[j][i];
      const ok = back ? (dl === 0 ? true : dl < 0 ? up(a, b, i, j) : true) : (dl === 0 ? true : dl > 0 ? up(i, j, a, b) : true); if (!ok) continue; seen.set(a + ',' + b, n + 1); q.push([a, b]); } }
    return seen; };
  const out = flood(home, false), back = flood(home, true), land = N * N - rim.size - wet.size;
  for (const c of [camp, summit, puzzle]) if (!out.has(c + '') || !back.has(c + '')) return null;
  if (out.size < land * 0.6 || (out.get(summit + '') ?? 0) < N * 0.6) return null;
  // the secret: as far from any road as you can walk, on flat ground
  const off = new Map(); { const q = [...road].map((k) => k.split(',').map(Number)); for (const c of q) off.set(c + '', 0); while (q.length) { const [i, j] = q.shift(); for (const [, di, dj] of DIRS) { const k = (i + di) + ',' + (j + dj); if (pass(i + di, j + dj) && !off.has(k)) { off.set(k, off.get(i + ',' + j) + 1); q.push([i + di, j + dj]); } } } }
  let secret = null, sd = 0; for (const [k, n] of out) { const c = k.split(',').map(Number); if (reserved.has(k) || ramps.has(k) || wet.has(k) || !back.has(k) || d2(c, home) < 5) continue; const flat = DIRS.every(([, di, dj]) => !dry(c[0] + di, c[1] + dj) || lv[c[1] + dj][c[0] + di] <= lv[c[1]][c[0]]); const s = (off.get(k) ?? 0) + (flat ? 0.5 : -1) + lv[c[1]][c[0]] * 0.3; if (s > sd) { sd = s; secret = c; } }
  if (!secret || (off.get(secret + '') ?? 0) < 3) return null; reserved.set(secret + '', 'secret');
  // the wall round the world is no higher than it needs to be: two shelves above the ground at its foot, here and there three, so the skyline rises and falls
  for (const k of rim) { const [i, j] = k.split(',').map(Number); let m = 1; for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) if (dry(i + a, j + b)) m = Math.max(m, lv[j + b][i + a]); lv[j][i] = Math.min(TOP, Math.max(3, m + 2) + (noise(i / 3.1, j / 3.1, key + 77) > 0.55 ? 1 : 0)); }
  const rows = lv.map((r, j) => r.map((v, i) => (B.holes && wet.has(i + ',' + j) ? '.' : String(v))).join(''));
  return { N, TOP, seed, attempt, rows, lv, ramps: [...ramps].map(([k, d]) => [...k.split(',').map(Number), d]), rampAt: ramps, sites: { home, camp, summit, puzzle, secret }, routes, main, fork, road, reserved, rim, wet, lake, out, back, off, land };
}
function lineDist(c, a, b) { const dx = b[0] - a[0], dy = b[1] - a[1], l = Math.hypot(dx, dy) || 1; return Math.abs((c[0] - a[0]) * dy - (c[1] - a[1]) * dx) / l; }
/** A world for this seed: the first attempt that passes every check. The same seed always gives the same world. */
export function planOutdoor(seed, B) { for (let a = 0; a < 200; a++) { const p = attemptOutdoor(seed, a, B); if (p) return p; } throw new Error('no world for seed ' + seed); }

const snowcap = (material, amount = 0.6) => ({ material, overlay: 'snowtop', overlayAmount: amount }), crust = { material: 'rock', overlay: 'cracks', overlayAmount: 0.8 };
/** What each kind of country is made of. heights: one per shelf, shelf 0 being the bed of the water. Lists are picked from by position, so a place keeps its look. */
export const BIOMES = {
  meadow: { label: 'Generated: meadow', style: 'sm64', sky: 0x7db4e8, fog: [90, 260], lighting: 'camera', light: { sun: [1, 1, 0.96], shade: [0.42, 0.44, 0.58] }, backdrop: 'skyline',
    heights: [-2.5, 0, 2.4, 4.8, 7.2, 10.5, 14.5], lake: 'water', rep: 4, jitter: 0, top: (l) => (l === 0 ? 'sand' : 'grass'), cliff: (l) => (l >= 5 ? 'rock' : { material: 'dirt', overlay: 'grasstop', overlayAmount: 0.35 }), path: 'dirt',
    trees: ['tree', 'treecard', 'treecard', 'pine'], density: 0.34, rocks: ['rock', 'bush', 'bush', 'stump', 'log', 'mushroom'], tufts: ['tuft'], breaks: ['crate', 'jar'], lamp: 'lamp',
    enemies: ['critter', 'beetle', 'worm', 'slime', 'digger', 'spitter', 'plant'], folk: ['villager', 'woman', 'sprout', 'elder'], guard: 'knight', flocks: ['butterfly', 'bird'], landmark: ['tower', 2.4], house: ['house', 1.25, [{}, { 0: 'plaster', 1: 'thatch' }, { 0: 'blocks' }]],
    camp: ['well', 'stall', 'bench', 'cart', 'haystack', 'woodpile', 'fruitcrate', 'sack', 'planter', 'washing'], says: ['Lovely day for it.', 'The tower is up past the last ramp.', 'There is something hidden a long way off the road.', 'Crates can be thrown, you know.'] },
  ruins: { label: 'Generated: ruins', style: 'oot', sky: 0x9aa7b8, fog: [45, 150], light: { sun: [1, 0.93, 0.8], shade: [0.2, 0.22, 0.36] }, backdrop: { material: 'skyline', colorA: [0.5, 0.55, 0.66], colorC: [0.3, 0.36, 0.34] },
    heights: [-2.7, 0, 1.8, 4.4, 7.5, 11.5, 15], lake: 'water', rep: 4, jitter: 0.3, top: (l) => (l === 0 ? 'gravel' : l === 2 ? 'flagstone' : 'grass'), cliff: (l) => (l === 2 ? { material: 'blocks', overlay: 'moss', overlayAmount: 0.5 } : 'rock'), path: 'dirt',
    trees: ['deadtree', 'pine', 'treecard', 'deadtree'], density: 0.3, rocks: ['gravestone', 'rock', 'rubble', 'gravestone', 'brokenpillar', 'ironfence'], tufts: ['tuft', 'bonepile'], breaks: ['jar', 'bonepile'], lamp: 'torch',
    enemies: ['ghoul', 'bones', 'bat', 'ghost', 'ghoul', 'bones'], folk: ['elder', 'woman'], guard: 'knight', flocks: ['firefly'], landmark: ['tower', 2.6, { 0: 'blocks' }], house: ['arch', 1.2, [{}]],
    camp: ['statue', 'weaponrack', 'banner', 'candelabra', 'cage', 'tomb', 'coffin', 'statue'], fire: 'brazier', says: ['The dead walk the low ground after dark.', 'The knights hold this court.', 'Something was buried far from the road.'] },
  snow: { label: 'Generated: snow', style: 'bk', sky: 0xa9c4e6, fog: [45, 150], texScale: 0.35, light: { sun: [1, 1, 1], shade: [0.2, 0.26, 0.55] }, backdrop: { material: 'skyline', colorA: [0.55, 0.7, 0.92], colorC: [0.75, 0.8, 0.9] },
    heights: [-0.6, 0, 2.6, 5.4, 8.4, 11.8, 16], lake: 'ice', rep: 6, jitter: 0.5, top: (l) => (l === 0 ? 'ice' : 'snow'), cliff: (l) => (l >= 4 ? 'rock' : { material: 'rock', overlay: 'cracks', overlayAmount: 0.4 }), path: 'rock',
    trees: ['pine'], density: 0.36, treeOver: { 1: snowcap('grass', 0.7) }, rocks: ['rock', 'snowdrift', 'snowdrift', 'log'], tufts: ['snowman', 'icicles'], breaks: ['snowman', 'crate'], lamp: 'lamp',
    enemies: ['critter', 'slime', 'beetle', 'critter'], folk: ['villager', 'sprout', 'elder'], guard: 'knight', flocks: ['bird'], landmark: ['tower', 2.4, { 0: snowcap('blocks', 0.4) }], house: ['igloo', 1, [{}]], house2: ['tent', 1],
    camp: ['sled', 'woodpile', 'flagpole', 'crate', 'barrel', 'log'], fire: 'campfire', says: ['Cold enough for you?', 'The ice holds. Mostly.', 'The tower is on the high shelf.'] },
  foundry: { label: 'Generated: foundry', style: 'bk', sky: 0x2a1410, fog: [40, 130], texScale: 0.35, light: { sun: [1, 0.82, 0.62], shade: [0.16, 0.08, 0.2], under: { y: 0, range: 3.2, color: [0.9, 0.38, 0.06] } }, backdrop: { material: 'skyline', colorA: [0.3, 0.08, 0.05], colorB: [0.9, 0.4, 0.1], colorC: [0.08, 0.04, 0.05] },
    heights: [0, 1.2, 3, 6, 10, 15], holes: true, base: -0.3, relief: 1.6, rep: 6, jitter: 0.5, top: crust, cliff: crust, path: { material: 'plate' },
    trees: ['chimney', 'girder', 'tank', 'rock'], density: 0.14, treeScale: [0.8, 0.3], rocks: ['rock', 'pipe', 'valve', 'vent', 'rock'], tufts: ['fueldrum'], breaks: ['fueldrum', 'mcrate'], lamp: 'torch',
    enemies: ['ember', 'slime', 'critter', 'chomper', 'ember'], folk: ['robot'], guard: 'robot', flocks: [], landmark: ['tower', 2.2, { 0: 'plate' }], house: ['tank', 1.1, [{}]], house2: ['crane', 1],
    camp: ['gear', 'crate', 'barrel', 'girder', 'valve', 'crate'], fire: 'flamejet', says: ['KEEP OFF THE CRUST.', 'THE TOWER IS PAST THE POOLS.', 'UNIT REPORTS A CACHE OFF THE WALKWAY.'] },
};

/** Build a planned open-country world with the helpers of worlds.js (w). */
export function buildOutdoor(w, B, plan) {
  const P = plan || planOutdoor(w.seed, B), { N, lv, sites, routes, main } = P, cell = 5, H = B.heights, R = stream(w.seed, 'dress'), K = w.seed * 17 + 3;
  const pos = ([i, j], dx = 0, dz = 0) => [(i - N / 2 + 0.5) * cell + dx, (j - N / 2 + 0.5) * cell + dz], y = ([i, j]) => H[lv[j][i]], pts = routes.map((r) => r.map((c) => pos(c)));
  const near = (x, z) => { let d = 1e9; for (const r of pts) for (let n = 0; n < r.length - 1; n++) { const [ax, az] = r[n], [bx, bz] = r[n + 1], t = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (z - az) * (bz - az)) / ((bx - ax) ** 2 + (bz - az) ** 2 || 1))); d = Math.min(d, Math.hypot(x - ax - (bx - ax) * t, z - az - (bz - az) * t)); } return d; };
  const sm = (a, b, v) => { const t = Math.max(0, Math.min(1, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
  w.terraces({ heights: H, rep: B.rep, jitter: B.jitter, base: B.base ?? -1, top: B.top, cliff: B.cliff, ramps: P.ramps, map: P.rows.join('\n'), blend: { spec: B.path, at: (x, z) => 1 - sm(1.0, 3.2, near(x, z)) } });
  w.sky(B.backdrop);
  if (B.holes) w.flat(0, 0, 0, N * cell, N * cell, 'lava', 6);
  if (P.lake && B.lake === 'water') { let i0 = N, i1 = 0, j0 = N, j1 = 0; for (const k of P.wet) { const [i, j] = k.split(',').map(Number); i0 = Math.min(i0, i); i1 = Math.max(i1, i); j0 = Math.min(j0, j); j1 = Math.max(j1, j); }
    const [x0, z0] = pos([i0, j0]), [x1, z1] = pos([i1, j1]); w.water((x0 + x1) / 2, H[1] - 0.25, (z0 + z1) / 2, x1 - x0 + cell, z1 - z0 + cell); } // one sheet over the box the pond fits in; where that is shore, the shore covers it
  const [hx, hz] = pos(sites.home), [nx, nz] = pos(routes[0][Math.min(2, routes[0].length - 1)]); w.spawnAt(hx, hz, Math.atan2(-(nx - hx), -(nz - hz)));
  const put = (name, c, dx, dz, ry = 0, s = 1, over = {}) => { const [x, z] = pos(c, dx, dz); return w.put(name, x, y(c), z, ry, s, over); };
  const face = (c, dx, dz) => Math.atan2(-dx, -dz); // turned to look at the middle of its cell group
  // the start: a sign, two crates to carry, a first line of coins pointing down the road
  const corners = (x, z, r) => [[-r, -r], [r, -r], [-r, r], [r, r]].map(([a, b]) => [x + a, z + b]).filter(([px, pz]) => near(px, pz) > 1.9); // the corners of a place that no road cuts across
  { const [x, z] = pos(sites.home), yy = y(sites.home), dir = Math.atan2(nx - hx, nz - hz), fx = Math.sin(dir), fz = Math.cos(dir), at2 = (f, sd) => [x + fx * f + fz * sd, z + fz * f - fx * sd]; // f: along the road out, sd: to its side
    { const [px, pz] = at2(1.5, 2.6); w.sign(px, yy, pz, dir + Math.PI, `The road leads to the camp and on up to the ${B.holes ? 'tower past the pools' : 'tower'}. A switch waits off the road, and something is hidden far from it.`); }
    for (const [f, sd] of [[-2.2, 2.4], [-3.2, 1.2]]) { const [px, pz] = at2(f, sd); w.carry('crate', px, yy, pz); } [[-2.4, -2.6, 1], [-3.4, -1.6, 0]].forEach(([f, sd, loot]) => { const [px, pz] = at2(f, sd); w.pot(px, null, pz, loot); });
    w.coins('line', x + fx * 4, null, z + fz * 4, { n: 5, r: 1.3, ry: dir }); }
  // the camp: buildings round a middle, facing in; people; things to break
  { const c = sites.camp, [x, z] = pos(c), yy = y(c), [hn, hs, hov] = B.house, spots = [[-5, -5], [5, -5], [-5, 5], [5, 5]].map((q) => [q, near(x + q[0], z + q[1]) + R() * 0.5]).sort((p, q) => q[1] - p[1]).map((q) => q[0]), open = (px, pz, r = 2.2) => near(px, pz) > r; // buildings on the corners the roads keep clear of; nothing solid on a road
    w.put(hn, x + spots[0][0], yy, z + spots[0][1], face(c, ...spots[0]), hs, R.pick(hov)); const h2 = B.house2 || B.house; w.put(h2[0], x + spots[1][0], yy, z + spots[1][1], face(c, ...spots[1]), h2[1], h2[2] ? R.pick(h2[2]) : {});
    const mid = [0, 1, 2, 3, 4, 5, 6, 7].map((n) => [x + Math.sin(n * 0.785) * 2.6, z + Math.cos(n * 0.785) * 2.6]).sort((p, q) => near(q[0], q[1]) - near(p[0], p[1]))[0]; // the middle of the camp is where the roads meet, so its centrepiece stands beside them
    if (B.fire) { w.fire(B.fire, mid[0], null, mid[1], B.fire === 'flamejet' ? { period: 4 } : {}); if (B.fire === 'campfire') w.smoke(mid[0], yy + 1.1, mid[1], { rise: 1.2, life: 2.5, every: 0.5 }); } else w.put(B.camp[0], mid[0], yy, mid[1]);
    const ring = B.camp.slice(B.fire ? 0 : 1); for (let n = 0; n < 6; n++) { const a = (n / 6) * TAU + R() * 0.5, r = 3.2 + R() * 2.6, px = x + Math.sin(a) * r, pz = z + Math.cos(a) * r; if (Math.hypot(px - x - spots[0][0], pz - z - spots[0][1]) < 3 || Math.hypot(px - x - spots[1][0], pz - z - spots[1][1]) < 3 || Math.hypot(px - mid[0], pz - mid[1]) < 1.8 || !open(px, pz)) continue; w.put(ring[n % ring.length], px, yy, pz, a + Math.PI, 1); }
    for (let n = 0; n < 4; n++) { const a = R() * TAU, r = 1.8 + R() * 3; w.npc(B.folk[n % B.folk.length], x + Math.sin(a) * r, yy, z + Math.cos(a) * r, a, { roam: 3, vary: 20 + n + w.seed % 50, say: B.says[n % B.says.length] }); }
    w.npc(B.guard, x + spots[2][0] * 0.8, yy, z + spots[2][1] * 0.8, 0, { fights: true, roam: 4, vary: 3 + w.seed % 9, say: 'Nothing gets into the camp while I stand here.' });
    for (let n = 0; n < 7; n++) { const a = R() * TAU, r = 5 + R() * 1.8; if (!open(x + Math.sin(a) * r, z + Math.cos(a) * r, 1.8)) continue; w.breakable(B.breaks[n % B.breaks.length], x + Math.sin(a) * r, null, z + Math.cos(a) * r, { s: 0.7, loot: n % 2 ? 2 : n === 0 ? 'heart' : 0 }); }
    w.coins('ring', x, null, z, { n: 8, r: 2.4 }); if (!B.holes) { w.hen(x + 2, null, z + 3); w.hen(x - 2.4, null, z + 2.2); } }
  // the landmark on the high ground, seen from everywhere, with the prize at its foot
  { const c = sites.summit, [x, z] = pos(c), yy = y(c), [ln, ls, lo] = B.landmark, r1 = routes[1], from = r1[r1.length - 2], fx = from[0] - c[0], fz = from[1] - c[1], at2 = (f, s) => [x + fx * f - fz * s, z + fz * f + fx * s]; // f: towards the road you came up, s: to its side
    const [tx, tz] = at2(-3, 0), [cx, cz] = at2(0.4, 0), ry = Math.atan2(fx, fz); w.put(ln, tx, yy, tz, ry, ls, lo || {}); w.chest(cx, yy, cz, ry, 8);
    for (const sd of [-1, 1]) { const [gx, gz] = at2(1.5, sd * 3.6); w.gem(gx, yy, gz); } { const [px, pz] = at2(-4.5, 5); w.coins('stack', px, null, pz, { n: 5 }); }
    { const [px, pz] = at2(3.5, -5); w.npc(B.folk[0], px, yy, pz, ry, { vary: 77, say: 'You made it up. The whole country from here.' }); } { const [px, pz] = at2(3.5, 5); w.enemy(B.enemies[0], px, yy, pz, { roam: 2, vary: 5 }); } }
  // off the road: a switch that shows a ring of coins for a few seconds, a block to hit, a post to pound
  { const c = sites.puzzle, [x, z] = pos(c), kind = R.int(0, 2); w.button(x, null, z, 'ring', 9); w.coins('ring', x, null, z, { n: 8, r: 3.2, flag: 'ring' });
    const [p1, p2] = corners(x, z, 4.3); // the road in may cut a corner of the place, so the things stand on corners it leaves alone
    if (p1 && p2) { if (kind === 0) { w.prize(p1[0], null, p1[1], 3); w.prize(p2[0], null, p2[1], 'heart'); } else if (kind === 1) { w.post(p1[0], null, p1[1], 5); w.spring(p2[0], null, p2[1]); } else { w.pole(p1[0], null, p1[1], 5.2); w.prize(p2[0], null, p2[1], 3); } }
    const [fx, fz] = pos(P.fork), sg = corners(fx, fz, 2.3)[0]; if (sg && !P.rampAt.has(P.fork + '')) w.sign(sg[0], y(P.fork), sg[1], Math.atan2(fx - x, fz - z), 'A switch that way. Be quick once you stand on it.'); }
  { const c = sites.secret, [x, z] = pos(c); w.chest(x, y(c), z, R() * TAU, 10); w.gem(x + 1.6, y(c), z + 1.2); w.gem(x - 1.6, y(c), z + 1.2); }
  // along the roads: coins that lead on, a light now and then, something to break at the verge
  const flatCell = (c) => !P.rampAt.has(c + '') && !P.wet.has(c + '');
  main.forEach((c, n) => { if (n < 2 || n > main.length - 2 || P.reserved.has(c + '')) return; const [x, z] = pos(c), b = main[n + 1], dir = Math.atan2(b[0] - c[0], b[1] - c[1]), sx = Math.cos(dir), sz = -Math.sin(dir);
    if (P.rampAt.has(c + '')) { const [bx, bz] = pos(b); w.coins('arc', (x + bx) / 2, Math.max(y(c), y(b)), (z + bz) / 2, { n: 5, r: 1.3, ry: dir, h: 1.4 }); return; }
    if (n % 3 === 0) w.coins('line', x, null, z, { n: 4, r: 1.1, ry: dir });
    const verge = (r) => [1, -1].map((sd) => [x + sx * r * sd, z + sz * r * sd]).find(([px, pz]) => near(px, pz) > 1.9); // beside the road, on a side no road runs along: at a bend, one side is the road you came by
    if (n % 4 === 2 && flatCell(c)) { const v = verge(2.3); if (v) w.put(B.lamp, v[0], y(c), v[1], dir, B.lamp === 'lamp' ? 1.2 : 1); }
    else if (n % 3 === 1 && flatCell(c)) { const v = verge(2.2); if (v) w.breakable(B.tufts[n % B.tufts.length], v[0], null, v[1], { ry: n, s: 0.9, loot: n % 4 === 1 ? 1 : 0 }); } });
  // everything else: trees in clumps with clearings between, stones, creatures further out, never on a road or a reserved place
  const cells = []; for (let j = 1; j < N - 1; j++) for (let i = 1; i < N - 1; i++) cells.push([i, j]);
  let foes = 0, gems = 0, birds = 0; const far = [...P.out].filter(([k]) => !P.reserved.has(k) && !P.rampAt.has(k) && !P.wet.has(k) && !P.road.has(k) && P.back.has(k)).map(([k, n]) => [k.split(',').map(Number), n, P.off.get(k) ?? 0]);
  for (const c of cells) { const k = c + '', [i, j] = c, h = (n) => cellHash(i, j, K + n);
    if (P.rim.has(k)) { if (h(1) < 0.3 && !B.holes) put(B.trees[Math.floor(h(2) * B.trees.length)], c, (h(3) - 0.5) * 3, (h(4) - 0.5) * 3, h(5) * 6, 1.3 + h(6) * 0.8, B.treeOver || {}); continue; } // a broken line of trees along the top of the wall
    if (P.wet.has(k) || P.reserved.has(k) || P.rampAt.has(k) || P.road.has(k) || lv[j][i] === 0) continue;
    const clump = noise(i / 2.8, j / 2.8, K + 40), [ts, tv] = B.treeScale || [1.4, 0.7];
    if (clump > 1 - B.density) { const many = 1 + Math.floor(h(7) * 2.2); for (let n = 0; n < many; n++) put(B.trees[Math.floor(h(8 + n) * B.trees.length)], c, (h(11 + n) - 0.5) * 3.6, (h(14 + n) - 0.5) * 3.6, h(17 + n) * 6, ts + h(20 + n) * tv, B.treeOver || {}); continue; }
    if (h(23) < 0.16) put(B.rocks[Math.floor(h(24) * B.rocks.length)], c, (h(25) - 0.5) * 3, (h(26) - 0.5) * 3, h(27) * 6, 0.7 + h(28) * 0.5);
    else if (h(23) < 0.3) { const [x, z] = pos(c, (h(25) - 0.5) * 3, (h(26) - 0.5) * 3); w.breakable(B.tufts[Math.floor(h(24) * B.tufts.length)], x, null, z, { ry: h(27) * 6, s: 0.9 + h(28) * 0.3, loot: h(29) < 0.2 ? 1 : h(29) > 0.95 ? 'heart' : 0 }); }
  }
  far.sort((a, b) => cellHash(a[0][0], a[0][1], K + 60) - cellHash(b[0][0], b[0][1], K + 60));
  const d2 = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]), taken = [];
  const clear = (c, r) => taken.every((t) => d2(t, c) >= r) && noise(c[0] / 2.8, c[1] / 2.8, K + 40) <= 1 - B.density;
  for (const [c, n] of far) { if (foes >= 11) break; if (n < 6 || d2(c, sites.camp) < 4 || d2(c, sites.home) < 4.5 || !clear(c, 2.5)) continue; const [x, z] = pos(c), e = B.enemies[Math.floor(cellHash(c[0], c[1], K + 61) * B.enemies.length)]; w.enemy(e, x, y(c), z, { roam: e === 'plant' || e === 'spitter' ? 0 : 4, vary: foes + 1 }); taken.push(c); foes++; }
  for (const [c, , o] of [...far].sort((a, b) => b[2] - a[2])) { if (gems >= 7) break; if (!clear(c, 3)) continue; const [x, z] = pos(c); w.gem(x, y(c), z); w.coins('ring', x, null, z, { n: 6, r: 1.6 }); taken.push(c); gems++; }
  for (const [c] of far) { if (birds >= (B.flocks.length ? 5 : 0)) break; if (!clear(c, 3.5)) continue; const [x, z] = pos(c); w.flock(B.flocks[birds % B.flocks.length], x, null, z, 4, 3); taken.push(c); birds++; }
  let extra = 0; for (const [c] of far) { if (extra >= 8) break; if (!clear(c, 2)) continue; const [x, z] = pos(c); w.coins(['line', 'arc', 'ring'][extra % 3], x, null, z, { n: 5, r: 1.1, ry: extra * 1.3, h: 1.5 }); taken.push(c); extra++; }
  return P;
}

// ---- a building: a corridor from the front door with rooms opening off it, one of them locked from a switch in a room you reach first

const TINTS = [[1, 0.9, 0.72], [0.74, 0.86, 1.05], [0.8, 0.96, 0.74], [1.05, 0.78, 0.62], [0.92, 0.82, 1.02], [1.05, 0.95, 0.66]], OUT = [0.84, 0.85, 0.88], HALL = [0.98, 0.98, 0.96], ROLES = ['barracks', 'control', 'store', 'machines', 'office', 'store'];
/** Lay out a building. Rooms run down both sides of a corridor on x = -2..2 from the front wall at z = 6 to the back. */
export function planIndoor(seed) {
  const R = stream(seed, 'rooms'), W = R.pick([16, 18, 20]), back = -R.pick([22, 24, 26]), rooms = [];
  for (const sx of [-1, 1]) { const n = R.int(2, 3), cuts = [6]; for (let k = 1; k < n; k++) cuts.push(Math.round(6 + ((back - 6) * k) / n + (R() - 0.5) * 4)); cuts.push(back);
    for (let k = 0; k < n; k++) rooms.push({ sx, z0: cuts[k], z1: cuts[k + 1], x0: sx < 0 ? -W : 2, x1: sx < 0 ? -2 : W, door: Math.round((cuts[k] + cuts[k + 1]) / 2 + (R() - 0.5) * 2) }); }
  rooms.forEach((r, n) => { r.id = n; r.depth = 6 - r.door; }); const order = [...rooms].sort((a, b) => a.depth - b.depth);
  const roles = [...ROLES].sort(() => R() - 0.5); order.forEach((r, n) => { r.role = n === 0 ? 'barracks' : roles[n % roles.length]; r.tint = TINTS[(n + seed) % TINTS.length]; });
  const locked = order[order.length - 1]; locked.role = 'store'; locked.flag = 'store'; const sw = order[R.int(0, Math.max(0, order.length - 3))]; sw.switch = true; if (sw.role === 'store') sw.role = 'control';
  return { W, back, rooms, locked, sw, order };
}
/** Build a planned building. h: { at, box } geometry helpers from worlds.js. */
export function buildIndoor(w, h) {
  const P = planIndoor(w.seed), { W, back, rooms } = P, D = 0.75, R = stream(w.seed, 'furnish'), size = 14, rows = Array.from({ length: size }, (_, j) => Array.from({ length: size }, (_, i) => (i === 0 || j === 0 || i === size - 1 || j === size - 1 ? 2 : 1)).join(''));
  w.terraces({ heights: [-1, 0, 4.2], rep: 5, top: 'concrete', cliff: 'concrete', map: rows.join('\n') }); w.sky({ material: 'gradient', colorA: [0.1, 0.12, 0.16], colorB: [0.02, 0.03, 0.05] }); w.spawnAt(0, 22, 0);
  const wall = (x0, z0, x1, z1, tint, backTint) => w.plates(x0, z0, x1, z1, { tint, back: backTint }); // going +x the first tint faces +z; going +z it faces -x
  const lintel = (x, z, ry, tint, backTint) => w.add(h.at(h.box(2 * D, 1, 0.4, 2 * D, 1), x, 2.9, z, ry), { material: 'plate', kind: 3 }, { tint, tintBack: backTint, front: [Math.sin(ry), Math.cos(ry)], ao: [-1, 3.4] });
  const dim = (t) => t.map((c) => c * 1.5), side = (sx) => rooms.filter((r) => r.sx === sx), first = (sx) => side(sx)[0], last = (sx) => side(sx)[side(sx).length - 1];
  wall(-W, 6, -2, 6, OUT, first(-1).tint); wall(-2, 6, -D, 6, OUT, HALL); wall(D, 6, 2, 6, OUT, HALL); wall(2, 6, W, 6, OUT, first(1).tint); lintel(0, 6, 0, OUT, HALL); w.door(0, 0, 6, 0, 0);
  wall(-W, back, -2, back, last(-1).tint, OUT); wall(-2, back, 2, back, HALL, OUT); wall(2, back, W, back, last(1).tint, OUT);
  for (const r of rooms) { const x = 2 * r.sx, hall = (z0, z1) => (r.sx < 0 ? wall(x, z0, x, z1, HALL, r.tint) : wall(x, z0, x, z1, r.tint, HALL));
    hall(r.z0, r.door + D); hall(r.door - D, r.z1); lintel(x, r.door, Math.PI / 2, r.sx < 0 ? HALL : r.tint, r.sx < 0 ? r.tint : HALL); w.door(x, 0, r.door, Math.PI / 2, r.id + 1, r.flag);
    if (r.sx < 0) wall(-W, r.z1, -W, r.z0, OUT, r.tint); else wall(W, r.z1, W, r.z0, r.tint, OUT);
    const next = side(r.sx)[side(r.sx).indexOf(r) + 1]; if (next) { if (r.sx < 0) wall(x, r.z1, -W, r.z1, next.tint, r.tint); else wall(x, r.z1, W, r.z1, r.tint, next.tint); }
    w.ceiling(r.x0, r.z1, r.x1, r.z0, 3.4, { tint: dim(r.tint) }); w.flat(x, 0.035, r.door, 0.8, 1.5, 'hazard', 0.75);
    w.fam('wallsign', x - r.sx * 0.22, 1.9, r.door + 1.4, r.sx < 0 ? Math.PI / 2 : -Math.PI / 2, r.id * 3 + (r.flag ? 1 : 0)); if (r.flag) w.put('beacon', x - r.sx * 0.22, 2.75, r.door, r.sx < 0 ? Math.PI / 2 : -Math.PI / 2);
    furnish(w, r, R, P); }
  w.ceiling(-2, back, 2, 6, 3.4, { tint: dim(HALL), lights: 4.4 }); w.flat(0, 0.03, (6 + back) / 2, 3.6, 6 - back, 'tread', 1.8); w.flat(0, 0.035, 6, 1.5, 0.8, 'hazard', 0.75);
  w.chest(0, 0, back + 1.4, 0, 5); w.coins('line', 0, null, back + 4.5, { n: 4, r: 1.1, ry: Math.PI / 2 }); w.staff('guard', 0, 0, back + 6.5, 0, 'guard', { fights: true, vary: 30 + w.seed % 20 });
  // the yard
  const sw = P.sw, where = `${sw.sx < 0 ? 'left' : 'right'}, door ${side(sw.sx).indexOf(sw) + 1}`, lk = P.locked;
  w.sign(2.4, 0, 19.5, -0.4, `The locked store is the ${side(lk.sx).indexOf(lk) + 1 === side(lk.sx).length ? 'last' : 'middle'} door on the ${lk.sx < 0 ? 'left' : 'right'}. Its switch is in the room on the ${where}.`);
  w.staff('guard', -1.6, 0, 7.2, 0, 'guard', { fights: true, vary: 1 + w.seed % 9, say: 'Front door opens by itself.' }); w.staff('guard', 1.6, 0, 7.2, 0, 'guard', { fights: true, vary: 7 + w.seed % 11 });
  for (let n = 0; n < 12; n++) { const a = R() * TAU, r = 9 + R() * 16, x = Math.sin(a) * r * 1.2, z = 18 + Math.cos(a) * r * 0.45; if (Math.abs(x) < 3.5 || z < 8.5 || Math.abs(x) > 30 || z > 31) continue;
    const k = n % 4; if (k === 0) w.fam('mcrate', x, 0, z, a, n); else if (k === 1) w.fam('fueldrum', x, 0, z, a, n, 1, { kind: 'break', rad: 0.34, solid: true }); else if (k === 2) w.put('barrier', x, 0, z, a); else w.put('boxstack', x, 0, z, a); }
  w.put('lamp', -6, 0, 9, 0, 1.2); w.put('lamp', 6, 0, 9, 0, 1.2); w.coins('ring', 0, null, 15, { n: 8, r: 2.4 }); w.npc('guard', -12, 0, 16, 1, { fights: true, roam: 6, vary: 21 + w.seed % 7 }); w.npc('worker', 14, 0, 14, 0, { roam: 3, vary: 9 + w.seed % 5, say: 'Mind the machines round the side.' });
  w.enemy('robot', -18, 0, 24, { roam: 5, vary: 2 }); w.enemy('robot', 20, 0, 22, { roam: 5, vary: 4 }); w.prize(-10, null, 12, 3); w.spring(24, null, 26);
  return P;
}
/** Fill a room according to what it is for. Things along the outer wall, people at their posts, the middle left clear to walk. */
function furnish(w, r, R, P) {
  const s = r.sx, wallX = s < 0 ? r.x0 + 0.6 : r.x1 - 0.6, faceIn = s < 0 ? Math.PI / 2 : -Math.PI / 2, len = r.z0 - r.z1, zAt = (t) => r.z1 + 1 + (len - 2) * t, xAt = (t) => r.x0 + 1.5 + (r.x1 - r.x0 - 3) * t, cx = (r.x0 + r.x1) / 2, cz = (r.z0 + r.z1) / 2;
  const desks = (n) => { for (let k = 0; k < n; k++) { const x = xAt(0.25 + 0.5 * (k % 2)), z = zAt(0.3 + 0.4 * Math.floor(k / 2) / Math.max(1, Math.ceil(n / 2) - 1 || 1)); w.put('desk', x, 0, z, Math.PI); w.put('chair', x, 0, z + 0.75, Math.PI); if (k % 2 === 0) w.staff('clerk', x, 0, z + 0.68, Math.PI, 'desk', { vary: 4 + k + r.id * 3 }); } };
  if (r.switch) w.button(s * 3.6, null, r.door + 1.8 <= r.z0 - 2.8 ? r.door + 1.8 : r.door - 1.8, 'store'); // just inside the door and to one side, where nothing else is put
  if (r.role === 'barracks') { const n = Math.min(9, Math.floor((len - 2) / 0.5)); for (let i = 0; i < n; i++) { const z = r.z0 - 1.2 - i * 0.5, hit = i === 2 || i === 6, id = w.fam('locker', wallX, 0, z, faceIn, i * 5 + r.id, 1, hit ? { kind: 'break', rad: 0.4, solid: true } : null); if (hit) w.loot(id, wallX - s * 0.9, 0, z, i === 2 ? 3 : 'heart'); }
    desks(2); w.staff('guard', xAt(0.75), 0, zAt(0.82), Math.PI, 'guard', { vary: 12 + r.id }); w.npc('guard', cx, 0, cz, 1, { roam: 2.5, vary: 3 + r.id, say: 'Two of those lockers have something in them. Hit them.' }); w.coins('line', cx, null, cz + 1.5, { n: 5, r: 1.2, ry: Math.PI / 2 }); }
  else if (r.role === 'control') { const n = Math.min(6, Math.floor((r.x1 - r.x0 - 3) / 2.1)); for (let i = 0; i < n; i++) { const x = r.x0 + 2 + i * 2.1; w.fam('terminal', x, 0, r.z0 - 0.7, Math.PI, i + r.id); w.fam('monitor', x, 2.5, r.z0 - 0.25, Math.PI, i + 2); if (i % 2 === 0) w.staff('worker', x, 0, r.z0 - 1.58, 0, 'work', { vary: 1 + i * 3 + r.id }); }
    desks(2); w.npc('clerk', cx, 0, cz, 0, { roam: 2, vary: 2 + r.id, say: r.switch ? 'The store door is worked from the floor switch in the corner.' : 'Everything in here is watched from in here.' }); w.coins('line', cx, null, cz - 1.5, { n: 6, r: 1.3, ry: Math.PI / 2 }); }
  else if (r.role === 'store') { const cols = Math.max(2, Math.floor((r.x1 - r.x0 - 4) / 2.8)), rws = Math.max(1, Math.floor((len - 4) / 3.4)); for (let i = 0; i < cols * rws; i++) { const x = r.x0 + 2.5 + (i % cols) * 2.8, z = r.z0 - 2.5 - Math.floor(i / cols) * 3.4, id = w.fam('mcrate', x, 0, z, (i % 3) * 0.2, i + r.id * 4, 1, { kind: 'break', rad: 0.5, solid: true }); if (i % 3 === 0) w.loot(id, x, 0, z, i % 2 ? 'heart' : 3); }
    for (let i = 0; i < 5; i++) w.fam('fueldrum', wallX - s * (i % 3) * 0.72, 0, r.z1 + 1 + Math.floor(i / 3) * 0.74, i, i + r.id, 1, { kind: 'break', rad: 0.34, solid: true });
    w.fam('shelf', cx, 0, r.z1 + 0.6, 0, 2 + r.id); w.carry('crate', cx, 0, r.z0 - 1.2); if (r.flag) { w.chest(cx + 2, 0, r.z1 + 1.6, 0, 8); w.gem(cx - 2, 0, r.z1 + 2); } w.coins('ring', cx, null, cz, { n: 8, r: 1.6 }); }
  else if (r.role === 'machines') { w.put('tank', wallX - s * 1.4, 0, zAt(0.25), 0, 1.1); w.put('tank', wallX - s * 1.4, 0, zAt(0.7), 0, 0.9); w.put('gear', s < 0 ? r.x0 + 0.6 : r.x1 - 0.6, 2.2, zAt(0.5), faceIn, 1.2); w.put('valve', xAt(0.2), 0, r.z1 + 1, 0, 1); w.put('girder', xAt(0.5), 0, zAt(0.4), 0.2, 1); w.put('barrier', xAt(0.3), 0, zAt(0.75), Math.PI / 2);
    w.smoke(xAt(0.2) + 0.2, 1.2, r.z1 + 1.4, { rise: 1.6, life: 1.6, every: 0.35 }); w.enemy('robot', cx, 0, cz, { roam: 2.5, vary: 5 + r.id }); w.staff('worker', xAt(0.2), 0, r.z1 + 2.1, Math.PI, 'work', { vary: 17 + r.id, say: 'That machine has gone wrong.' }); w.coins('arc', cx, null, cz + 2, { n: 5, r: 1.3, h: 1.5 }); }
  else { desks(4); for (let i = 0; i < 3; i++) w.fam('cabinet', wallX, 0, zAt(0.2 + i * 0.25), faceIn, i + r.id); w.fam('shelf', cx, 0, r.z1 + 0.6, 0, 1 + r.id); w.put('tvset', xAt(0.25) - 0.3, 0.86, zAt(0.3), 0.3, 0.8); w.npc('clerk', cx, 0, cz, 0, { roam: 2, vary: 6 + r.id, say: 'Forms. In triplicate.' }); w.fam('cardbox', xAt(0.85), 0, zAt(0.85), 0.3, 2, 1, { kind: 'break', rad: 0.4 }); }
}
