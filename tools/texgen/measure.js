// Same measurements as analysis/geometry.py, for a built scene, so generated worlds can be compared with the games.
// parts: [{ geometry (BufferGeometry with position, uv, color), size: [texW, texH], alpha }]; PH = player height in scene units.
export function measure(parts, PH = 1.2) {
  const T = []; let tris = 0, lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9], alphaA = 0;
  for (const p of parts) {
    const g = p.geometry, P = g.attributes.position, U = g.attributes.uv, C = g.attributes.color, ix = g.index, n = ix ? ix.count : P.count;
    for (let i = 0; i < n; i += 3) {
      const v = [0, 1, 2].map((k) => (ix ? ix.getX(i + k) : i + k)), q = v.map((j) => [P.getX(j), P.getY(j), P.getZ(j)]);
      const e1 = q[1].map((x, k) => x - q[0][k]), e2 = q[2].map((x, k) => x - q[0][k]), c = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]], l = Math.hypot(...c), area = l / 2;
      if (area < 1e-9) continue;
      for (const pt of q) for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], pt[k]); hi[k] = Math.max(hi[k], pt[k]); }
      const d = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]), edge = Math.max(d(q[0], q[1]), d(q[1], q[2]), d(q[2], q[0])) / PH;
      const uv = v.map((j) => [U.getX(j), U.getY(j)]), ua = Math.abs((uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1])) / 2;
      const L = v.map((j) => (C.getX(j) + C.getY(j) + C.getZ(j)) / 3), sat = v.map((j) => { const a = [C.getX(j), C.getY(j), C.getZ(j)], mx = Math.max(...a); return mx ? (mx - Math.min(...a)) / mx : 0; });
      T.push({ area, ny: Math.abs(c[1] / l), edge, texel: Math.sqrt((ua * p.size[0] * p.size[1]) / area) * PH, rep: Math.max(Math.max(...uv.map((u) => u[0])) - Math.min(...uv.map((u) => u[0])), Math.max(...uv.map((u) => u[1])) - Math.min(...uv.map((u) => u[1]))),
        lum: (L[0] + L[1] + L[2]) / 3, grad: Math.max(...L) - Math.min(...L), sat: (sat[0] + sat[1] + sat[2]) / 3, y: (q[0][1] + q[1][1] + q[2][1]) / 3 });
      tris++; if (p.alpha) alphaA += area;
    }
  }
  const tot = T.reduce((s, t) => s + t.area, 0), share = (f) => T.reduce((s, t) => s + (f(t) ? t.area : 0), 0) / tot;
  const wq = (k, q, f = () => true) => { const a = T.filter(f).sort((x, y) => x[k] - y[k]), w = a.reduce((s, t) => s + t.area, 0); let c = 0; for (const t of a) { c += t.area; if (c >= q * w) return t[k]; } return 0; };
  const bands = {}; for (const t of T) if (t.ny > 0.94) { const b = Math.round(t.y / (PH / 4)); bands[b] = (bands[b] || 0) + t.area; }
  const bs = Object.values(bands).sort((a, b) => b - a), ft = bs.reduce((s, v) => s + v, 0), r = (v) => +v.toFixed(3);
  return { tris, width: r(Math.max(hi[0] - lo[0], hi[2] - lo[2]) / PH), height: r((hi[1] - lo[1]) / PH), trisPer100: r((tris / (tot / PH / PH)) * 100), alpha: r(alphaA / tot),
    flat: r(share((t) => t.ny > 0.94)), gentle: r(share((t) => t.ny <= 0.94 && t.ny > 0.7)), steep: r(share((t) => t.ny <= 0.7 && t.ny > 0.3)), wall: r(share((t) => t.ny <= 0.3)),
    edgeAreaMed: r(wq('edge', 0.5)), texel: r(wq('texel', 0.5, (t) => t.texel > 0)), rep: r(wq('rep', 0.5)), lum: r(T.reduce((s, t) => s + t.lum * t.area, 0) / tot), lumP10: r(wq('lum', 0.1)), lumP90: r(wq('lum', 0.9)),
    sat: r(T.reduce((s, t) => s + t.sat * t.area, 0) / tot), graded: r(share((t) => t.grad > 0.08)), plateau3: r((bs[0] + (bs[1] || 0) + (bs[2] || 0)) / ft), levels: bs.filter((v) => v > 0.03 * ft).length };
}
