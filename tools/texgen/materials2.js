// Second material set, added after the texture inventory (see COVERAGE.md): the kinds of world texture the
// four games use that the first 20 materials did not cover. Importing this file registers them in MATERIALS.
import { MATERIALS, fbm, worley, hash, util, TAU } from './core.js';

const { clamp, mix, sstep, mod, fract, cnt, even } = util;
const edge = (bx, by) => Math.min(Math.min(bx, 1 - bx), Math.min(by, 1 - by));
const WOOD = [28, 0.65, 0.55], DARK = [20, 0.6, 0.16], IRON = [215, 0.1, 0.45];

function scallop(rows0, cols0, round) {
  return (c) => {
    const ny = even(cnt(rows0, c.sy)), nx = cnt(cols0, c.sx), s = c.seed;
    return (u, v, o) => {
      const y = v * ny, r = Math.floor(y), by = y - r;
      const x = u * nx + (r % 2) * 0.5, q = Math.floor(x), bx = x - q, cx = 2 * bx - 1;
      const arc = 0.5 + 0.5 * Math.sqrt(Math.max(0, 1 - cx * cx)), inside = by < arc, id = hash(mod(q, nx), mod(r, ny), s);
      const g = by / arc, shine = round ? clamp(1 - Math.hypot(cx + 0.3, g - 0.45) / 0.5) : 0;
      o.h = inside ? 0.3 + 0.7 * g : 0.08;
      o.t = inside ? 0.35 + 0.25 * g + shine * 0.35 + (id - 0.5) * 0.3 * c.vary : 0.15;
      o.m = inside ? 0 : 0.8;
    };
  };
}

const NEW = {
  // ---- stone and masonry
  carved: { label: 'Carved panel', cat: 'Stone and masonry', A: [38, 0.3, 0.62], B: [30, 0.3, 0.3],
    make(c) {
      const s = c.seed, kind = Math.floor(hash(1, 2, s) * 3);
      return (u, v, o) => {
        const d = edge(u, v), x = u - 0.5, y = v - 0.5, r = Math.hypot(x, y), a = Math.atan2(y, x);
        const frame = sstep(0.05, 0.08, d) - sstep(0.13, 0.16, d), inner = sstep(0.17, 0.2, d);
        const wv = kind === 0 ? Math.sin(TAU * (r * 5 - a / TAU)) : kind === 1 ? Math.cos(TAU * Math.max(Math.abs(x), Math.abs(y)) * 6) : Math.cos(TAU * (Math.abs(x) + Math.abs(y)) * 5);
        const motif = sstep(-0.3, 0.3, wv) * inner, nz = fbm(u, v, 6, 6, 3, s + 3);
        o.h = 0.3 + 0.5 * frame + 0.4 * motif + nz * 0.1; o.t = 0.42 + (nz - 0.5) * 0.35 + 0.1 * frame + 0.08 * motif; o.m = 0;
      };
    } },
  glyphs: { label: 'Engraved glyphs', cat: 'Stone and masonry', A: [42, 0.4, 0.7], B: [30, 0.4, 0.3],
    make(c) {
      const nx = cnt(3, c.sx), ny = cnt(3, c.sy), s = c.seed;
      return (u, v, o) => {
        const x = u * nx, y = v * ny, ix = Math.floor(x), iy = Math.floor(y), lx = (x - ix) * 7 - 1, ly = (y - iy) * 7 - 1;
        const i = Math.floor(lx), j = Math.floor(ly), cell = mod(ix, nx) + mod(iy, ny) * 31;
        const bit = i >= 0 && i < 5 && j >= 0 && j < 5 && hash(cell, Math.min(i, 4 - i) + j * 5, s) > 0.5 ? 1 : 0;
        const nz = fbm(u, v, 6 * c.ax, 6 * c.ay, 3, s + 3);
        o.h = 0.75 - 0.5 * bit + nz * 0.1; o.t = 0.52 - 0.2 * bit + (nz - 0.5) * 0.4; o.m = bit * 0.5;
      };
    } },
  trim: { label: 'Frieze / trim band', cat: 'Stone and masonry', A: [42, 0.25, 0.7], B: [30, 0.3, 0.3], tileV: false,
    make(c) {
      const n = cnt(4, c.sx), s = c.seed;
      return (u, v, o) => {
        const fu = fract(u * n), band = v < 0.12 || v > 0.88;
        const hz = Math.abs(v - (fu < 0.5 ? 0.33 : 0.67)) < 0.06, vt = Math.min(fu, Math.abs(fu - 0.5), 1 - fu) < 0.06 && v > 0.27 && v < 0.73;
        const nz = fbm(u, v, 8 * c.ax, 4 * c.ay, 3, s);
        const up = band ? 1 : hz || vt ? 0.85 : 0.3;
        o.h = up; o.t = 0.38 + up * 0.2 + (nz - 0.5) * 0.3; o.m = 0;
      };
    } },
  herringbone: { label: 'Herringbone paving', cat: 'Stone and masonry', A: [18, 0.5, 0.58], B: [30, 0.15, 0.4],
    make(c) {
      const nx = 4 * cnt(1, c.sx), ny = 4 * cnt(1, c.sy), s = c.seed, gap = 0.08 * c.gap;
      return (u, v, o) => {
        const x = u * nx, y = v * ny, X = Math.floor(x), Y = Math.floor(y), fx = x - X, fy = y - Y, k = mod(X - Y, 4);
        let bx, by, ix, iy, d;
        if (k < 2) { bx = (k + fx) / 2; by = fy; ix = X - k; iy = Y; d = Math.min(Math.min(bx, 1 - bx) * 2, Math.min(by, 1 - by)); }
        else { by = (3 - k + fy) / 2; bx = fx; ix = X; iy = Y - (3 - k); d = Math.min(Math.min(by, 1 - by) * 2, Math.min(bx, 1 - bx)); }
        const mask = sstep(gap, gap + 0.12, d), id = hash(mod(ix, nx), mod(iy, ny), s), nz = fbm(u, v, 6 * c.ax, 6 * c.ay, 3, s + 2);
        o.h = mask * (0.8 + 0.2 * nz); o.t = 0.5 + (id - 0.5) * 0.45 * c.vary + (nz - 0.5) * 0.3; o.m = 1 - mask;
      };
    } },
  marble: { label: 'Marble', cat: 'Stone and masonry', A: [40, 0.06, 0.95], B: [150, 0.25, 0.5], lum: 1.6, bevel: 0.15, contrast: 0.7,
    make(c) {
      const s = c.seed, fx = 3 * c.sx, fy = 3 * c.sy;
      return (u, v, o) => {
        const w = fbm(u, v, 2 * c.ax, 2 * c.ay, 3, s + 1) - 0.5, a = fbm(u + w * 0.4, v + w * 0.4, fx, fy, 4, s);
        const vein = 1 - sstep(0, 0.035, Math.abs(a - 0.5)), b = fbm(u - w * 0.3, v + w * 0.2, fx * 2, fy * 2, 3, s + 9);
        const v2 = 0.5 * (1 - sstep(0, 0.02, Math.abs(b - 0.5)));
        o.h = 0.5; o.t = 0.6 + (a - 0.5) * 0.5 - Math.max(vein, v2) * 0.25; o.m = Math.max(vein, v2) * 0.8 * c.vary;
      };
    } },
  plaster: { label: 'Plaster / concrete', cat: 'Stone and masonry', A: [40, 0.12, 0.85], B: [30, 0.25, 0.5], bevel: 0.5, contrast: 0.7,
    make(c) {
      const s = c.seed, W = {};
      return (u, v, o) => {
        const a = fbm(u, v, 3 * c.sx, 3 * c.sy, 4, s), st = fbm(u, v, 2 * c.ax, 2 * c.ay, 3, s + 7);
        worley(u, v, 8 * c.ax, 8 * c.ay, s + 1, 1, W);
        const pit = W.id > 0.72 && W.f1 < 0.1 ? 1 : 0;
        o.h = 0.6 - pit * 0.5 + a * 0.2; o.t = 0.55 + (a - 0.5) * 0.4 - pit * 0.25; o.m = sstep(0.58, 0.72, st) * 0.6 * c.vary;
      };
    } },
  gravel: { label: 'Gravel / pebbles', cat: 'Ground', A: [35, 0.15, 0.68], B: [30, 0.3, 0.25],
    make(c) {
      const nx = cnt(7, c.sx), ny = cnt(7, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        worley(u, v, nx, ny, s, 1, W);
        const e = W.f2 - W.f1, stone = sstep(0.04, 0.22, e);
        o.h = stone * (0.6 + 0.4 * (1 - W.f1)); o.t = 0.3 + W.id * 0.4 * c.vary + stone * 0.2 - W.f1 * 0.15; o.m = 1 - stone;
      };
    } },
  // ---- ground
  crackedearth: { label: 'Cracked earth', cat: 'Ground', A: [28, 0.6, 0.6], B: [20, 0.6, 0.18],
    make(c) {
      const nx = cnt(3, c.sx), ny = cnt(3, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        const w = fbm(u, v, 4 * c.ax, 4 * c.ay, 2, s + 1) - 0.5, nz = fbm(u, v, 8 * c.ax, 8 * c.ay, 3, s + 2);
        worley(u + w * 0.08, v + w * 0.08, nx, ny, s, 1, W);
        const e = W.f2 - W.f1, id = W.id;
        let crack = 1 - sstep(0.015 * c.gap, 0.015 * c.gap + 0.05, e);
        worley(u - w * 0.1, v + w * 0.05, nx * 2, ny * 2, s + 40, 1, W);
        crack = Math.max(crack, (1 - sstep(0.0, 0.035, W.f2 - W.f1)) * (id > 0.4 ? 0.7 : 0));
        o.h = 1 - crack; o.t = 0.48 + (id - 0.5) * 0.3 * c.vary + sstep(0, 0.35, e) * 0.12 + (nz - 0.5) * 0.35; o.m = crack;
      };
    } },
  moss: { label: 'Moss / slime', cat: 'Nature', A: [95, 0.75, 0.55], B: [70, 0.8, 0.7],
    make(c) {
      const nx = cnt(5, c.sx), ny = cnt(5, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        worley(u, v, nx, ny, s, 1, W);
        const dome = clamp(1 - W.f1 / 0.75), a = fbm(u, v, 3 * c.ax, 3 * c.ay, 3, s + 1);
        o.h = dome; o.t = 0.25 + dome * 0.45 + (a - 0.5) * 0.3; o.m = sstep(0.6, 0.8, W.id) * dome * c.vary;
      };
    } },
  flowers: { label: 'Flower meadow', cat: 'Nature', A: [105, 0.7, 0.5], B: [50, 0.9, 1], C: [350, 0.6, 1],
    make(c) {
      const g = MATERIALS.grass.make({ ...c, vary: 0 }), nx = cnt(5, c.sx), ny = cnt(5, c.sy), s = c.seed + 60, W = {};
      return (u, v, o) => {
        g(u, v, o);
        worley(u, v, nx, ny, s, 1, W);
        if (W.id > 1 - 0.55 * Math.min(c.vary, 1.8) && W.f1 < 0.2) { const core = W.f1 < 0.06; o.t = core ? 0.25 : 0.62; o.h = 1; if (hash(Math.floor(W.id * 9999), 1, s) > 0.5) o.m = 1; else o.k = 1; }
      };
    } },
  asphalt: { label: 'Asphalt / road', cat: 'Ground', A: [220, 0.08, 0.42], B: [50, 0.1, 0.95], bevel: 0.3, grain: 2, speckle: 0.08, contrast: 0.7,
    make(c) {
      const s = c.seed;
      return (u, v, o) => { const a = fbm(u, v, 4 * c.sx, 4 * c.sy, 3, s); o.h = a; o.t = 0.5 + (a - 0.5) * 0.35; o.m = 0; };
    } },
  roadline: { label: 'Road with lane line', cat: 'Ground', A: [220, 0.08, 0.42], B: [50, 0.15, 1], bevel: 0.3, grain: 2, speckle: 0.08, contrast: 0.7,
    make(c) {
      const s = c.seed, n = cnt(1, c.sy);
      return (u, v, o) => {
        const a = fbm(u, v, 4 * c.ax, 4 * c.ay, 3, s), wear = sstep(0.3, 0.45, fbm(u, v, 6 * c.ax, 6 * c.ay, 2, s + 3));
        const line = Math.abs(u - 0.5) < 0.05 / c.ax && fract(v * n) < 0.6 ? 1 : 0;
        o.h = a; o.t = 0.5 + (a - 0.5) * 0.35 + line * 0.25; o.m = line * wear;
      };
    } },
  // ---- wood and woven
  thatch: { label: 'Thatch / straw', cat: 'Wood and woven', A: [45, 0.6, 0.72], B: [35, 0.6, 0.3],
    make(c) {
      const ny = cnt(3, c.sy), s = c.seed;
      return (u, v, o) => {
        const st0 = fbm(u, v, 10 * c.sx, 1, 2, s + 5), y = v * ny + st0 * 0.35, r = Math.floor(y), by = y - r;
        const st = fbm(u + hash(mod(r, ny), 1, s), v, 24 * c.sx, 2 * c.sy, 2, s);
        const sh = 1 - sstep(0, 0.22, by);
        o.h = by; o.t = 0.3 + 0.45 * st + by * 0.15 - sh * 0.3; o.m = sh * 0.6;
      };
    } },
  weave: { label: 'Wicker / basket weave', cat: 'Wood and woven', A: [32, 0.6, 0.6], B: DARK,
    make(c) {
      const nx = even(cnt(4, c.sx)), ny = even(cnt(4, c.sy)), s = c.seed;
      return (u, v, o) => {
        const x = u * nx, y = v * ny, ix = Math.floor(x), iy = Math.floor(y), bx = x - ix, by = y - iy, hz = (ix + iy) & 1;
        const across = hz ? by : bx, along = hz ? bx : by;
        const prof = Math.sin(Math.PI * across) * (0.55 + 0.45 * Math.sin(Math.PI * along));
        const g = hz ? fbm(u, v, 2 * c.ax, 16 * c.ay, 2, s) : fbm(u, v, 16 * c.ax, 2 * c.ay, 2, s + 1);
        o.h = prof; o.t = 0.3 + prof * 0.35 + (g - 0.5) * 0.3; o.m = sstep(0.25, 0.05, prof);
      };
    } },
  stump: { label: 'Log end / tree rings', cat: 'Wood and woven', A: [40, 0.55, 0.78], B: [28, 0.5, 0.3], tile: false,
    make(c) {
      const s = c.seed;
      return (u, v, o) => {
        const w = fbm(u, v, 3, 3, 3, s), r = Math.hypot(u - 0.5, v - 0.5) * 2 * (1 + (w - 0.5) * 0.25);
        const ring = 0.5 + 0.5 * Math.sin(TAU * r * 6 * c.scale + w * 3), bark = sstep(0.82, 0.9, r);
        o.h = bark ? 0.9 : 0.5 + ring * 0.2; o.t = bark ? 0.35 + (w - 0.5) * 0.6 : 0.5 + ring * 0.22 - r * 0.1; o.m = bark;
      };
    } },
  door: { label: 'Door', cat: 'Parts (do not tile)', A: WOOD, B: IRON, tile: false,
    make(c) {
      const s = c.seed;
      return (u, v, o) => {
        const d = edge(u, v), frame = d < 0.07, px = u * 4, pf = px - Math.floor(px);
        const g = fbm(u, v, 14, 2, 3, s + Math.floor(px));
        const band = !frame && (Math.abs(v - 0.22) < 0.06 || Math.abs(v - 0.78) < 0.06);
        const rv = band ? clamp(1 - Math.hypot(fract(u * 4) - 0.5, (Math.abs(v - 0.5) - 0.28) * 4) / 0.14) : 0;
        const hr = Math.hypot(u - 0.78, v - 0.52), ring = Math.abs(hr - 0.07) < 0.022;
        o.h = frame ? 1 : band ? 0.85 + rv * 0.15 : ring ? 0.95 : 0.55 * sstep(0.02, 0.1, Math.min(pf, 1 - pf));
        o.t = frame ? 0.3 + (g - 0.5) * 0.3 : band || ring ? 0.45 + rv * 0.3 : 0.5 + (g - 0.5) * 0.5;
        o.m = band || ring ? 1 : 0;
      };
    } },
  // ---- metal and tech
  panel: { label: 'Machine panels', cat: 'Metal and tech', A: [210, 0.1, 0.52], B: [30, 0.9, 0.95],
    make(c) {
      const nx = cnt(2, c.sx), ny = cnt(2, c.sy), s = c.seed;
      return (u, v, o) => {
        const x = u * nx, y = v * ny, ix = Math.floor(x), iy = Math.floor(y), bx = x - ix, by = y - iy, d = edge(bx, by);
        const h0 = hash(mod(ix, nx), mod(iy, ny), s), type = Math.floor(h0 * 4), seam = sstep(0.02, 0.06, d);
        const br = fbm(u, v, 2 * c.ax, 16 * c.ay, 3, s + 1);
        let h = 0.6, t = 0.5, m = 0;
        if (type === 0) { const rx = Math.min(bx, 1 - bx) - 0.13, ry = Math.min(by, 1 - by) - 0.13, rv = clamp(1 - Math.hypot(rx, ry) / 0.07); h += rv * 0.4; t += rv * 0.2; }
        else if (type === 1) { if (d > 0.18) { const sl = fract(by * 6) < 0.5; h = sl ? 0.15 : 0.75; t = sl ? 0.12 : 0.55; } }
        else if (type === 2) { if (d > 0.2) { h = 0.35; t = 0.4; } if (Math.hypot(bx - 0.72, by - 0.3) < 0.07) { m = c.vary > 0 ? 1 : 0; t = 0.6; h = 0.7; } }
        else { const p = Math.abs(by - 0.5) / 0.2; if (p < 1) { const pr = Math.sqrt(1 - p * p); h = 0.6 + pr * 0.4; t = 0.3 + pr * 0.35 + (by < 0.5 ? 0.12 : 0); } }
        o.h = h * seam; o.t = t + (br - 0.5) * 0.25 + (h0 - 0.5) * 0.12; o.m = m;
      };
    } },
  hazard: { label: 'Hazard stripes', cat: 'Metal and tech', A: [50, 0.95, 0.95], B: [0, 0, 0.14], bevel: 0.2, lum: 1.5,
    make(c) {
      const nx = cnt(2, c.sx), ny = cnt(2, c.sy), s = c.seed;
      return (u, v, o) => { const a = fbm(u, v, 4 * c.ax, 4 * c.ay, 3, s); o.h = 0.5; o.t = 0.5 + (a - 0.5) * 0.3; o.m = fract(u * nx + v * ny) < 0.5 ? 0 : 1; };
    } },
  corrugated: { label: 'Corrugated sheet', cat: 'Metal and tech', A: [200, 0.1, 0.65], B: [18, 0.7, 0.42],
    make(c) {
      const n = cnt(8, c.sx), s = c.seed;
      return (u, v, o) => {
        const r = 0.5 + 0.5 * Math.sin(TAU * u * n), st = fbm(u, v, 8 * c.ax, 2 * c.ay, 3, s);
        o.h = r; o.t = 0.4 + 0.25 * r + (st - 0.5) * 0.2; o.m = sstep(0.58, 0.72, st) * c.vary;
      };
    } },
  // ---- decor
  diamonds: { label: 'Diamond pattern', cat: 'Fabric and decor', A: [280, 0.6, 0.5], B: [40, 0.7, 0.8],
    make(c) {
      const nx = cnt(2, c.sx), ny = cnt(2, c.sy), s = c.seed;
      return (u, v, o) => {
        const p = u * nx + v * ny, q = u * nx - v * ny, a = fract(p), b = fract(q), d = Math.min(Math.min(a, 1 - a), Math.min(b, 1 - b));
        const nz = fbm(u, v, 4 * c.ax, 4 * c.ay, 3, s);
        o.h = sstep(0.03 * c.gap, 0.03 * c.gap + 0.08, d); o.t = 0.5 + (nz - 0.5) * 0.3; o.m = (Math.floor(p) + Math.floor(q)) & 1;
      };
    } },
  curtain: { label: 'Curtain / cloth folds', cat: 'Fabric and decor', A: [355, 0.8, 0.6], B: [45, 0.7, 0.8], grain: 0.6,
    make(c) {
      const n = cnt(4, c.sx), s = c.seed;
      return (u, v, o) => {
        const f = Math.sin(TAU * (u * n + 0.12 * Math.sin(TAU * v) + 0.3 * fbm(u, v, 2 * c.ax, 1, 2, s)));
        o.h = 0.5 + 0.5 * f; o.t = 0.5 + 0.28 * f; o.m = 0;
      };
    } },
  carpet: { label: 'Carpet', cat: 'Fabric and decor', A: [355, 0.8, 0.55], B: [45, 0.7, 0.85], bevel: 0.2, grain: 1.8,
    make(c) {
      const nx = cnt(3, c.sx), ny = cnt(3, c.sy), s = c.seed;
      return (u, v, o) => {
        const a = fbm(u, v, 4 * c.ax, 4 * c.ay, 3, s), dx = fract(u * nx) - 0.5, dy = fract(v * ny) - 0.5;
        o.h = 0.5; o.t = 0.5 + (a - 0.5) * 0.25; o.m = Math.abs(dx) + Math.abs(dy) < 0.16 ? c.vary : 0;
      };
    } },
  stainedglass: { label: 'Stained glass', cat: 'Fabric and decor', A: [0, 0.9, 0.85], B: [220, 0.9, 0.85], C: [50, 0.95, 0.95], bevel: 0.2, contrast: 1.35,
    make(c) {
      const nx = cnt(4, c.sx), ny = cnt(4, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        worley(u, v, nx, ny, s, 1, W);
        const lead = 1 - sstep(0.03 * c.gap, 0.03 * c.gap + 0.05, W.f2 - W.f1), pick = hash(Math.floor(W.id * 9999), 2, s);
        o.h = 1 - lead; o.t = lead > 0.5 ? 0 : 0.5 + (W.id - 0.5) * 0.3 + (0.4 - W.f1) * 0.25; o.m = pick > 0.33 && pick < 0.66 ? 1 : 0; o.k = pick >= 0.66 ? 1 : 0;
      };
    } },
  window: { label: 'Window', cat: 'Parts (do not tile)', A: WOOD, B: DARK, C: [205, 0.6, 0.85], tile: false,
    make() {
      return (u, v, o) => {
        const d = edge(u, v), frame = d < 0.1, mull = Math.abs(u - 0.5) < 0.035 || Math.abs(v - 0.5) < 0.035;
        const glint = Math.abs(fract((u + v) * 1.0) - 0.45) < 0.07 ? 0.3 : 0;
        if (frame || mull) { o.h = 1; o.t = 0.5; o.m = 0; o.k = 0; } else { o.h = 0.3; o.t = 0.35 + 0.25 * (1 - (u + v) / 2) + glint; o.m = 0; o.k = 1; }
      };
    } },
  nightwindows: { label: 'Building windows at night', cat: 'Fabric and decor', A: [230, 0.5, 0.3], B: [45, 0.7, 1], bevel: 0, grain: 0.4,
    make(c) {
      const nx = cnt(6, c.sx), ny = cnt(6, c.sy), s = c.seed;
      return (u, v, o) => {
        const x = u * nx, y = v * ny, ix = Math.floor(x), iy = Math.floor(y), bx = x - ix, by = y - iy;
        const win = bx > 0.25 && bx < 0.75 && by > 0.2 && by < 0.8, lit = hash(mod(ix, nx), mod(iy, ny), s) > 1 - 0.45 * c.vary;
        o.h = 0.5; o.t = win ? (lit ? 0.7 : 0.2) : 0.4; o.m = win && lit ? 1 : 0;
      };
    } },
  // ---- nature
  crystal: { label: 'Crystal / gems', cat: 'Nature', A: [190, 0.55, 0.85], B: [200, 0.1, 1], lum: 1.4, bevel: 0.5,
    make(c) {
      const nx = cnt(3, c.sx), ny = cnt(3, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        worley(u, v, nx, ny, s, 1, W);
        const id = W.id, f1 = W.f1, e = W.f2 - W.f1;
        worley(u, v, nx * 2, ny * 2, s + 9, 1, W);
        const rim = 1 - sstep(0, 0.05, e);
        o.h = id; o.t = 0.25 + id * 0.35 + W.id * 0.25 + (0.5 - f1) * 0.2 + rim * 0.3; o.m = rim;
      };
    } },
  scales: { label: 'Scales', cat: 'Nature', A: [150, 0.6, 0.5], B: [150, 0.6, 0.15], make: scallop(5, 5, true) },
  // ---- liquids and sky
  gradient: { label: 'Gradient / sky', cat: 'Liquids and sky', A: [215, 0.6, 0.9], B: [200, 0.15, 1], bevel: 0, grain: 0.3, lum: 1.5, tileV: false,
    make() { return (u, v, o) => { o.h = 0.5; o.t = 0.5; o.m = v; }; } },
  clouds: { label: 'Clouds', cat: 'Liquids and sky', A: [215, 0.65, 0.88], B: [210, 0.04, 1], bevel: 0.3, grain: 0.4, lum: 1.6,
    make(c) {
      const s = c.seed;
      return (u, v, o) => { const a = fbm(u, v, 2 * c.sx, 3 * c.sy, 4, s); o.h = a; o.t = 0.45 + (a - 0.5) * 0.5; o.m = sstep(0.5, 0.64, a); };
    } },
  waterfall: { label: 'Waterfall', cat: 'Liquids and sky', A: [205, 0.6, 0.82], B: [200, 0.04, 1], bevel: 0.1, lum: 1.3,
    make(c) {
      const s = c.seed;
      return (u, v, o) => { const a = fbm(u, v, 10 * c.sx, 2 * c.sy, 3, s), f = fbm(u, v, 8 * c.sx, 3 * c.sy, 2, s + 4); o.h = a; o.t = 0.45 + (a - 0.5) * 0.7; o.m = sstep(0.58, 0.72, f); };
    } },
  // ---- cutouts (one-bit alpha)
  lattice: { label: 'Diagonal lattice / chain link', cat: 'Cutouts', A: IRON, B: DARK, cutout: true,
    make(c) {
      const nx = cnt(3, c.sx), ny = cnt(3, c.sy);
      return (u, v, o) => {
        const a = fract(u * nx + v * ny), b = fract(u * nx - v * ny), d = Math.min(Math.min(a, 1 - a), Math.min(b, 1 - b)), w = 0.11 * c.gap;
        o.a = d < w ? 1 : 0; o.h = 1 - d / w; o.t = 0.35 + 0.35 * (1 - d / w); o.m = 0;
      };
    } },
  grate: { label: 'Grid grate', cat: 'Cutouts', A: IRON, B: DARK, cutout: true,
    make(c) {
      const nx = cnt(4, c.sx), ny = cnt(4, c.sy);
      return (u, v, o) => { const d = edge(fract(u * nx), fract(v * ny)), w = 0.16 * c.gap; o.a = d < w ? 1 : 0; o.h = 1 - d / w; o.t = 0.35 + 0.35 * (1 - d / w); o.m = 0; };
    } },
  bars: { label: 'Iron bars', cat: 'Cutouts', A: IRON, B: DARK, cutout: true,
    make(c) {
      const n = cnt(4, c.sx);
      return (u, v, o) => {
        const p = Math.abs(fract(u * n) - 0.5) / 0.15, rail = Math.abs(v - 0.1) < 0.045 || Math.abs(v - 0.9) < 0.045;
        const pr = p < 1 ? Math.sqrt(1 - p * p) : 0;
        o.a = p < 1 || rail ? 1 : 0; o.h = rail ? 0.9 : pr; o.t = rail ? 0.5 : 0.25 + pr * 0.45; o.m = 0;
      };
    } },
  picket: { label: 'Picket fence', cat: 'Cutouts', A: [35, 0.35, 0.78], B: DARK, cutout: true, tileV: false,
    make(c) {
      const n = cnt(4, c.sx), s = c.seed;
      return (u, v, o) => {
        const x = u * n, i = Math.floor(x), px = Math.abs(x - i - 0.5), top = 0.08 + px * 0.5;
        const pk = px < 0.36 && v > top, rail = Math.abs(v - 0.4) < 0.05 || Math.abs(v - 0.82) < 0.05;
        const g = fbm(u, v, 16 * c.ax, 2 * c.ay, 2, s + mod(i, n));
        o.a = pk || rail ? 1 : 0; o.h = pk ? 1 : 0.5; o.t = (pk ? 0.55 : 0.35) + (g - 0.5) * 0.4; o.m = 0;
      };
    } },
  fern: { label: 'Fern / plant sprite', cat: 'Cutouts', A: [110, 0.75, 0.5], B: [80, 0.75, 0.65], cutout: true, tile: false,
    make(c) {
      const s = c.seed, n = 7;
      return (u, v, o) => {
        const x = u - 0.5, y = 0.98 - v, r = Math.hypot(x, y), a = Math.atan2(x, y) / (Math.PI * 0.36); // -1..1 across the fan
        const la = (a * 0.5 + 0.5) * n, li = Math.floor(la), lf = la - li - 0.5;
        const R = (0.72 + 0.24 * hash(li * 7 + 3, 11, s)) * (1 - 0.35 * Math.abs(a)), tpos = r / R, wd = 0.42 * Math.sin(Math.PI * clamp(tpos)) * (1 - 0.3 * tpos);
        const on = li >= 0 && li < n && tpos < 1 && Math.abs(lf) < wd && y > 0;
        o.a = on ? 1 : 0; o.h = 1 - Math.abs(lf) / Math.max(wd, 0.01);
        o.t = 0.3 + 0.35 * tpos + (Math.abs(lf) < 0.05 ? -0.15 : 0) + (hash(li, 2, s) - 0.5) * 0.2; o.m = hash(li, 3, s) > 0.6 ? c.vary * 0.7 : 0;
      };
    } },
  vines: { label: 'Hanging vines', cat: 'Cutouts', A: [110, 0.75, 0.45], B: [80, 0.75, 0.6], cutout: true, tileV: false,
    make(c) {
      const s = c.seed, n = cnt(4, c.sx), W = {};
      return (u, v, o) => {
        const x = u * n, i = Math.floor(x), hi = mod(i, n), len = 0.45 + 0.55 * hash(hi, 1, s);
        const cx = 0.5 + 0.25 * Math.sin(TAU * (v * 1.5 + hash(hi, 2, s))), d = Math.abs(x - i - cx);
        worley(u, v, 6 * c.ax, 6 * c.ay, s, 1, W);
        const stem = d < 0.09, leaf = d < 0.32 && W.f1 < 0.34 && W.id > 0.3;
        o.a = v < len && (stem || leaf) ? 1 : 0; o.h = 1 - W.f1; o.t = stem && !leaf ? 0.25 : 0.4 + W.id * 0.35 - W.f1 * 0.4; o.m = W.id > 0.8 ? c.vary : 0;
      };
    } },
  grasstuft: { label: 'Grass tuft', cat: 'Cutouts', A: [100, 0.75, 0.52], B: [70, 0.8, 0.65], cutout: true, tileV: false,
    make(c) {
      const s = c.seed, n = cnt(8, c.sx);
      return (u, v, o) => {
        const x = u * n, i0 = Math.floor(x); let best = 0, bt = 0, bm = 0;
        for (let i = i0 - 2; i <= i0 + 2; i++) {
          const hi = mod(i, n), hg = 0.45 + 0.5 * hash(hi, 1, s), lean = (hash(hi, 2, s) - 0.5) * 1.6, y = (1 - v) / hg;
          if (y < 0 || y > 1) continue;
          const cx = i + 0.5 + lean * y * y, wd = 0.5 * (1 - y);
          if (Math.abs(x - cx) < wd) { const q = 1 - Math.abs(x - cx) / wd; if (q > best) { best = q; bt = 0.3 + 0.45 * y + (hash(hi, 3, s) - 0.5) * 0.2; bm = hash(hi, 4, s) > 0.7 ? 1 : 0; } }
        }
        o.a = best > 0 ? 1 : 0; o.h = best; o.t = bt; o.m = bm * c.vary;
      };
    } },
};

const CATS = {
  'Stone and masonry': ['brick', 'blocks', 'cobble', 'flagstone', 'tiles'], Ground: ['dirt', 'sand', 'snow', 'ice', 'grass'],
  Nature: ['rock', 'bark', 'lava'], 'Wood and woven': ['planks', 'woodgrain', 'shingles'], 'Metal and tech': ['metal'],
  'Liquids and sky': ['water'], Cutouts: ['leaves'], 'Parts (do not tile)': ['crate'],
};
for (const [cat, keys] of Object.entries(CATS)) for (const k of keys) MATERIALS[k].cat = cat;
Object.assign(MATERIALS, NEW);

// How a surface behaves in the game, the way the N64 did it: scroll = texture slides (repeats per second),
// scroll2 = a second copy sliding another way and averaged in, glow = drawn at full brightness whatever the
// vertex shading says, shine = fake reflection that follows the camera.
const ANIM = {
  lava: { scroll: [0.012, 0.02], scroll2: [-0.016, 0.009], glow: 1 }, water: { scroll: [0.03, 0.012], scroll2: [-0.02, 0.025], shine: 0.3 },
  waterfall: { scroll: [0, 0.7], scroll2: [0.01, 0.45] }, clouds: { scroll: [0.012, 0] }, gradient: { glow: 1 },
  nightwindows: { glow: 0.85 }, stainedglass: { glow: 0.6 }, crystal: { glow: 0.25, shine: 0.5 },
  metal: { shine: 0.35 }, panel: { shine: 0.2 }, corrugated: { shine: 0.25 }, ice: { shine: 0.4 }, marble: { shine: 0.15 }, window: { shine: 0.3 },
};
for (const [k, v] of Object.entries(ANIM)) MATERIALS[k].anim = v;
export const CATEGORIES = ['Stone and masonry', 'Ground', 'Nature', 'Wood and woven', 'Metal and tech', 'Fabric and decor', 'Liquids and sky', 'Cutouts', 'Parts (do not tile)'];
