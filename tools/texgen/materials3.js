// Third material set: what characters, backdrops, sprites and a few remaining world surfaces need.
import { MATERIALS, fbm, worley, hash, util, TAU } from './core.js';

const { clamp, sstep, fract, cnt } = util;
const DIGITS = ['111101101101111', '010110010010111', '111001111100111', '111001111001111', '101101111001001', '111100111001111', '111100111101111', '111001010010010', '111101111101111', '111101111001111']; // 3 x 5 pixel font

const NEW = {
  // ---- characters
  cloth: { label: 'Plain cloth', cat: 'Characters', A: [215, 0.7, 0.62], B: [215, 0.7, 0.3], bevel: 0.15, grain: 0.5,
    make(c) { const s = c.seed; return (u, v, o) => { const a = fbm(u, v, 3 * c.ax, 3 * c.ay, 3, s); o.h = a; o.t = 0.5 + (a - 0.5) * 0.3; o.m = 0; }; } },
  skin: { label: 'Skin', cat: 'Characters', A: [24, 0.3, 1], B: [15, 0.5, 0.5], bevel: 0.1, grain: 0.3, lum: 1.5,
    make(c) { const s = c.seed; return (u, v, o) => { const a = fbm(u, v, 2 * c.ax, 2 * c.ay, 2, s); o.h = 0.5; o.t = 0.52 + (a - 0.5) * 0.14; o.m = 0; }; } },
  fur: { label: 'Fur', cat: 'Characters', A: [28, 0.6, 0.5], B: [35, 0.5, 0.8], bevel: 0.6, grain: 1.4,
    make(c) {
      const s = c.seed, nx = cnt(10, c.sx);
      return (u, v, o) => { const a = fbm(u, v, nx, 3 * c.ay, 2, s), b = fbm(u, v, 3 * c.ax, 3 * c.ay, 2, s + 5); o.h = a; o.t = 0.42 + (a - 0.5) * 0.45 + (b - 0.5) * 0.2; o.m = b > 0.62 ? c.vary * 0.5 : 0; };
    } },
  face: { label: 'Face (eyes and mouth decal)', cat: 'Characters', A: [20, 0.5, 0.12], B: [0, 0, 1], C: [355, 0.75, 0.6], cutout: true, tile: false, bevel: 0, grain: 0.2, lum: 1.3,
    make(c) {
      const s = c.seed, mood = Math.floor(hash(3, 1, s) * 3), wide = 0.85 + hash(3, 2, s) * 0.4, mouth = Math.floor(hash(3, 4, s) * 3);
      return (u, v, o) => {
        const x = Math.abs(u - 0.5), ex = (x - 0.22) / (0.14 * wide), ey = (v - 0.4) / 0.19, e = ex * ex + ey * ey;
        const px = (x - 0.2) / 0.075, py = (v - 0.43) / 0.1, pupil = px * px + py * py < 1, glint = Math.hypot(u - 0.5 > 0 ? u - 0.74 : u - 0.3, v - 0.37) < 0.028;
        const brow = Math.abs(v - (0.15 + (mood === 0 ? 0.3 * (0.36 - x) : mood === 1 ? 0 : -0.25 * (0.36 - x)))) < 0.03 && x > 0.08 && x < 0.38;
        const my = 0.78 + (mouth === 0 ? -1.1 : mouth === 1 ? 0 : 0.9) * (x * x - 0.02), mo = Math.abs(v - my) < (mouth === 1 ? 0.022 : 0.03) && x < 0.19, open = mouth === 0 && v > my && v < my + 0.07 && x < 0.13;
        o.h = 0.5; o.k = 0; o.a = e < 1 || brow || mo || open ? 1 : 0;
        if (open) { o.t = 0.55; o.m = 0; o.k = 1; } else if (brow || mo || (e < 1 && (pupil || e > 0.78)) ) { o.t = 0.25; o.m = glint ? 1 : 0; if (glint) o.t = 0.9; } else { o.t = 0.82; o.m = 1; }
      };
    } },
  // ---- remaining world surfaces
  flesh: { label: 'Flesh / organic wall', cat: 'Nature', A: [352, 0.6, 0.72], B: [330, 0.7, 0.28], bevel: 1.1, grain: 0.8,
    make(c) {
      const s = c.seed, nx = cnt(3, c.sx), ny = cnt(3, c.sy), W = {};
      return (u, v, o) => {
        const w = fbm(u, v, 3 * c.ax, 3 * c.ay, 2, s + 9) - 0.5; worley(u + w * 0.12, v + w * 0.12, nx, ny, s, 1, W);
        const bulge = sstep(0, 0.42, W.f2 - W.f1), vein = Math.abs(fbm(u, v, 5 * c.ax, 5 * c.ay, 3, s + 4) - 0.5) < 0.025 ? 1 : 0;
        o.h = bulge; o.t = 0.25 + 0.42 * bulge + (W.id - 0.5) * 0.14 * c.vary; o.m = Math.max(1 - sstep(0, 0.14, W.f2 - W.f1), vein * 0.7);
      };
    } },
  roadmark: { label: 'Road marking (number, arrow, grid)', cat: 'Ground', A: [220, 0.08, 0.42], B: [50, 0.15, 1], tile: false, bevel: 0.3, grain: 2, speckle: 0.08, contrast: 0.7,
    make(c) {
      const s = c.seed, kind = Math.floor(hash(5, 1, s) * 12), wearS = s + 3; // 0-8: digits 1-9, 9: arrow, 10: start grid, 11: stop bar
      return (u, v, o) => {
        const a = fbm(u, v, 4 * c.ax, 4 * c.ay, 3, s), wear = sstep(0.28, 0.42, fbm(u, v, 6 * c.ax, 6 * c.ay, 2, wearS));
        let on = 0;
        if (kind < 9) { const gx = Math.floor((u - 0.26) / 0.16), gy = Math.floor((v - 0.14) / 0.144); on = gx >= 0 && gx < 3 && gy >= 0 && gy < 5 && DIGITS[kind + 1][gy * 3 + gx] === '1' ? 1 : 0; }
        else if (kind === 9) { const x = Math.abs(u - 0.5); on = (v > 0.45 && v < 0.88 && x < 0.07) || (v > 0.12 && v <= 0.45 && x < (v - 0.12) * 0.75) ? 1 : 0; }
        else if (kind === 10) on = v > 0.3 && v < 0.7 && (Math.floor(u * 8) + Math.floor((v - 0.3) * 10)) % 2 === 0 ? 1 : 0;
        else on = v > 0.42 && v < 0.58 ? 1 : 0;
        o.h = a; o.t = 0.5 + (a - 0.5) * 0.35 + on * 0.25; o.m = on * wear;
      };
    } },
  lantern: { label: 'Lantern / lit paper', cat: 'Fabric and decor', A: [42, 0.75, 1], B: [20, 0.85, 0.55], bevel: 0, grain: 0.3, lum: 1.5,
    make(c) { const n = cnt(4, c.sx); return (u, v, o) => { const rib = Math.abs(fract(u * n) - 0.5) > 0.44 || Math.abs(v - 0.5) > 0.44; o.h = rib ? 1 : 0.4; o.t = rib ? 0.3 : 0.62 - Math.abs(v - 0.5) * 0.3; o.m = rib ? 1 : 0; }; } },
  // ---- backdrops and sprites
  skyline: { label: 'Sky backdrop with hills', cat: 'Liquids and sky', A: [212, 0.62, 0.9], B: [205, 0.05, 1], C: [150, 0.35, 0.5], tileV: false, bevel: 0, grain: 0.3, lum: 1.45,
    make(c) {
      const s = c.seed;
      return (u, v, o) => {
        const cl = fbm(u, v * 0.6, 4 * c.sx, 3, 4, s), cloud = sstep(0.52, 0.66, cl) * sstep(0.95, 0.5, v) * sstep(0.02, 0.2, v);
        const far = 0.74 - 0.2 * fbm(u, 0.3, 5 * c.sx, 1, 3, s + 7), near = 0.9 - 0.16 * fbm(u, 0.7, 8 * c.sx, 1, 3, s + 9);
        o.h = 0.5; o.t = 0.36 + 0.36 * v + cloud * 0.1; o.m = cloud * 0.9 + sstep(0.5, 1, v) * 0.35; o.k = 0;
        if (v > near) { o.k = 1; o.t = 0.3; o.m = 0; } else if (v > far) { o.k = 0.72; o.t = 0.5; o.m = 0.3; }
      };
    } },
  treesprite: { label: 'Tree sprite', cat: 'Cutouts', A: [112, 0.75, 0.48], B: [28, 0.6, 0.4], cutout: true, tile: false, grain: 1.2,
    make(c) {
      const s = c.seed;
      return (u, v, o) => {
        const x = u - 0.5, y = v - 0.4, n = fbm(u, v, 6, 6, 3, s), r = Math.hypot(x, y * 0.92), R = 0.36 + (n - 0.5) * 0.2, trunk = Math.abs(x) < 0.055 + (v - 0.6) * 0.06 && v > 0.55;
        const leaf = r < R && v < 0.9;
        o.a = leaf || trunk ? 1 : 0; o.h = leaf ? n : 0.5;
        if (leaf) { o.t = 0.5 - 0.45 * (x * 0.6 + y * 0.8) / 0.4 * 0.5 + (n - 0.5) * 0.5 - sstep(R - 0.07, R, r) * 0.12; o.m = 0; } else { o.t = 0.45 - x * 2; o.m = 1; }
      };
    } },
  flame: { label: 'Flame sprite', cat: 'Cutouts', A: [22, 0.95, 1], B: [52, 0.75, 1], cutout: true, tile: false, bevel: 0, grain: 0.3, lum: 1.6,
    make(c) {
      const s = c.seed;
      return (u, v, o) => {
        const y = 1 - v, n = fbm(u, v, 5, 5, 2, s) - 0.5, x = Math.abs(u - 0.5 + n * 0.12 * y), w = 0.34 * Math.sin(Math.PI * Math.pow(clamp(y), 0.62)) * (1 - 0.35 * y);
        o.a = x < w && y > 0.03 ? 1 : 0; o.h = 0.5; const core = clamp(1 - x / Math.max(w, 0.001)) * (1 - y * 0.8); o.t = 0.45 + 0.4 * core; o.m = sstep(0.45, 0.75, core);
      };
    } },
  gem: { label: 'Pickup gem sprite', cat: 'Cutouts', A: [185, 0.85, 0.85], B: [185, 0.2, 1], cutout: true, tile: false, bevel: 0, grain: 0.2, lum: 1.4,
    make() {
      return (u, v, o) => {
        const x = u - 0.5, y = v - 0.5, d = Math.abs(x) / 0.34 + Math.abs(y) / 0.46;
        o.a = d < 1 ? 1 : 0; o.h = 1 - d; const facet = (x < 0 ? 0.2 : -0.12) + (y < 0 ? 0.16 : -0.14) + (Math.abs(y) < 0.08 ? 0.12 : 0);
        o.t = 0.5 + facet - sstep(0.82, 1, d) * 0.25; o.m = x < -0.05 && y < -0.05 && d < 0.6 ? 0.8 : 0;
      };
    } },
};
Object.assign(MATERIALS, NEW);
const ANIM = { flame: { glow: 1 }, gem: { glow: 0.7 }, lantern: { glow: 1 }, skyline: { glow: 1 }, face: { glow: 0.35 } };
for (const [k, v] of Object.entries(ANIM)) MATERIALS[k].anim = v;
