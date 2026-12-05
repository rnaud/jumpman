// Fourth material set: the grey, panelled, signposted interior measured in GOLDENEYE.md.
// Walls and floors are mid-grey plates with dark seams and one feature each; colour is kept for signals
// (lights, hazard stripes, screens, signs). Most of these are meant to be tinted by the world, not recoloured.
import { MATERIALS, STYLES, fbm, hash, util } from './core.js';

const { clamp, sstep, fract } = util;
const DIGITS = ['111101101101111', '010110010010111', '111001111100111', '111001111001111', '101101111001001', '111100111001111', '111100111101111', '111001010010010', '111101111101111', '111101111001111'];
const digit = (d, x, y) => x >= 0 && x < 1 && y >= 0 && y < 1 && DIGITS[d][Math.floor(y * 5) * 3 + Math.floor(x * 3)] === '1';
/** Two digits in the box (x0, y0, w, h). */
const number = (n, u, v, x0, y0, w, h) => digit(Math.floor(n / 10) % 10, (u - x0) / (w * 0.45), (v - y0) / h) || digit(n % 10, (u - x0 - w * 0.55) / (w * 0.45), (v - y0) / h);
const inbox = (u, v, x0, y0, x1, y1) => u > x0 && u < x1 && v > y0 && v < y1;
const edge = (u, v, x0, y0, x1, y1) => Math.min(u - x0, x1 - u, v - y0, y1 - v);
const GREY = [215, 0.07, 0.62], DARK = [220, 0.12, 0.16], YELLOW = [47, 0.92, 0.95], RED = [2, 0.85, 0.85], GREEN = [130, 0.75, 0.75];

/** A flat plate: seam round the edge, a little dirt, and what(u, v, o, edgeDistance) draws the one feature on it. */
const plateBase = (c, what) => {
  const s = c.seed;
  return (u, v, o) => {
    const d = Math.min(u, 1 - u, v, 1 - v), n = fbm(u, v, 3 * c.ax, 3 * c.ay, 3, s), streak = fbm(u, v, 9 * c.ax, 1, 2, s + 4);
    o.m = 0; o.k = 0; o.h = d < 0.035 * c.gap ? 0.1 : 0.6; o.t = 0.56 + (n - 0.5) * 0.14 - (streak > 0.62 ? (streak - 0.62) * 0.5 * v : 0) - (d < 0.035 * c.gap ? 0.3 : d < 0.07 ? -0.06 : 0);
    what(u, v, o, d);
  };
};
const rivets = (u, v, o) => { const x = Math.abs(fract(u * 4) - 0.5), y = Math.min(v, 1 - v); if (Math.hypot(x, (y - 0.11) * 4) < 0.1) { o.h = 1; o.t += 0.1; } };

const NEW = {
  plate: { label: 'Wall plate (seed: plain, vent, hatch, stripe, number)', cat: 'Metal and tech', A: GREY, B: DARK, C: YELLOW, bevel: 0.7, grain: 0.7,
    make(c) {
      const f = ((c.kind ?? Math.round(c.seed / 7919)) % 5 + 5) % 5, no = 10 + Math.floor(hash(1, 2, c.seed) * 89);
      return plateBase(c, (u, v, o) => {
        if (f === 0) rivets(u, v, o);
        else if (f === 1) { if (inbox(u, v, 0.22, 0.3, 0.78, 0.72)) { const y = fract((v - 0.3) / 0.07); o.h = y; o.t = 0.2 + y * 0.42; o.m = y < 0.35 ? 1 : 0; } else if (inbox(u, v, 0.19, 0.27, 0.81, 0.75)) { o.h = 0.9; o.t += 0.08; } }
        else if (f === 2) { const e = edge(u, v, 0.18, 0.16, 0.82, 0.84); if (e > 0 && e < 0.03) { o.h = 0.15; o.t -= 0.22; } else if (e > 0) { o.h = 0.75; o.t += 0.03; if (inbox(u, v, 0.68, 0.44, 0.76, 0.56)) { o.h = 1; o.t = 0.3; o.m = 1; } } }
        else if (f === 3) { if (v > 0.74 && v < 0.9) { const s = fract((u + v) * 4) < 0.5; o.k = s ? 1 : 0; o.t = s ? 0.62 : 0.18; o.m = s ? 0 : 1; o.h = 0.6; } else rivets(u, 1 - Math.min(v, 0.5), o); }
        else if (number(no, u, v, 0.3, 0.32, 0.4, 0.34)) { o.t = 0.9; o.h = 0.6; }
      });
    } },
  tread: { label: 'Tread plate floor', cat: 'Metal and tech', A: GREY, B: DARK, bevel: 1, grain: 0.6,
    make(c) { const s = c.seed; return (u, v, o) => { const n = fbm(u, v, 3 * c.ax, 3 * c.ay, 2, s), gx = fract(u * 4 * c.sx), gy = fract(v * 4 * c.sy), a = Math.abs(gx - 0.5) + Math.abs(gy - 0.5) * 3 < 0.42, b = Math.abs(gx - 0.5) * 3 + Math.abs(fract(gy + 0.5) - 0.5) < 0.42 && !a; o.m = 0; o.h = a || b ? 1 : 0.3; o.t = 0.5 + (n - 0.5) * 0.16 + (a || b ? 0.08 : 0); }; } },
  concrete: { label: 'Poured concrete', cat: 'Stone and masonry', A: [40, 0.06, 0.66], B: [30, 0.2, 0.3], bevel: 0.5, grain: 1.1,
    make(c) { const s = c.seed; return (u, v, o) => { const n = fbm(u, v, 2 * c.ax, 2 * c.ay, 4, s), st = fbm(u, v, 7 * c.ax, 1.2, 3, s + 9), line = Math.abs(fract(v * 2 * c.sy) - 0.5) > 0.485, hole = Math.hypot(fract(u * 2 * c.sx) - 0.5, (fract(v * 2 * c.sy) - 0.5)) < 0.03; o.h = line || hole ? 0.1 : 0.5 + (n - 0.5) * 0.3; o.t = 0.52 + (n - 0.5) * 0.3 - (line ? 0.14 : 0) - (hole ? 0.25 : 0); o.m = clamp((st - 0.55) * 2.2) * 0.6; }; } },
  consolepanel: { label: 'Control panel (seed: layout)', cat: 'Parts (do not tile)', A: [215, 0.1, 0.36], B: DARK, C: RED, tile: false, bevel: 0.6, grain: 0.3,
    make(c) {
      const s = c.seed, rows = 3 + Math.floor(hash(1, 1, s) * 2), scr = hash(1, 3, s) < 0.6;
      return (u, v, o) => {
        const d = Math.min(u, 1 - u, v, 1 - v); o.m = 0; o.k = 0; o.h = 0.5; o.t = 0.5 - (d < 0.04 ? 0.2 : 0) + (0.5 - v) * 0.08;
        if (scr && inbox(u, v, 0.08, 0.1, 0.5, 0.48)) { const e = edge(u, v, 0.08, 0.1, 0.5, 0.48), ln = fract(v * 22) < 0.5 && hash(Math.floor(v * 22), 5, s) > fract(u * 2.3); o.h = e < 0.025 ? 0.9 : 0.2; o.m = 1; o.t = e < 0.025 ? 0.45 : ln ? 0.75 : 0.12; if (ln && e >= 0.025) { o.m = 0; o.k = 0; o.t = 0.95; } return; }
        const gx = u * 8, gy = v * (rows * 2 + 1), ix = Math.floor(gx), iy = Math.floor(gy), r = hash(ix, iy, s), cx = fract(gx) - 0.5, cy = fract(gy) - 0.5;
        if (iy % 2 === 1 && ix > 0 && ix < 7 && !(scr && iy < rows && ix < 4)) {
          if (r < 0.45) { if (Math.max(Math.abs(cx), Math.abs(cy)) < 0.3) { o.h = 1; o.t = 0.62; if (r < 0.2) { o.k = 1; o.t = 0.7; } else if (r < 0.3) { o.m = 1; o.t = 0.85; } } }
          else if (r < 0.7) { if (Math.hypot(cx, cy) < 0.3) { o.h = 1; o.t = 0.3 + (cy < -0.05 && Math.abs(cx) < 0.08 ? 0.5 : 0); o.m = 1; } }
          else if (r < 0.85) { if (Math.abs(cx) < 0.07) { o.h = 0.1; o.t = 0.2; } if (Math.abs(cy - (r - 0.78) * 4) < 0.14 && Math.abs(cx) < 0.25) { o.h = 1; o.t = 0.78; } }
        }
      };
    } },
  screen: { label: 'Screen (seed: readout, graph, map, static)', cat: 'Parts (do not tile)', A: [140, 0.8, 0.8], B: [150, 0.6, 0.12], C: [0, 0, 0.75], tile: false, bevel: 0, grain: 0.5,
    make(c) {
      const s = c.seed, f = ((c.kind ?? Math.round(s / 7919)) % 4 + 4) % 4;
      return (u, v, o) => {
        const e = Math.min(u, 1 - u, v, 1 - v); o.h = 0.5; o.k = 0; o.m = 1; o.t = 0.2 + 0.1 * (1 - Math.hypot(u - 0.5, v - 0.5)) + (fract(v * 16) < 0.5 ? 0.03 : 0);
        if (e < 0.07) { o.k = 1; o.m = 0; o.t = 0.2 + e * 3; o.h = e * 10; return; }
        let on = false;
        if (f === 0) { const r = Math.floor(v * 11); on = fract(v * 11) < 0.55 && r > 0 && r < 10 && u > 0.14 && u < 0.14 + 0.2 + hash(r, 1, s) * 0.55 && hash(Math.floor(u * 30), r, s) > 0.25; }
        else if (f === 1) { const y = 0.75 - 0.5 * fbm(u, 0.3, 5, 1, 3, s); on = Math.abs(v - y) < 0.025 || (Math.abs(fract(u * 5) - 0.5) > 0.47 && v > 0.15 && v < 0.85) || Math.abs(v - 0.85) < 0.012; }
        else if (f === 2) { const n = fbm(u, v, 3, 3, 3, s); on = Math.abs(n - 0.5) < 0.02 || Math.abs(n - 0.62) < 0.012 || Math.hypot(u - 0.3 - hash(2, 2, s) * 0.4, v - 0.3 - hash(2, 3, s) * 0.4) < 0.035; }
        else on = hash(Math.floor(u * 40), Math.floor(v * 40), s) > 0.55;
        if (on) { o.m = 0; o.t = 0.85; }
      };
    } },
  signage: { label: 'Sign (seed: warning, no entry, arrow, number, exit)', cat: 'Cutouts', A: YELLOW, B: DARK, C: RED, cutout: true, tile: false, bevel: 0.15, grain: 0.4,
    make(c) {
      const s = c.seed, f = ((c.kind ?? Math.round(s / 7919)) % 5 + 5) % 5, no = 1 + Math.floor(hash(4, 4, s) * 98);
      return (u, v, o) => {
        const x = u - 0.5, y = v - 0.5; o.h = 0.5; o.m = 0; o.k = 0; o.a = 0; o.t = 0.62;
        if (f === 0) { const w = (v - 0.1) * 0.58; if (v > 0.1 && v < 0.9 && Math.abs(x) < w) { o.a = 1; const inner = v > 0.22 && v < 0.84 && Math.abs(x) < w - 0.075; if (!inner) { o.m = 1; o.t = 0.15; } else if ((Math.abs(x) < 0.045 && v > 0.38 && v < 0.66) || Math.hypot(x, v - 0.75) < 0.05) { o.m = 1; o.t = 0.12; } } }
        else if (f === 1) { const r = Math.hypot(x, y); if (r < 0.45) { o.a = 1; o.k = 1; o.t = 0.6; if (Math.abs(y) < 0.085 && Math.abs(x) < 0.3) { o.k = 0; o.m = 0; o.t = 1; } else if (r > 0.4) { o.k = 0; o.m = 0; o.t = 1; } } }
        else if (f === 2) { if (inbox(u, v, 0.05, 0.25, 0.95, 0.75)) { o.a = 1; o.m = 1; o.t = 0.22; const head = u > 0.6 && Math.abs(y) < (0.86 - u) * 0.75, shaft = u > 0.16 && u <= 0.6 && Math.abs(y) < 0.06; if (head || shaft) { o.m = 0; o.t = 0.68; } } }
        else if (f === 3) { if (inbox(u, v, 0.12, 0.2, 0.88, 0.8)) { const e = edge(u, v, 0.12, 0.2, 0.88, 0.8); o.a = 1; o.m = 1; o.t = e < 0.04 ? 0.85 : 0.2; if (number(no, u, v, 0.26, 0.32, 0.48, 0.36)) { o.m = 0; o.t = 1; } } }
        else if (inbox(u, v, 0.05, 0.28, 0.95, 0.72)) { o.a = 1; o.m = 1; o.t = 0.3; o.k = 0; const man = Math.hypot(u - 0.3, v - 0.4) < 0.045 || (Math.abs(u - 0.3 + (v - 0.5) * 0.25) < 0.04 && v > 0.44 && v < 0.64); if (man || (u > 0.5 && u < 0.86 && Math.abs(y) < 0.03) || (u > 0.74 && Math.abs(y) < (0.9 - u) * 0.8)) { o.m = 0; o.t = 1; } }
      };
    } },
  lockerfront: { label: 'Locker door', cat: 'Parts (do not tile)', A: [205, 0.14, 0.55], B: DARK, tile: false, bevel: 0.7, grain: 0.5,
    make(c) { const s = c.seed, no = 1 + Math.floor(hash(3, 3, s) * 98); return plateBase(c, (u, v, o) => { if (inbox(u, v, 0.2, 0.1, 0.8, 0.26) || inbox(u, v, 0.2, 0.8, 0.8, 0.92)) { const y = fract(v * 22); o.h = y; o.t = y < 0.45 ? 0.16 : 0.5; o.m = y < 0.45 ? 1 : 0; } else if (inbox(u, v, 0.76, 0.46, 0.86, 0.6)) { o.h = 1; o.t = 0.3; o.m = 1; } else if (number(no, u, v, 0.36, 0.33, 0.28, 0.1)) { o.t = 0.92; } }); } },
  drawers: { label: 'Filing drawers', cat: 'Parts (do not tile)', A: [45, 0.07, 0.72], B: DARK, tile: false, bevel: 0.8, grain: 0.4,
    make(c) { const s = c.seed, n = c.ay > 1.4 ? 4 : c.ay > 0.9 ? 3 : 2; return (u, v, o) => { const y = fract(v * n), e = Math.min(u, 1 - u, y * (1 / n) * n, (1 - y)) , d = Math.min(u, 1 - u, y, 1 - y); o.m = 0; o.h = d < 0.05 ? 0.1 : 0.65; o.t = 0.58 - (d < 0.05 ? 0.3 : 0) + (fbm(u, v, 3, 3, 2, s) - 0.5) * 0.08 + e * 0; if (inbox(u, y, 0.36, 0.56, 0.64, 0.72)) { o.h = 1; o.t = 0.3; o.m = 1; } else if (inbox(u, y, 0.38, 0.22, 0.62, 0.4)) { o.h = 0.7; o.t = 0.9; } }; } },
  cardboard: { label: 'Cardboard box (one face)', cat: 'Parts (do not tile)', A: [30, 0.45, 0.66], B: [28, 0.5, 0.36], C: [0, 0, 0.2], tile: false, bevel: 0.3, grain: 1,
    make(c) { const s = c.seed, f = Math.floor(hash(5, 5, s) * 3), no = 10 + Math.floor(hash(5, 6, s) * 89); return (u, v, o) => { const n = fbm(u, v, 3, 14, 3, s), d = Math.min(u, 1 - u, v, 1 - v), tape = Math.abs(v - 0.5) < 0.06; o.k = 0; o.h = tape ? 0.7 : d < 0.03 ? 0.2 : 0.5; o.m = tape ? 0.7 : 0; o.t = 0.56 + (n - 0.5) * 0.14 - (d < 0.03 ? 0.14 : 0) + (tape ? 0.06 : 0); if (f === 0 && number(no, u, v, 0.56, 0.62, 0.3, 0.2)) { o.k = 0.8; o.t = 0.2; } else if (f === 1 && v > 0.64 && v < 0.84 && u > 0.1 && u < 0.34 && Math.abs(u - 0.22) < (0.84 - v) * 0.6) { o.k = 0.8; o.t = 0.2; } else if (f === 2 && inbox(u, v, 0.12, 0.14, 0.5, 0.3) && fract(v * 25) < 0.5) { o.k = 0.7; o.t = 0.25; } }; } },
  keyboard: { label: 'Keyboard', cat: 'Parts (do not tile)', A: [45, 0.06, 0.8], B: DARK, tile: false, bevel: 0.9, grain: 0.2,
    make() { return (u, v, o) => { const x = fract(u * 14), y = fract(v * 5), key = x > 0.14 && x < 0.86 && y > 0.16 && y < 0.84 && u > 0.03 && u < 0.97, space = Math.floor(v * 5) === 4 && u > 0.25 && u < 0.7; o.m = 0; o.h = key || (space && y > 0.16 && y < 0.84) ? 1 : 0.2; o.t = key || space ? 0.62 : 0.32; }; } },
  drum: { label: 'Oil drum side (seed: band and label)', cat: 'Metal and tech', A: [210, 0.35, 0.42], B: DARK, C: YELLOW, tileV: false, bevel: 0.8, grain: 0.8,
    make(c) {
      const s = c.seed, f = Math.floor(hash(6, 1, s) * 3);
      return (u, v, o) => {
        const n = fbm(u, v, 4 * c.ax, 4, 3, s), rib = Math.min(Math.abs(v - 0.33), Math.abs(v - 0.66), v, 1 - v) < 0.035, rust = fbm(u, v, 5 * c.ax, 5, 3, s + 7);
        o.k = 0; o.m = rust > 0.66 ? 0.55 : 0; o.h = rib ? 1 : 0.5; o.t = 0.5 + (n - 0.5) * 0.2 + (rib ? 0.12 : 0) - v * 0.08;
        const x = fract(u * c.ax);
        if (f === 0 && v > 0.4 && v < 0.6) { const st = fract((u * c.ax * 4 + v * 2)) < 0.5; o.k = st ? 1 : 0; o.t = st ? 0.6 : 0.16; if (!st) o.m = 1; }
        else if (f === 1 && inbox(x, v, 0.3, 0.38, 0.7, 0.62)) { const w = (v - 0.38) * 0.75; o.t = 0.9; o.k = 0; o.m = 0; if (Math.abs(x - 0.5) < w && v < 0.6) { o.k = 1; o.t = 0.6; } }
        else if (f === 2 && v > 0.42 && v < 0.5) { o.k = 1; o.t = 0.62; }
      };
    } },
  metalcrate: { label: 'Metal crate (one face)', cat: 'Parts (do not tile)', A: [95, 0.18, 0.45], B: DARK, C: YELLOW, tile: false, bevel: 1, grain: 0.6,
    make(c) { const s = c.seed, no = 10 + Math.floor(hash(7, 7, s) * 89), cross = hash(7, 8, s) < 0.5; return plateBase(c, (u, v, o, d) => { const fr = d < 0.12, x = Math.abs(u - 0.5), y = Math.abs(v - 0.5), br = cross ? Math.abs(x - y) < 0.04 : Math.abs(fract(u * 5) - 0.5) < 0.12; if (fr) { o.h = 1; o.t += 0.08; if (Math.hypot(Math.min(u, 1 - u) - 0.06, Math.min(v, 1 - v) - 0.06) < 0.025) { o.h = 0.4; o.t -= 0.25; } } else if (number(no, u, v, 0.58, 0.68, 0.24, 0.14)) { o.k = 1; o.t = 0.62; } else if (br) { o.h = 0.85; o.t += 0.05; } else o.h = 0.45; }); } },
  shelfrow: { label: 'Shelves of books and boxes', cat: 'Parts (do not tile)', A: [28, 0.45, 0.4], B: [200, 0.45, 0.5], C: [5, 0.6, 0.55], tile: false, bevel: 0.6, grain: 0.6,
    make(c) {
      const s = c.seed, rows = 3;
      return (u, v, o) => {
        const y = fract(v * rows), r = Math.floor(v * rows), d = Math.min(u, 1 - u); o.m = 0; o.k = 0;
        if (y > 0.9 || d < 0.04 || v < 0.03) { o.h = 1; o.t = 0.5; return; }
        let x = u * 14, i = Math.floor(x), wd = 0.5 + hash(i, r, s) * 0.5, ht = 0.25 + hash(i, r + 9, s) * 0.5, pick = hash(i, r + 20, s), gap = hash(Math.floor(u * 4), r + 40, s) < 0.2;
        if (gap || fract(x) > wd || y < 0.9 - ht * 0.9 - 0.1 * (pick > 0.5)) { o.h = 0; o.t = 0.1; return; }
        o.h = 0.6 + fract(x) * 0.3; o.t = 0.4 + hash(i, r + 30, s) * 0.35 - (fract(x) < 0.08 ? 0.15 : 0); o.m = pick < 0.35 ? 1 : 0; o.k = pick > 0.75 ? 1 : 0; if (Math.abs(y - 0.5) < 0.03 && pick > 0.3) o.t += 0.25;
      };
    } },
  steeldoor: { label: 'Steel door (seed: window, stripe, number)', cat: 'Parts (do not tile)', A: [208, 0.12, 0.5], B: DARK, C: YELLOW, tile: false, bevel: 0.9, grain: 0.7,
    make(c) {
      const s = c.seed, f = Math.floor(hash(8, 1, s) * 3), no = 1 + Math.floor(hash(8, 2, s) * 98);
      return plateBase(c, (u, v, o) => {
        const p1 = edge(u, v, 0.12, 0.08, 0.88, 0.46), p2 = edge(u, v, 0.12, 0.54, 0.88, 0.94);
        if ((p1 > 0 && p1 < 0.025) || (p2 > 0 && p2 < 0.025)) { o.h = 0.2; o.t -= 0.18; } else if (p1 > 0 || p2 > 0) o.h = 0.75;
        if (inbox(u, v, 0.8, 0.47, 0.9, 0.53)) { o.h = 1; o.t = 0.28; o.m = 1; }
        if (f === 0 && inbox(u, v, 0.34, 0.14, 0.66, 0.3)) { const e = edge(u, v, 0.34, 0.14, 0.66, 0.3); o.h = e < 0.02 ? 1 : 0.1; o.m = 1; o.t = e < 0.02 ? 0.5 : 0.22 + (u - v) * 0.3; }
        else if (f === 1 && v > 0.86 && v < 0.97) { const st = fract((u + v) * 5) < 0.5; o.k = st ? 1 : 0; o.t = st ? 0.6 : 0.15; if (!st) o.m = 1; }
        else if (f === 2 && number(no, u, v, 0.36, 0.18, 0.28, 0.16)) { o.k = 1; o.t = 0.62; }
      });
    } },
  tvfront: { label: 'Television front', cat: 'Parts (do not tile)', A: [30, 0.12, 0.3], B: [200, 0.2, 0.75], C: [0, 0, 0.1], tile: false, bevel: 0.6, grain: 0.3,
    make(c) { const s = c.seed; return (u, v, o) => { const e = edge(u, v, 0.08, 0.08, 0.78, 0.92), d = Math.min(u, 1 - u, v, 1 - v); o.m = 0; o.k = 0; o.h = d < 0.04 ? 0.2 : 0.6; o.t = 0.45 - (d < 0.04 ? 0.2 : 0); if (e > 0) { o.h = e < 0.03 ? 0.1 : 0.4; o.m = 1; o.t = e < 0.03 ? 0.1 : 0.25 + hash(Math.floor(u * 48), Math.floor(v * 48), s) * 0.6; } else if (u > 0.82 && (Math.hypot(u - 0.89, v - 0.25) < 0.045 || Math.hypot(u - 0.89, v - 0.45) < 0.045)) { o.h = 1; o.t = 0.7; } else if (u > 0.83 && u < 0.95 && v > 0.6 && v < 0.88 && fract(v * 18) < 0.5) { o.k = 1; o.t = 0.3; } }; } },
  lamp: { label: 'Signal lamp', cat: 'Parts (do not tile)', A: RED, B: [0, 0, 1], tile: false, bevel: 0.2, grain: 0.2, lum: 1,
    make() { return (u, v, o) => { const r = Math.hypot(u - 0.5, v - 0.5) * 2; o.h = 1 - r; o.t = 0.62 - r * 0.38; o.m = 0.45 * clamp(1 - Math.hypot(u - 0.36, v - 0.34) * 7); }; } },
  lightpanel: { label: 'Ceiling light panel', cat: 'Parts (do not tile)', A: [48, 0.1, 1], B: DARK, tile: false, bevel: 0.2, grain: 0.1, lum: 1.25,
    make() { return (u, v, o) => { const e = Math.min(u, v, 1 - u, 1 - v), bar = Math.abs(u - 0.5) < 0.02; o.h = e < 0.08 ? 0.3 : 0.8; o.m = e < 0.07 || bar ? 1 : 0; o.t = e < 0.07 || bar ? 0.4 : 0.82 + 0.12 * Math.cos((v - 0.5) * 6); }; } },
};
Object.assign(MATERIALS, NEW);
MATERIALS.screen.anim = { glow: 1 }; MATERIALS.lamp.anim = { glow: 1 }; MATERIALS.lightpanel.anim = { glow: 1 }; MATERIALS.tvfront.anim = { glow: 0.4 };
for (const k of ['plate', 'tread', 'drum', 'metalcrate', 'steeldoor', 'lockerfront']) MATERIALS[k].anim = { shine: 0.2 };

// GoldenEye's numbers (GOLDENEYE.md): 256-colour palettes, mid brightness, half the saturation of Mario 64, photographic grain, soft bevels.
STYLES.ge = { label: 'GoldenEye (32x32, 256 colours, grey and grainy)', w: 32, h: 32, format: 'ci8', lum: 0.44, contrast: 0.52, sat: 0.6, bevel: 0.7, grain: 0.06, speckle: 0, hueShift: 4, dither: 0, wrap: 'repeat', filter: 'n64', shade: 0.75 };
