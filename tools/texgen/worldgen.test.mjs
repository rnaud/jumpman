// Checks the world planner over many seeds, with no drawing: node worldgen.test.mjs [seeds per biome, default 1000]
// Every world must have its places joined by roads that can be walked both ways, ramps that are only ever entered straight on, and a secret off the road.
import { planOutdoor, planIndoor, BIOMES } from './worldgen.js';

const n = +process.argv[2] || 1000, DIR = { N: [0, -1], E: [1, 0], S: [0, 1], W: [-1, 0] }; let bad = 0;
const fail = (biome, seed, why) => { bad++; if (bad < 20) console.log('FAIL', biome, seed, why); };
for (const [name, B] of Object.entries(BIOMES)) {
  let tries = 0, worst = 0, ramps = 0, reach = 0, road = 0, lakes = 0; const sizes = new Set(), t = Date.now();
  for (let seed = 1; seed <= n; seed++) {
    let P; try { P = planOutdoor(seed, B); } catch (e) { fail(name, seed, e.message); continue; }
    if (planOutdoor(seed, B).rows.join() !== P.rows.join()) fail(name, seed, 'not the same world twice');
    tries += P.attempt; worst = Math.max(worst, P.attempt); ramps += P.ramps.length; reach += P.out.size / (P.land + (B.lake === 'ice' ? P.wet.size : 0)); road += P.main.length; lakes += P.wet.size ? 1 : 0; sizes.add(P.rows.join());
    const lv = (c) => P.lv[c[1]][c[0]], ramp = (c) => P.rampAt.get(c + '');
    for (const [k, c] of Object.entries(P.sites)) { if (!P.out.has(c + '')) fail(name, seed, k + ' cannot be reached'); if (!P.back.has(c + '')) fail(name, seed, 'no way home from ' + k); if (P.rim.has(c + '') || P.wet.has(c + '')) fail(name, seed, k + ' is in the wall or the water'); }
    for (const path of P.routes) for (let i = 1; i < path.length; i++) {
      const a = path[i - 1], b = path[i], d = [b[0] - a[0], b[1] - a[1]], dl = lv(b) - lv(a);
      if (Math.abs(d[0]) + Math.abs(d[1]) !== 1) fail(name, seed, 'road jumps a cell');
      if (Math.abs(dl) > 1) fail(name, seed, 'road steps more than one shelf');
      if (dl !== 0) { const lo = dl > 0 ? a : b, want = dl > 0 ? d : [-d[0], -d[1]], r = ramp(lo); if (!r || DIR[r][0] !== want[0] || DIR[r][1] !== want[1]) fail(name, seed, 'road changes shelf with no ramp at ' + lo); }
      for (const c of [a, b]) { const r = ramp(c); if (r && DIR[r][0] * d[1] - DIR[r][1] * d[0] !== 0) fail(name, seed, 'road crosses the side of the ramp at ' + c); }
    }
    for (const [i, j, d] of P.ramps) { const [di, dj] = DIR[d]; if (P.lv[j + dj][i + di] !== P.lv[j][i] + 1) fail(name, seed, 'ramp at ' + [i, j] + ' does not rise one shelf'); if (P.reserved.has(i + ',' + j)) fail(name, seed, 'ramp on a reserved place'); }
    if ((P.off.get(P.sites.secret + '') ?? 0) < 3) fail(name, seed, 'secret is beside the road');
    if (Math.hypot(P.sites.home[0] - P.sites.summit[0], P.sites.home[1] - P.sites.summit[1]) < P.N / 2) fail(name, seed, 'landmark too near the start');
  }
  console.log(`${name}: ${n} seeds, ${sizes.size} different worlds, ${(tries / n).toFixed(1)} retries on average (worst ${worst}), ${(ramps / n).toFixed(1)} ramps, ${Math.round((100 * reach) / n)}% of the land walkable from the start, main road ${(road / n).toFixed(1)} cells, ${Math.round((100 * lakes) / n)}% with water or pools, ${Date.now() - t} ms`);
}
{ let rooms = 0; const kinds = new Set();
  for (let seed = 1; seed <= n; seed++) { const P = planIndoor(seed); rooms += P.rooms.length; kinds.add(P.rooms.map((r) => r.role + r.z1).join());
    if (!P.locked || !P.sw || P.locked === P.sw) fail('depot', seed, 'no locked room, or its switch is inside it'); if (P.sw.depth > P.locked.depth) fail('depot', seed, 'the switch is past the locked door');
    for (const r of P.rooms) { if (r.z0 - r.z1 < 5) fail('depot', seed, 'room too short: ' + (r.z0 - r.z1)); if (r.door + 0.75 > r.z0 - 0.5 || r.door - 0.75 < r.z1 + 0.5) fail('depot', seed, 'door outside its room'); } }
  console.log(`depot: ${n} seeds, ${kinds.size} different buildings, ${(rooms / n).toFixed(1)} rooms on average`); }
console.log(bad ? bad + ' FAILURES' : 'all checks passed'); process.exit(bad ? 1 : 0);
