// N64-style procedural texture generator: pure JS, no dependencies (runs in the browser and in Node).
// The numbers in STYLES come from measuring 6,040 textures of four N64 games; see ANALYSIS.md.

export const TAU = Math.PI * 2;
const clamp = (x, a = 0, b = 1) => (x < a ? a : x > b ? b : x);
const mix = (a, b, t) => a + (b - a) * t;
const sstep = (a, b, x) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); };
const mod = (a, n) => ((a % n) + n) % n;
const fract = (x) => x - Math.floor(x);
const cnt = (k, s) => Math.max(1, Math.round(k * s));
const even = (n) => (n > 1 && n % 2 ? n + 1 : n);

export const util = { clamp, mix, sstep, mod, fract, cnt, even };

export function hash(ix, iy, s) {
  let h = Math.imul(ix | 0, 374761393) ^ Math.imul(iy | 0, 668265263) ^ Math.imul(s | 0, 1013904223);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = Math.imul(h ^ (h >>> 15), 2246822519);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

// Value noise on an integer lattice that repeats every (px, py) cells, so every texture tiles.
function vnoise(x, y, px, py, s) {
  const x0 = Math.floor(x), y0 = Math.floor(y);
  let fx = x - x0, fy = y - y0;
  fx = fx * fx * (3 - 2 * fx); fy = fy * fy * (3 - 2 * fy);
  const xa = mod(x0, px), xb = mod(x0 + 1, px), ya = mod(y0, py), yb = mod(y0 + 1, py);
  const a = hash(xa, ya, s), b = hash(xb, ya, s), c = hash(xa, yb, s), d = hash(xb, yb, s);
  return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy;
}

export function fbm(u, v, fx, fy, oct, s, gain = 0.5) {
  fx = Math.max(1, Math.round(fx)); fy = Math.max(1, Math.round(fy));
  let sum = 0, amp = 1, norm = 0;
  for (let o = 0; o < oct; o++) {
    sum += amp * vnoise(u * fx, v * fy, fx, fy, s + o * 17);
    norm += amp; amp *= gain; fx *= 2; fy *= 2;
  }
  return sum / norm;
}

// Periodic cellular noise. Fills W with f1, f2 (cell units) and id (0..1 per cell).
export function worley(u, v, nx, ny, s, jitter, W) {
  const x = u * nx, y = v * ny, ix = Math.floor(x), iy = Math.floor(y);
  let f1 = 9, f2 = 9, id = 0;
  for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
    const cx = ix + i, cy = iy + j, hx = mod(cx, nx), hy = mod(cy, ny);
    const dx = cx + 0.5 + (hash(hx, hy, s) - 0.5) * jitter - x;
    const dy = cy + 0.5 + (hash(hx, hy, s + 101) - 0.5) * jitter - y;
    const d = Math.sqrt(dx * dx + dy * dy);
    if (d < f1) { f2 = f1; f1 = d; id = hash(hx, hy, s + 202); } else if (d < f2) f2 = d;
  }
  W.f1 = f1; W.f2 = f2; W.id = id;
  return W;
}

// ---------------------------------------------------------------------------------------------
// Materials. make(c) returns (u, v, o) that writes o.h (height, drives the bevel light),
// o.t (tone, position on the colour ramp), o.m (0 = ramp A, 1 = ramp B) and o.a (alpha).
// c: seed, sx/sy (feature-count multipliers incl. aspect), ax/ay, vary, gap.
// A / B are the mid colours of the two ramps as [hue deg, saturation, value].
// ---------------------------------------------------------------------------------------------
function brickLike(rows0, cols0, rough) {
  return (c) => {
    const rows = even(cnt(rows0, c.sy)), cols = cnt(cols0, c.sx), s = c.seed;
    const k = (c.ax * rows) / (c.ay * cols), gap = 0.07 * c.gap;
    return (u, v, o) => {
      const ry = v * rows, r = Math.floor(ry), by = ry - r;
      const cx = u * cols + (r % 2) * 0.5, q = Math.floor(cx), bx = cx - q;
      const d = Math.min(Math.min(bx, 1 - bx) * k, Math.min(by, 1 - by));
      const mask = sstep(gap, gap + 0.1, d), id = hash(mod(q, cols), mod(r, rows), s + 5);
      const nz = fbm(u, v, 6 * c.ax, 6 * c.ay, 3, s + 9);
      o.h = mask * (1 - rough + rough * nz);
      o.t = 0.5 + (id - 0.5) * 0.5 * c.vary + (nz - 0.5) * (0.25 + rough * 0.4);
      o.m = 1 - mask;
    };
  };
}

export const MATERIALS = {
  brick: { label: 'Brick', A: [12, 0.62, 0.6], B: [35, 0.14, 0.62], make: brickLike(4, 2, 0.25) },
  blocks: { label: 'Stone blocks', A: [40, 0.1, 0.62], B: [30, 0.12, 0.35], make: brickLike(2, 1, 0.6) },
  cobble: {
    label: 'Cobblestone', A: [35, 0.12, 0.62], B: [30, 0.18, 0.3],
    make(c) {
      const nx = cnt(3, c.sx), ny = cnt(3, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        worley(u, v, nx, ny, s, 0.9, W);
        const e = W.f2 - W.f1, r = clamp(e / 0.55), dome = 1 - (1 - r) * (1 - r);
        const nz = fbm(u, v, 8 * c.ax, 8 * c.ay, 3, s + 3);
        o.h = dome * 0.85 + nz * 0.15;
        o.t = 0.42 + (W.id - 0.5) * 0.45 * c.vary + dome * 0.18 + (nz - 0.5) * 0.3;
        o.m = 1 - sstep(0.04 * c.gap, 0.04 * c.gap + 0.1, e);
      };
    },
  },
  flagstone: {
    label: 'Flagstone', A: [28, 0.2, 0.66], B: [25, 0.2, 0.32],
    make(c) {
      const nx = cnt(2.5, c.sx), ny = cnt(2.5, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        const w = fbm(u, v, 4 * c.ax, 4 * c.ay, 2, s + 1) - 0.5;
        worley(u + w * 0.06, v + w * 0.06, nx, ny, s, 1, W);
        const flat = sstep(0.03 * c.gap, 0.03 * c.gap + 0.07, W.f2 - W.f1);
        const nz = fbm(u, v, 8 * c.ax, 8 * c.ay, 3, s + 3);
        o.h = flat * (0.8 + 0.2 * nz);
        o.t = 0.5 + (W.id - 0.5) * 0.5 * c.vary + (nz - 0.5) * 0.3;
        o.m = 1 - flat;
      };
    },
  },
  rock: {
    label: 'Rock / cliff', A: [30, 0.22, 0.52], B: [95, 0.4, 0.4],
    make(c) {
      const fx = cnt(3, c.sx), fy = cnt(3, c.sy), s = c.seed;
      return (u, v, o) => {
        const w = fbm(u, v, fx, fy, 2, s + 1) - 0.5;
        const a = fbm(u + w * 0.3, v + w * 0.3, fx, fy, 4, s);
        const r = 1 - Math.abs(2 * a - 1), b = fbm(u, v, fx * 2, fy * 2, 3, s + 7);
        o.h = r * 0.7 + b * 0.3;
        o.t = 0.22 + o.h * 0.55 + (b - 0.5) * 0.2;
        o.m = sstep(0.62, 0.74, fbm(u, v, fx, fy, 2, s + 13)) * c.vary * 0.6;
      };
    },
  },
  bark: {
    label: 'Bark', A: [28, 0.5, 0.42], B: [28, 0.5, 0.2],
    make(c) {
      const fx = cnt(5, c.sx), fy = cnt(1, c.sy), s = c.seed;
      return (u, v, o) => {
        const w = fbm(u, v, 2 * c.ax, 3 * c.ay, 2, s + 1) - 0.5;
        const a = fbm(u + w * 0.12, v, fx, fy, 4, s);
        let r = 1 - Math.abs(2 * a - 1); r *= r;
        const f = fbm(u, v, 8 * c.ax, 3 * c.ay, 2, s + 5);
        o.h = r; o.t = 0.28 + r * 0.5 + (f - 0.5) * 0.25; o.m = sstep(0.25, 0.1, r) * 0.7;
      };
    },
  },
  dirt: {
    label: 'Dirt', A: [26, 0.55, 0.45], B: [32, 0.25, 0.6],
    make(c) {
      const f = cnt(3, c.sx), g = cnt(3, c.sy), nx = cnt(5, c.sx), ny = cnt(5, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        const a = fbm(u, v, f, g, 4, s);
        worley(u, v, nx, ny, s + 3, 1, W);
        const p = W.id > 0.55 ? clamp(1 - W.f1 / 0.24) : 0;
        o.h = a * 0.6 + p * 0.5;
        o.t = 0.4 + (a - 0.5) * 0.6 + p * 0.22;
        o.m = sstep(0.1, 0.4, p) * c.vary;
      };
    },
  },
  grass: {
    label: 'Grass', A: [105, 0.7, 0.5], B: [70, 0.7, 0.6],
    make(c) {
      const f = cnt(3, c.sx), g = cnt(3, c.sy), s = c.seed;
      return (u, v, o) => {
        const a = fbm(u, v, f, g, 3, s), bl = fbm(u, v, cnt(12, c.sx), cnt(4, c.sy), 2, s + 2);
        o.h = bl * 0.6 + a * 0.4;
        o.t = 0.5 + (a - 0.5) * 0.55 + (bl - 0.5) * 0.4;
        o.m = sstep(0.56, 0.68, fbm(u, v, cnt(2, c.sx), cnt(2, c.sy), 3, s + 31)) * c.vary;
      };
    },
  },
  sand: {
    label: 'Sand', A: [42, 0.42, 0.82], B: [36, 0.5, 0.6],
    make(c) {
      const k = cnt(5, c.sy), s = c.seed;
      return (u, v, o) => {
        const w = fbm(u, v, 2 * c.ax, 2 * c.ay, 3, s);
        const rip = 0.5 + 0.5 * Math.sin(TAU * (v * k + (w - 0.5) * 1.5));
        o.h = rip * 0.6 + w * 0.4; o.t = 0.5 + (rip - 0.5) * 0.22 + (w - 0.5) * 0.35; o.m = 0;
      };
    },
  },
  snow: {
    label: 'Snow', A: [215, 0.1, 0.95], B: [215, 0.3, 0.7], lum: 1.75, contrast: 0.45,
    make(c) {
      const f = cnt(2, c.sx), g = cnt(2, c.sy), s = c.seed;
      return (u, v, o) => {
        const a = fbm(u, v, f, g, 4, s);
        o.h = a; o.t = 0.6 + (a - 0.5) * 0.6; o.m = sstep(0.5, 0.2, a) * 0.3 * c.vary;
      };
    },
  },
  planks: {
    label: 'Wood planks', A: [28, 0.65, 0.55], B: [20, 0.6, 0.16],
    make(c) {
      const np = cnt(4, c.sy), nj = cnt(1, c.sx), s = c.seed;
      return (u, v, o) => {
        const py = v * np, r = Math.floor(py), fy = py - r, rr = mod(r, np);
        const id = hash(rr, 7, s), sh = hash(rr, 3, s);
        const g = fbm(u + sh, v, 2 * c.sx, 20 * c.sy, 3, s + 1);
        const jx = fract(u * nj + sh), jd = Math.min(jx, 1 - jx) * (c.ax / nj) * (np / c.ay);
        const gm = sstep(0.05 * c.gap, 0.05 * c.gap + 0.1, Math.min(fy, 1 - fy)) * sstep(0.03 * c.gap, 0.03 * c.gap + 0.08, jd);
        o.h = gm * (0.8 + 0.2 * g);
        o.t = 0.5 + (id - 0.5) * 0.4 * c.vary + (g - 0.5) * 0.5;
        o.m = 1 - gm;
      };
    },
  },
  woodgrain: {
    label: 'Wood grain', A: [30, 0.7, 0.68], B: [22, 0.75, 0.4],
    make(c) {
      const k = cnt(3, c.sy), s = c.seed;
      return (u, v, o) => {
        const w = fbm(u, v, 2 * c.ax, 2 * c.ay, 3, s);
        const ring = Math.pow(0.5 + 0.5 * Math.sin(TAU * (v * k + (w - 0.5) * 2.2)), 0.6);
        const f = fbm(u, v, 2 * c.sx, 20 * c.sy, 2, s + 4);
        o.h = ring; o.t = 0.36 + ring * 0.32 + (f - 0.5) * 0.25; o.m = sstep(0.35, 0.05, ring) * 0.5;
      };
    },
  },
  metal: {
    label: 'Metal plate', A: [215, 0.08, 0.62], B: [18, 0.7, 0.42],
    make(c) {
      const nx = cnt(2, c.sx), ny = cnt(2, c.sy), s = c.seed;
      return (u, v, o) => {
        const x = u * nx, y = v * ny, ix = Math.floor(x), iy = Math.floor(y), bx = x - ix, by = y - iy;
        const ex = Math.min(bx, 1 - bx) * (c.ax / nx) * Math.max(nx, ny), ey = Math.min(by, 1 - by) * (c.ay / ny) * Math.max(nx, ny);
        const seam = sstep(0.02 * c.gap, 0.02 * c.gap + 0.05, Math.min(ex, ey));
        const rx = Math.min(bx, 1 - bx) - 0.13, ry = Math.min(by, 1 - by) - 0.13;
        const rv = clamp(1 - Math.sqrt(rx * rx + ry * ry) / 0.07);
        const br = fbm(u, v, 2 * c.ax, 20 * c.ay, 3, s + 1), bl = fbm(u, v, 3 * c.ax, 3 * c.ay, 3, s + 4);
        o.h = seam * 0.55 + rv * 0.45 + br * 0.08;
        o.t = 0.5 + (br - 0.5) * 0.3 + (bl - 0.5) * 0.35 + (hash(mod(ix, nx), mod(iy, ny), s) - 0.5) * 0.25 * c.vary + rv * 0.15;
        o.m = sstep(0.6, 0.72, bl) * c.vary;
      };
    },
  },
  tiles: {
    label: 'Tiles / checker', A: [40, 0.08, 0.85], B: [220, 0.25, 0.3],
    make(c) {
      const nx = even(cnt(2, c.sx)), ny = even(cnt(2, c.sy)), s = c.seed;
      return (u, v, o) => {
        const x = u * nx, y = v * ny, ix = Math.floor(x), iy = Math.floor(y), bx = x - ix, by = y - iy;
        const d = Math.min(Math.min(bx, 1 - bx), Math.min(by, 1 - by));
        const nz = fbm(u, v, 4 * c.ax, 4 * c.ay, 3, s);
        o.h = sstep(0.02 * c.gap, 0.02 * c.gap + 0.08, d);
        o.t = 0.5 + (nz - 0.5) * 0.3 + (hash(mod(ix, nx), mod(iy, ny), s) - 0.5) * 0.15;
        o.m = (ix + iy) & 1 ? c.vary : 0;
      };
    },
  },
  lava: {
    label: 'Lava', bevel: 0.25, ramp: [[0, 0, 0.9, 0.1], [0.35, 4, 0.95, 0.55], [0.7, 24, 0.95, 0.98], [1, 54, 0.75, 1]],
    A: [15, 0.95, 0.8], B: [15, 0.95, 0.8],
    make(c) {
      const nx = cnt(3, c.sx), ny = cnt(3, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        const w = fbm(u, v, 3 * c.ax, 3 * c.ay, 3, s + 1);
        worley(u + (w - 0.5) * 0.1, v + (w - 0.5) * 0.1, nx, ny, s, 1, W);
        const crack = 1 - sstep(0, 0.38, W.f2 - W.f1);
        o.h = 1 - crack; o.t = 0.12 + crack * 0.8 + (w - 0.5) * 0.35 + (W.id - 0.5) * 0.15 * c.vary; o.m = 0;
      };
    },
  },
  water: {
    label: 'Water', bevel: 0.1, A: [205, 0.75, 0.75], B: [205, 0.75, 0.75],
    make(c) {
      const nx = cnt(3, c.sx), ny = cnt(3, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        const w = fbm(u, v, 2 * c.ax, 2 * c.ay, 3, s + 1) - 0.5;
        worley(u + w * 0.15, v + w * 0.15, nx, ny, s, 1, W);
        let line = 1 - sstep(0, 0.14, W.f2 - W.f1);
        worley(u - w * 0.2, v + w * 0.1, nx * 2, ny * 2, s + 50, 1, W);
        line = Math.max(line, 0.5 * (1 - sstep(0, 0.12, W.f2 - W.f1)));
        o.h = 0.5; o.t = 0.36 + line * 0.6 + w * 0.3; o.m = 0;
      };
    },
  },
  shingles: {
    label: 'Roof shingles', A: [14, 0.7, 0.5], B: [14, 0.7, 0.2],
    make(c) {
      const ny = even(cnt(4, c.sy)), nx = cnt(4, c.sx), s = c.seed;
      return (u, v, o) => {
        const y = v * ny, r = Math.floor(y), by = y - r;
        const x = u * nx + (r % 2) * 0.5, q = Math.floor(x), bx = x - q, cx = 2 * bx - 1;
        const arc = 0.55 + 0.45 * Math.sqrt(Math.max(0, 1 - cx * cx));
        const inside = by < arc, id = hash(mod(q, nx), mod(r, ny), s);
        const nz = fbm(u, v, 6 * c.ax, 6 * c.ay, 2, s + 2);
        o.h = inside ? 0.35 + 0.65 * (by / arc) : 0.1;
        o.t = (inside ? 0.38 + 0.3 * (by / arc) + (id - 0.5) * 0.35 * c.vary : 0.2) + (nz - 0.5) * 0.25;
        o.m = inside ? 0 : 0.8;
      };
    },
  },
  crate: {
    label: 'Crate (one face)', A: [28, 0.68, 0.55], B: [20, 0.6, 0.16], tile: false,
    make(c) {
      const s = c.seed;
      return (u, v, o) => {
        const d = Math.min(Math.min(u, 1 - u), Math.min(v, 1 - v));
        const frame = d < 0.14, brace = !frame && Math.abs(u - v) < 0.085;
        const px = u * 4, pf = px - Math.floor(px);
        const g = frame ? ((u < 0.14 || u > 0.86) ? fbm(u, v, 12, 2, 3, s + 1) : fbm(u, v, 2, 12, 3, s + 1))
          : brace ? fbm(u - v + 1, u + v, 12, 2, 3, s + 2) : fbm(u, v, 14, 2, 3, s + 3 + Math.floor(px));
        let h = frame ? 1 : brace ? 0.8 : 0.5 * sstep(0.02, 0.1, Math.min(pf, 1 - pf));
        const e = frame ? Math.min(d, 0.14 - d) : brace ? 0.085 - Math.abs(u - v) : 1;
        const line = sstep(0.0, 0.02 * c.gap, e);
        const nx = Math.min(u, 1 - u) - 0.07, nyy = Math.min(v, 1 - v) - 0.07, nail = clamp(1 - Math.sqrt(nx * nx + nyy * nyy) / 0.03);
        o.h = h * line + nail * 0.3;
        o.t = (frame ? 0.58 : brace ? 0.52 : 0.4) + (g - 0.5) * 0.5 - nail * 0.35;
        o.m = (1 - line) * 0.9;
      };
    },
  },
  leaves: {
    label: 'Leaves (cutout)', A: [115, 0.75, 0.48], B: [80, 0.75, 0.62], cutout: true,
    make(c) {
      const nx = cnt(4, c.sx), ny = cnt(4, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        worley(u, v, nx, ny, s, 1, W);
        const r = clamp(1 - W.f1 / 0.5), nz = fbm(u, v, 6 * c.ax, 6 * c.ay, 2, s + 4);
        o.h = r; o.t = 0.25 + r * 0.5 + (W.id - 0.5) * 0.3 * c.vary + (nz - 0.5) * 0.2;
        o.m = sstep(0.7, 0.9, W.id) * c.vary;
        o.a = c.cutout ? sstep(0.14, 0.2, r) : 1;
      };
    },
  },
  ice: {
    label: 'Ice', bevel: 0.3, A: [200, 0.3, 0.9], B: [200, 0.05, 1], lum: 1.6, contrast: 0.5,
    make(c) {
      const nx = cnt(2, c.sx), ny = cnt(2, c.sy), s = c.seed, W = {};
      return (u, v, o) => {
        const a = fbm(u, v, 2 * c.ax, 2 * c.ay, 4, s);
        worley(u + (a - 0.5) * 0.2, v, nx, ny, s + 2, 1, W);
        const crack = 1 - sstep(0, 0.05, W.f2 - W.f1);
        o.h = a * 0.4 + crack * 0.3; o.t = 0.45 + (a - 0.5) * 0.6; o.m = crack * 0.8;
      };
    },
  },
};


// ---------------------------------------------------------------------------------------------
// Overlays: a second layer on top of any material (about 8% of the games' textures are a base material
// plus growth, a grass or snow cap, or dirt). make(c) returns (u, v, q) writing q.k (coverage), q.t (tone),
// q.h (height) and q.s (shadow cast on the base). q.base is the base height. D is the overlay colour.
// ---------------------------------------------------------------------------------------------
function capEdge(c, lobes, jag) {
  const s = c.seed + 400;
  return (u) => c.amount * 0.5 + 0.12 * (fbm(u, 0.5, lobes * c.ax, 1, 2, s) - 0.5) + jag * Math.abs(fract(u * 10 * c.ax + hash(Math.floor(u * 10 * c.ax), 3, s)) - 0.5);
}
export const OVERLAYS = {
  none: { label: 'None' },
  moss: { label: 'Moss patches', D: [100, 0.7, 0.5], make(c) {
    const s = c.seed + 300;
    return (u, v, q) => {
      const a = fbm(u, v, 3 * c.ax, 3 * c.ay, 4, s) + (0.6 - q.base) * 0.25, th = 0.85 - c.amount * 0.55;
      q.k = sstep(th, th + 0.08, a); q.t = 0.3 + 0.5 * fbm(u, v, 10 * c.ax, 10 * c.ay, 2, s + 1); q.h = q.base * 0.5 + 0.35 + q.t * 0.3;
    };
  } },
  vines: { label: 'Hanging vines', D: [110, 0.75, 0.42], tileV: false, make(c) {
    const s = c.seed + 310, n = cnt(5, c.sx), W = {};
    return (u, v, q) => {
      const x = u * n, i = Math.floor(x), hi = mod(i, n), len = (0.3 + hash(hi, 1, s)) * c.amount * 1.4;
      const cx = 0.5 + 0.28 * Math.sin(TAU * (v * 1.5 + hash(hi, 2, s))), d = Math.abs(x - i - cx);
      worley(u, v, 7 * c.ax, 7 * c.ay, s, 1, W);
      const on = v < len && (d < 0.07 || (d < 0.3 && W.f1 < 0.33 && W.id > 0.35));
      q.k = on ? 1 : 0; q.t = d < 0.07 ? 0.3 : 0.4 + W.id * 0.4 - W.f1 * 0.5; q.h = 0.9 - W.f1;
      q.s = !on && v < len + 0.05 && d < 0.4 ? 0.12 : 0;
    };
  } },
  grasstop: { label: 'Grass cap on top', D: [105, 0.75, 0.52], tileV: false, make(c) {
    const edge = capEdge(c, 4, 0.1), s = c.seed + 320;
    return (u, v, q) => {
      const e = edge(u);
      q.k = v < e ? 1 : 0; q.t = 0.35 + 0.4 * (1 - v / Math.max(e, 0.01)) + (fbm(u, v, 14 * c.ax, 4 * c.ay, 2, s) - 0.5) * 0.4; q.h = 0.8;
      q.s = v >= e ? 0.3 * (1 - sstep(e, e + 0.1, v)) : 0;
    };
  } },
  snowtop: { label: 'Snow cap on top', D: [215, 0.1, 0.97], lum: 1.8, tileV: false, make(c) {
    const edge = capEdge(c, 3, 0), s = c.seed + 330;
    return (u, v, q) => {
      const e = edge(u) + 0.05 * Math.sin(TAU * u * 3 * c.ax);
      q.k = v < e ? 1 : 0; q.t = 0.78 - 0.3 * sstep(e - 0.1, e, v) + (fbm(u, v, 4 * c.ax, 4 * c.ay, 2, s) - 0.5) * 0.15; q.h = 0.9;
      q.s = v >= e ? 0.22 * (1 - sstep(e, e + 0.08, v)) : 0;
    };
  } },
  grime: { label: 'Grime and streaks', D: [28, 0.45, 0.22], tileV: false, make(c) {
    const s = c.seed + 340;
    return (u, v, q) => {
      const st = fbm(u, v, 10 * c.ax, 1, 3, s), low = fbm(u, v, 3 * c.ax, 3 * c.ay, 3, s + 1);
      q.k = clamp(c.amount * 2.4 * (sstep(0.35, 1, v) * (0.4 + low) + sstep(0.55, 0.8, st) * (1 - v) * 0.7)); q.t = 0.4; q.h = q.base;
    };
  } },
  cracks: { label: 'Cracks', D: [25, 0.3, 0.12], make(c) {
    const s = c.seed + 350, W = {};
    return (u, v, q) => {
      const w = fbm(u, v, 4 * c.ax, 4 * c.ay, 2, s) - 0.5;
      worley(u + w * 0.12, v + w * 0.12, 2 * c.ax, 2 * c.ay, s, 1, W);
      const mask = sstep(0.75 - c.amount * 0.6, 0.85 - c.amount * 0.6, fbm(u, v, 2 * c.ax, 2 * c.ay, 2, s + 5) + 0.25);
      q.k = (1 - sstep(0.012, 0.035, W.f2 - W.f1)) * mask; q.t = 0.2; q.h = q.base * 0.3;
    };
  } },
};

// ---------------------------------------------------------------------------------------------
// Styles: measured medians of world (tiling) textures per game. lum = mean luminance,
// contrast drives the p5..p95 luminance range, grain = pixel-level noise, see ANALYSIS.md.
// ---------------------------------------------------------------------------------------------
export const STYLES = {
  sm64: { label: 'Mario 64 (32x32, 16-bit colour, bold bevels)', w: 32, h: 32, format: 'rgba16', lum: 0.46, contrast: 0.58, sat: 1.12, bevel: 1.3, grain: 0.035, speckle: 0, hueShift: 12, dither: 0, wrap: 'repeat', filter: 'n64', shade: 0.35 },
  mk64: { label: 'Mario Kart 64 (32x32, flat and speckled)', w: 32, h: 32, format: 'rgba16', lum: 0.5, contrast: 0.33, sat: 1.1, bevel: 0.45, grain: 0.012, speckle: 0.07, hueShift: 6, dither: 0, wrap: 'repeat', filter: 'n64', shade: 0.5 },
  bk: { label: 'Banjo-Kazooie (64x64, 16 colours, dark and saturated)', w: 64, h: 64, format: 'ci4', lum: 0.33, contrast: 0.7, sat: 1.65, bevel: 1.1, grain: 0.085, speckle: 0, hueShift: 22, dither: 0.5, wrap: 'repeat', filter: 'n64', shade: 0.85 },
  oot: { label: 'Ocarina of Time (32x32, muted, mirrored)', w: 32, h: 32, format: 'ci8', lum: 0.38, contrast: 0.5, sat: 1.05, bevel: 0.8, grain: 0.055, speckle: 0, hueShift: 10, dither: 0, wrap: 'mirror', filter: 'n64', shade: 0.7 },
};

export const FORMATS = {
  rgba16: '16-bit colour (5 bits per channel, 1-bit alpha)',
  ci4: '16-colour palette',
  ci8: '256-colour palette',
  i4: '16 greys, tinted by the material colour',
  i8: '256 greys, tinted by the material colour',
  rgba32: '32-bit colour (rare on the N64)',
};

export const DEFAULTS = { scale: 1, vary: 1, gap: 1, bright: 1, hue: 0, rot: false, cutout: true, colorA: null, colorB: null, colorC: null, overlay: 'none', overlayAmount: 0.5, colorD: null };

export function resolve(opts = {}) {
  const st = STYLES[opts.style || 'sm64'], mat = MATERIALS[opts.material || 'brick'];
  const p = { style: 'sm64', material: 'brick', seed: 1, ...DEFAULTS, ...st };
  if (mat.bevel != null) p.bevel = st.bevel * mat.bevel;
  if (mat.contrast != null) p.contrast = st.contrast * mat.contrast;
  if (mat.grain != null) p.grain = st.grain * mat.grain;
  if (mat.speckle != null) p.speckle = st.speckle + mat.speckle;
  for (const k in opts) if (opts[k] !== undefined && k !== 'label') p[k] = opts[k];
  delete p.label;
  return p;
}

function hsv2rgb(h, s, v) {
  h = mod(h, 360) / 60;
  const i = Math.floor(h), f = h - i, p = v * (1 - s), q = v * (1 - s * f), t = v * (1 - s * (1 - f));
  return [[v, t, p], [q, v, p], [p, v, t], [p, q, v], [t, p, v], [v, p, q]][i % 6];
}
export function rgb2hsv(r, g, b) {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
  let h = 0;
  if (d > 0) h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [mod(h * 60, 360), mx ? d / mx : 0, mx];
}
const toward = (h, target, amt) => { const d = mod(target - h + 180, 360) - 180; return h + Math.sign(d) * Math.min(Math.abs(d), amt); };

// One colour ramp, dark to light. N64 textures are one ramp each (97% of colour variance on one axis):
// shadows drift toward blue/purple and gain saturation, highlights drift toward yellow and lose it.
function makeRamp(hsv, p, stops) {
  const N = 64, lut = new Float32Array(N * 3);
  let pts;
  if (stops) pts = stops.map(([t, h, s, v]) => [t, hsv2rgb(h + p.hue, clamp(s * Math.min(p.sat, 1.1)), clamp(v * p.bright))]);
  else {
    const h = hsv[0] + p.hue, S = clamp(hsv[1] * p.sat), V = clamp(hsv[2] * (p.lum / 0.54) * p.bright, 0, 1), c = p.contrast;
    pts = [
      [0, hsv2rgb(toward(h, 240, p.hueShift), clamp(S * 1.2), V * (1 - c * 0.85))],
      [0.5, hsv2rgb(h, S, V)],
      [1, hsv2rgb(toward(h, 60, p.hueShift), S * (1 - 0.45 * c), clamp(V + (1 - V) * c * 0.9 + V * c * 0.25))],
    ];
  }
  for (let i = 0; i < N; i++) {
    const t = i / (N - 1);
    let k = 0; while (k < pts.length - 2 && t > pts[k + 1][0]) k++;
    const a = pts[k], b = pts[k + 1], f = clamp((t - a[0]) / (b[0] - a[0]));
    for (let j = 0; j < 3; j++) lut[i * 3 + j] = mix(a[1][j], b[1][j], f);
  }
  return lut;
}

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((v) => (v + 0.5) / 16 - 0.5);
const to5 = (x) => clamp(Math.round(x * 31), 0, 31);
const from5 = (v) => (v << 3) | (v >> 2);

function medianCut(px, n) {
  let boxes = [px];
  const range = (b) => { let best = 0, ax = 0; for (let k = 0; k < 3; k++) { let lo = 99, hi = -1; for (const q of b) { if (q[k] < lo) lo = q[k]; if (q[k] > hi) hi = q[k]; } if (hi - lo > best) { best = hi - lo; ax = k; } } return [best, ax]; };
  while (boxes.length < n) {
    let bi = -1, bs = 0, bax = 0;
    boxes.forEach((b, i) => { const [r, ax] = range(b); const sc = r * Math.sqrt(b.length); if (r > 0 && sc > bs) { bs = sc; bi = i; bax = ax; } });
    if (bi < 0) break;
    const b = boxes[bi].sort((x, y) => x[bax] - y[bax]);
    let m = b.length >> 1;
    while (m > 1 && b[m][bax] === b[m - 1][bax]) m--;
    if (b[m][bax] === b[0][bax]) { m = b.length >> 1; while (m < b.length - 1 && b[m][bax] === b[0][bax]) m++; }
    boxes.splice(bi, 1, b.slice(0, m), b.slice(m));
  }
  return boxes.map((b) => [0, 1, 2].map((k) => Math.round(b.reduce((s, q) => s + q[k], 0) / b.length)));
}

/** Generate one texture. Returns { width, height, data: Uint8ClampedArray (RGBA), meta }. */
export function generate(opts = {}) {
  const p = resolve(opts), mat = MATERIALS[p.material];
  const W = p.w, H = p.h, SS = 4, w = W * SS, h = H * SS, mn = Math.min(W, H);
  let ax = W / mn, ay = H / mn;
  if (p.rot) [ax, ay] = [ay, ax];
  const c = { seed: (p.seed * 7919) | 0, scale: p.scale, ax, ay, sx: p.scale * ax, sy: p.scale * ay, vary: p.vary, gap: p.gap, cutout: p.cutout, lid: p.lid || 0, kind: p.kind };
  const f = mat.make(c), o = { h: 0, t: 0, m: 0, a: 1, k: 0 };
  const ovd = OVERLAYS[p.overlay], ov = ovd && ovd.make && p.overlayAmount > 0 ? ovd.make({ ...c, amount: p.overlayAmount }) : null, q = { k: 0, t: 0.5, h: 0, s: 0 };
  const hh = new Float32Array(w * h), tt = new Float32Array(w * h), mm = new Float32Array(w * h), aa = new Float32Array(w * h), kk = new Float32Array(w * h);
  const ok = ov ? new Float32Array(w * h) : null, ot = ov ? new Float32Array(w * h) : null;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const u = (x + 0.5) / w, v = (y + 0.5) / h; o.a = 1; o.k = 0;
    if (p.rot) f(v, u, o); else f(u, v, o);
    const i = y * w + x; hh[i] = o.h; tt[i] = o.t; mm[i] = o.m; aa[i] = o.a; kk[i] = o.k;
    if (ov) { q.k = 0; q.s = 0; q.base = o.h; ov(u, v, q); ok[i] = q.k; ot[i] = q.t; hh[i] = mix(o.h, q.h, q.k); tt[i] -= q.s; }
  }
  const A = p.colorA ? rgb2hsv(...p.colorA) : mat.A, B = p.colorB ? rgb2hsv(...p.colorB) : mat.B;
  const custom = !!p.colorA;
  const pa = custom ? { ...p, lum: 0.54 } : { ...p, lum: p.lum * (mat.lum || 1) > 0.9 ? 0.9 : p.lum * (mat.lum || 1) };
  const ra = makeRamp(A, pa, custom ? null : mat.ramp), rb = makeRamp(B, p.colorB ? { ...p, lum: 0.54 } : pa, null);
  const rc = makeRamp(p.colorC ? rgb2hsv(...p.colorC) : mat.C || [0, 0, 0.5], p.colorC ? { ...p, lum: 0.54 } : pa, null);
  const rd = ov ? makeRamp(p.colorD ? rgb2hsv(...p.colorD) : ovd.D, p.colorD ? { ...p, lum: 0.54 } : { ...p, lum: Math.min(0.9, p.lum * (ovd.lum || 1)) }, null) : null;
  // shade at work resolution (light from the top-left, the N64 convention), then box-filter down
  const out = new Float32Array(W * H * 4), gx = new Float32Array(W * H), gy = new Float32Array(W * H), d = SS;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = y * w + x;
    const e = hh[mod(y + d, h) * w + mod(x + d, w)] - hh[mod(y - d, h) * w + mod(x - d, w)];
    const tone = clamp(tt[i] + (p.flat ? 0 : e * 0.5 * p.bevel + (hh[i] - 0.6) * 0.22 * p.bevel)); // flat: no painted light, for use with the normal map
    const k = Math.min(63, Math.round(tone * 63)) * 3, m = clamp(mm[i]);
    const j = ((y / SS | 0) * W + (x / SS | 0)) * 4;
    let r = mix(ra[k], rb[k], m), g = mix(ra[k + 1], rb[k + 1], m), b = mix(ra[k + 2], rb[k + 2], m);
    const kc = kk[i];
    if (kc > 0) { r = mix(r, rc[k], kc); g = mix(g, rc[k + 1], kc); b = mix(b, rc[k + 2], kc); }
    if (ov && ok[i] > 0) {
      const k2 = Math.min(63, Math.round(clamp(ot[i] + (p.flat ? 0 : e * 0.5 * p.bevel)) * 63)) * 3, ko = ok[i];
      r = mix(r, rd[k2], ko); g = mix(g, rd[k2 + 1], ko); b = mix(b, rd[k2 + 2], ko);
    }
    out[j] += r; out[j + 1] += g; out[j + 2] += b; out[j + 3] += aa[i];
    // slope for the normal map, measured at the fine resolution and averaged: smoother than differencing finished texels
    gx[j >> 2] += hh[y * w + mod(x + d, w)] - hh[y * w + mod(x - d, w)]; gy[j >> 2] += hh[mod(y + d, h) * w + x] - hh[mod(y - d, h) * w + x];
  }
  const n = SS * SS, data = new Uint8ClampedArray(W * H * 4), hasAlpha = !!(mat.cutout && p.cutout);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const j = (y * W + x) * 4;
    let g = 1 + (hash(x, y, c.seed + 77) - 0.5) * 2 * p.grain * 2.2;
    const sp = hash(x, y, c.seed + 78);
    if (sp < p.speckle) g *= sp < p.speckle / 2 ? 0.8 : 1.22;
    for (let k = 0; k < 3; k++) out[j + k] = clamp((out[j + k] / n) * g);
    out[j + 3] = hasAlpha ? (out[j + 3] / n > 0.5 ? 1 : 0) : 1;
  }
  // ---- quantise to the N64 pixel format
  const fmt = p.format, meta = { ...p, format: fmt, tile: mat.tile !== false, tileV: mat.tile !== false && mat.tileV !== false && !(ov && ovd.tileV === false), alpha: hasAlpha, tint: [1, 1, 1] };
  const dth = (x, y) => BAYER[(y & 3) * 4 + (x & 3)] * p.dither;
  if (fmt === 'rgba32') {
    for (let i = 0; i < W * H * 4; i++) data[i] = Math.round(out[i] * 255);
  } else if (fmt === 'rgba16') {
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const j = (y * W + x) * 4, dd = dth(x, y) / 31;
      for (let k = 0; k < 3; k++) data[j + k] = from5(to5(out[j + k] + dd));
      data[j + 3] = out[j + 3] * 255;
    }
  } else if (fmt === 'ci4' || fmt === 'ci8') {
    const ncol = (fmt === 'ci4' ? 16 : 256) - (hasAlpha ? 1 : 0), px = [];
    for (let j = 0; j < W * H * 4; j += 4) if (out[j + 3]) px.push([to5(out[j]), to5(out[j + 1]), to5(out[j + 2])]);
    const pal = medianCut(px, ncol);
    meta.colors = pal.length + (hasAlpha ? 1 : 0);
    const amp = fmt === 'ci4' ? 2.2 : 1;
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const j = (y * W + x) * 4, dd = dth(x, y) * amp;
      const r = out[j] * 31 + dd, g = out[j + 1] * 31 + dd, b = out[j + 2] * 31 + dd;
      let best = 0, bd = 1e9;
      for (let q = 0; q < pal.length; q++) { const e = pal[q], dist = 2 * (r - e[0]) ** 2 + 4 * (g - e[1]) ** 2 + (b - e[2]) ** 2; if (dist < bd) { bd = dist; best = q; } }
      for (let k = 0; k < 3; k++) data[j + k] = from5(pal[best][k]);
      data[j + 3] = out[j + 3] * 255;
    }
  } else { // i4 / i8: grey levels, the colour comes from the material (primitive colour x vertex colour)
    const levels = fmt === 'i4' ? 15 : 255;
    let sr = 0, sg = 0, sb = 0, sl = 0, mx = 0;
    const L = new Float32Array(W * H);
    for (let i = 0; i < W * H; i++) { const j = i * 4; L[i] = 0.299 * out[j] + 0.587 * out[j + 1] + 0.114 * out[j + 2]; sr += out[j]; sg += out[j + 1]; sb += out[j + 2]; sl += L[i]; if (L[i] > mx) mx = L[i]; }
    let tint = [sr / sl, sg / sl, sb / sl];
    const tm = Math.max(...tint, 1e-6); tint = tint.map((v) => v / tm); // grey is stored as bright as possible
    const gain = Math.min(tm, 1 / Math.max(mx, 1e-6));
    tint = tint.map((v) => clamp((v * tm) / gain));
    meta.tint = tint;
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const i = y * W + x, q = clamp(Math.round((L[i] * gain + dth(x, y) / levels) * levels), 0, levels);
      data[i * 4] = data[i * 4 + 1] = data[i * 4 + 2] = Math.round((q / levels) * 255); data[i * 4 + 3] = out[i * 4 + 3] * 255;
    }
  }
  // normal map from the same height field (not an N64 feature: for engines with per-pixel lighting). Green = up.
  const normal = new Uint8ClampedArray(W * H * 4), ks = (2.6 * Math.max(0.4, p.bevel)) / n;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const i = y * W + x, dx = gx[i] * ks, dy = gy[i] * ks, l = Math.hypot(dx, dy, 1), j = i * 4;
    normal[j] = (-dx / l * 0.5 + 0.5) * 255; normal[j + 1] = (dy / l * 0.5 + 0.5) * 255; normal[j + 2] = (1 / l * 0.5 + 0.5) * 255; normal[j + 3] = 255;
  }
  meta.anim = mat.anim || {};
  return { width: W, height: H, data, normal, meta };
}

/** Bytes this texture would take in N64 texture memory (the hardware limit is 4096 per tile). */
export function tmemBytes(w, h, fmt, colors = 0) {
  const bpp = { rgba16: 16, rgba32: 32, ci4: 4, ci8: 8, i4: 4, i8: 8 }[fmt];
  return (w * h * bpp) / 8 + (fmt.startsWith('ci') ? (fmt === 'ci4' ? 16 : 256) * 2 : 0);
}
