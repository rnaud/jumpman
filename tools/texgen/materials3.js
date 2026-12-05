// Third material set: what characters, backdrops, sprites and a few remaining world surfaces need.
import { MATERIALS, fbm, worley, hash, util, TAU } from './core.js';

const { clamp, sstep, fract, cnt, mod } = util;
const DIGITS = ['111101101101111', '010110010010111', '111001111100111', '111001111001111', '101101111001001', '111100111001111', '111100111101111', '111001010010010', '111101111101111', '111101111001111']; // 3 x 5 pixel font

const NEW = {
  // ---- characters
  cloth: { label: 'Plain cloth', cat: 'Characters', A: [215, 0.7, 0.62], B: [215, 0.7, 0.3], bevel: 0.15, grain: 0.5,
    make(c) { const s = c.seed; return (u, v, o) => { const a = fbm(u, v, 3 * c.ax, 3 * c.ay, 3, s); o.h = a; o.t = 0.5 + (a - 0.5) * 0.3; o.m = 0; }; } },
  flatcolor: { label: 'Flat colour (Mario 64 clothing)', cat: 'Characters', A: [0, 0.85, 0.85], B: [0, 0.85, 0.5], bevel: 0, grain: 0.05,
    make() { return (u, v, o) => { o.h = 0.5; o.t = 0.56; o.m = 0; }; } }, // no texture to speak of: the run-time light does all the shading
  skin: { label: 'Skin', cat: 'Characters', A: [24, 0.3, 1], B: [15, 0.5, 0.5], bevel: 0.1, grain: 0.3, lum: 1.5,
    make(c) { const s = c.seed; return (u, v, o) => { const a = fbm(u, v, 2 * c.ax, 2 * c.ay, 2, s); o.h = 0.5; o.t = 0.52 + (a - 0.5) * 0.14; o.m = 0; }; } },
  hand: { label: 'Hand (skin, finger lines)', cat: 'Characters', A: [24, 0.3, 1], B: [15, 0.5, 0.5], bevel: 0, grain: 0.15, lum: 1.5, tile: false,
    // Ocarina's hands: the four fingers are one flat block, and a 16-texel texture of three dark lines makes them fingers.
    // Top half plain skin for the palm and the back of the hand, bottom half the fingers.
    make() { return (u, v, o) => { o.h = 0.5; o.m = 0; o.t = 0.54 - 0.05 * v; if (v > 0.52) { const x = Math.abs(fract(u * 4) - 0.5), edge = u > 0.12 && u < 0.88; if (edge && x > 0.4) o.t -= 0.3 * sstep(0.52, 0.62, v); } else if (v > 0.47) o.t -= 0.05; }; } },
  fitting: { label: 'Buckle and button', cat: 'Characters', A: [45, 0.7, 0.6], B: [30, 0.4, 0.15], bevel: 0.4, grain: 0.1, tile: false, cutout: true,
    // The small metal things on the townsfolk are their own pieces with their own tiny texture. Left half: a belt buckle, a frame with a bar across. Right half: a round button with two holes.
    make() { return (u, v, o) => { o.m = 0; o.a = 1;
      if (u < 0.5) { const x = Math.abs(u * 4 - 1), y = Math.abs(v * 2 - 1), e = Math.max(x, y), frame = e > 0.52, bar = x < 0.14 && y < 0.6; o.a = e < 0.94 ? 1 : 0; o.h = frame || bar ? 0.9 : 0.2; o.t = frame || bar ? 0.62 - 0.2 * v + (e > 0.8 ? -0.12 : 0) : 0.12; }
      else { const x = u * 4 - 3, y = v * 2 - 1, r = Math.hypot(x, y), hole = Math.hypot(Math.abs(x) - 0.26, y) < 0.14; o.a = r < 0.86 ? 1 : 0; o.h = hole ? 0.1 : 0.8 - r * 0.4; o.t = hole ? 0.15 : r > 0.66 ? 0.4 : 0.66 - 0.16 * (y + x) * 0.5; } }; } },
  fur: { label: 'Fur', cat: 'Characters', A: [28, 0.6, 0.5], B: [35, 0.5, 0.8], bevel: 0.6, grain: 1.4,
    make(c) {
      const s = c.seed, nx = cnt(10, c.sx);
      return (u, v, o) => { const a = fbm(u, v, nx, 3 * c.ay, 2, s), b = fbm(u, v, 3 * c.ax, 3 * c.ay, 2, s + 5); o.h = a; o.t = 0.42 + (a - 0.5) * 0.45 + (b - 0.5) * 0.2; o.m = b > 0.62 ? c.vary * 0.5 : 0; };
    } },
  hair: { label: 'Hair (graded, a band of shine)', cat: 'Characters', A: [28, 0.6, 0.5], B: [35, 0.5, 0.8], bevel: 0, grain: 0.15, tileV: false,
    // As on Ocarina's heads: one colour, darker towards the tips, a few soft strands running down and a lighter band of shine near the crown.
    make(c) {
      const s = c.seed, n = cnt(8, c.sx);
      return (u, v, o) => { const st = hash(Math.floor(fract(u) * n), 7, s), shine = Math.max(0, 1 - Math.abs(v - 0.3 - (st - 0.5) * 0.05) / 0.07); o.h = 0.5; o.m = 0; o.t = 0.56 - 0.2 * v + (st - 0.5) * 0.1 + shine * 0.16; };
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
  visage: { label: 'Whole face (skin, eyes, mouth)', cat: 'Characters', A: [24, 0.34, 1], B: [0, 0, 1], C: [222, 0.8, 0.5], tile: false, bevel: 0, grain: 0.15, lum: 1.5,
    // The games paint the face into the head's own texture: the head is one skin-coloured shape and the eyes, brows and
    // mouth are texels on it. seed % 3 picks the drawing style: 0 cartoon (tall oval eyes), 1 storybook (almond eyes with
    // coloured irises, nose shadow), 2 enemy (slanted glare, teeth).
    make(c) {
      const s = c.seed, kind = ((Math.round(s / 7919) % 3) + 3) % 3, mood = hash(3, 1, s), wide = 0.9 + hash(3, 2, s) * 0.25, smile = hash(3, 4, s);
      const skin = (o, t) => { o.t = t; o.m = 0; o.k = 0; }, ink = (o) => { o.k = 1; o.t = 0; o.m = 0; }, white = (o) => { o.m = 1; o.t = 0.93; o.k = 0; }, hue = (o, t = 0.55) => { o.k = 1; o.t = 0.35 + t * 0.6; o.m = 0; };
      return (u, v, o) => {
        const x = Math.abs(u - 0.5), side = u < 0.5 ? -1 : 1; o.h = 0.5;
        skin(o, 0.56 - sstep(0.3, 0.5, x) * 0.1 - sstep(0.8, 1, v) * 0.1 + sstep(0.25, 0, v) * 0.03);
        if (kind === 0) {
          const ex = (x - 0.185) / (0.135 * wide), ey = (v - 0.43) / 0.215, e = ex * ex + ey * ey, px = (x - 0.16) / 0.07, py = (v - 0.48) / 0.135, p = px * px + py * py;
          if (e < 1) { white(o); if (p < 1) { ink(o); if (Math.hypot(x - 0.185, v - 0.41) < 0.034) white(o); } else if (e > 0.8 || (e > 0.62 && v < 0.4)) ink(o); }
          else if (e < 1.3 && v < 0.36) ink(o);
          const by = 0.13 + (mood - 0.5) * 0.3 * (0.2 - x); if (Math.abs(v - by) < 0.03 && x > 0.07 && x < 0.33) ink(o);
          const my = 0.83 - (0.5 + smile) * 1.4 * (x * x - 0.015); if (Math.abs(v - my) < 0.024 && x < 0.2) ink(o); else if (smile > 0.55 && v > my && v < my + 0.07 - x * 0.35 && x < 0.13) hue(o, 0.3);
          if (Math.hypot(x - 0.31, v - 0.68) < 0.07) o.t += 0.05;
        } else if (kind === 1) {
          const cy = 0.46, ex = (x - 0.19) / (0.115 * wide), ey = (v - cy) / 0.082, e = ex * ex + ey * ey, ir = Math.hypot(x - 0.185, v - cy - 0.005);
          o.t -= sstep(0.16, 0.0, Math.abs(v - 0.36)) * 0.07 * sstep(0.02, 0.1, x) + sstep(0.32, 0.5, x) * 0.08 + sstep(0.86, 1, v) * 0.1; // brow shadow, cheek turning away, under the jaw
          if (e < 1) { white(o); if (v > cy + 0.05) o.t = 0.75; if (ir < 0.066) { hue(o, 0.55 + (cy - v) * 5); if (ir < 0.03) ink(o); if (Math.hypot(x - 0.205, v - cy + 0.03) < 0.02) white(o); } }
          const lid = cy - 0.085 * Math.sqrt(Math.max(0, 1 - ex * ex)); if (Math.abs(ex) < 1.18 && v > lid - 0.034 && v < lid + 0.01) ink(o); else if (e > 1 && e < 1.5 && v > cy + 0.03) o.t -= 0.07;
          const by = 0.33 - 0.5 * (mood - 0.3) * (x - 0.19) - 0.9 * (x - 0.19) * (x - 0.19); if (Math.abs(v - by + 0.03) < 0.022 && x > 0.07 && x < 0.33) ink(o);
          if (u - 0.5 > 0.005 && u - 0.5 < 0.04 && v > 0.5 && v < 0.68) o.t -= 0.09; if (Math.abs(v - 0.69) < 0.012 && x < 0.045) o.t -= 0.16;
          const my = 0.81 - (smile - 0.3) * 1.6 * x * x; if (Math.abs(v - my) < 0.016 && x < 0.11) ink(o); else if (v > my && v < my + 0.05 && x < 0.085) { hue(o, 0.1); o.k = 0; o.t -= 0.2; } else if (v < my && v > my - 0.03 && x < 0.07) o.t -= 0.1;
          if (Math.hypot(x - 0.3, v - 0.66) < 0.07) o.t += 0.04;
        } else {
          const brow = 0.26 + (0.36 - x) * 0.62, ex = (x - 0.2) / 0.145, ey = (v - 0.46) / 0.17, e = ex * ex + ey * ey, p = Math.hypot((x - 0.15) / 0.05, (v - 0.5) / 0.075);
          if (e < 1 && v > brow) { white(o); if (p < 1) ink(o); else if (e > 0.78) ink(o); }
          if (Math.abs(v - brow) < 0.04 && x > 0.03 && x < 0.37) ink(o);
          const my = 0.78 + 0.9 * x * x; if (v > my && v < my + 0.1 && x < 0.27) { ink(o); const tooth = Math.abs(fract(x / 0.09) - 0.5) * 2; if (v < my + 0.065 * tooth && x > 0.03) white(o); }
        }
        o.t = clamp(o.t, 0, 1);
      };
    } },
  // Monster hides: one bold repeating mark, as on a Piranha Plant's head or a Skulltula's legs.
  spots: { label: 'Spots (monster hide)', cat: 'Characters', A: [2, 0.85, 0.85], B: [0, 0, 1], bevel: 0.2, grain: 0.3,
    make(c) { const s = c.seed, n = cnt(3, c.sx), m = cnt(3, c.sy); return (u, v, o) => { const gx = u * n, gy = v * m, ix = Math.floor(gx), iy = Math.floor(gy); let d = 9; for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) { const cx = ix + i, cy = iy + j, px = cx + 0.25 + hash(mod(cx, n), mod(cy, m), s) * 0.5, py = cy + 0.25 + hash(mod(cx, n), mod(cy, m), s + 5) * 0.5, rr = 0.2 + hash(mod(cx, n), mod(cy, m), s + 9) * 0.16; d = Math.min(d, Math.hypot(gx - px, gy - py) / rr); } o.h = d < 1 ? 0.7 : 0.4; o.t = 0.56; o.m = d < 1 ? 1 : 0; if (d < 1) o.t = 0.8; else if (d < 1.25) o.t = 0.42; }; } },
  stripes: { label: 'Stripes (warning bands)', cat: 'Characters', A: [48, 0.9, 0.9], B: [0, 0, 0.1], bevel: 0.1, grain: 0.3,
    make(c) { const n = cnt(3, c.sy); return (u, v, o) => { const f = fract(v * n); o.h = 0.5; o.t = 0.56; o.m = f < 0.45 ? 1 : 0; if (o.m) o.t = 0.3; }; } },
  scales: { label: 'Scales / wing membrane', cat: 'Characters', A: [140, 0.6, 0.55], B: [150, 0.6, 0.25], bevel: 0.6, grain: 0.4,
    make(c) { const n = cnt(4, c.sx), m = cnt(4, c.sy); return (u, v, o) => { const row = Math.floor(v * m), x = fract(u * n + (row % 2) * 0.5) - 0.5, y = fract(v * m), d = Math.hypot(x, y - 0.1); o.h = 1 - d; o.t = clamp(0.75 - d * 0.6, 0, 1); o.m = d > 0.62 ? 1 : 0; if (o.m) o.t = 0.4; }; } },
  // Faces the way the games really build them: the head is plain skin, and the eye and the mouth are each a small texture
  // of their own on a patch of the head, so an eye gets a whole 32x32 where a single face texture gives it 8 texels.
  // One eye is drawn (outer corner at the left) and mirrored for the other. kind: 0 cartoon, 1 storybook, 2 enemy.
  // lid: 0 open, 0.5 half, 1 closed; the games swap these textures to blink. A skin, B white, C iris (its dark end is the ink).
  faceskin: { label: 'Face skin (matches eye and mouth)', cat: 'Characters', A: [24, 0.34, 1], B: [0, 0, 1], C: [222, 0.8, 0.5], tile: false, bevel: 0, grain: 0, lum: 1.5,
    make() { return (u, v, o) => { o.h = 0.5; o.t = 0.56; o.m = 0; o.k = 0; }; } },
  eye: { label: 'Eye (one, mirrored; blinks)', cat: 'Characters', A: [24, 0.34, 1], B: [0, 0, 1], C: [222, 0.8, 0.5], tile: false, bevel: 0, grain: 0, lum: 1.5,
    make(c) {
      const s = c.seed, kind = c.kind ?? ((Math.round(s / 7919) % 3) + 3) % 3, mood = hash(3, 1, s), lid = c.lid;
      const ink = (o) => { o.k = 1; o.t = 0; o.m = 0; }, white = (o, t = 0.93) => { o.m = 1; o.t = t; o.k = 0; }, hue = (o, t) => { o.k = 1; o.t = clamp(0.35 + t * 0.6, 0, 1); o.m = 0; };
      return (u, v, o) => {
        o.h = 0.5; o.t = 0.56; o.m = 0; o.k = 0;
        if (u < 0.05 || u > 0.95 || v < 0.05 || v > 0.95) return; // the border is plain skin: it is what the clamp repeats and what meets the head
        if (kind === 0) { // tall oval, blue iris, big pupil, thick lash line and brow: Mario, Banjo
          const ex = (u - 0.5) / 0.29, ey = (v - 0.58) / 0.34, e = ex * ex + ey * ey, by = 0.12 + 0.5 * (u - 0.5) * (u - 0.5) + (mood - 0.5) * 0.12 * (u - 0.5);
          if (Math.abs(v - by) < 0.04 && u > 0.2 && u < 0.84) ink(o);
          if (lid > 0.75) { if (Math.abs(v - (0.7 - 0.1 * (1 - ex * ex))) < 0.035 && Math.abs(ex) < 1) ink(o); return; }
          const cut = lid > 0.25 ? 0.56 : -1;
          if (e < 1 && v > cut) {
            white(o); const ir = Math.hypot((u - 0.56) / 0.17, (v - 0.63) / 0.235), pu = Math.hypot((u - 0.57) / 0.1, (v - 0.65) / 0.15);
            if (ir < 1) { hue(o, 0.75 - ir * 0.35); if (pu < 1) ink(o); if (Math.hypot(u - 0.5, v - 0.53) < 0.055 && v > cut + 0.03) white(o, 1); }
            if (e > 0.8 || (e > 0.6 && v < 0.42)) ink(o);
          } else if (e < 1) o.t = 0.5; // the lid
          if (cut > 0 && Math.abs(v - cut) < 0.035 && Math.abs(ex) < 0.98) ink(o);
        } else if (kind === 1) { // almond eye under a heavy lash, big coloured iris, thin brow: Ocarina's townsfolk
          const cy = 0.62, ex = (u - 0.5) / 0.38, ey = (v - cy) / 0.2, e = ex * ex + ey * ey, top = cy - 0.2 * Math.sqrt(Math.max(0, 1 - ex * ex));
          o.t -= sstep(0.2, 0.0, Math.abs(v - 0.38)) * 0.06; // shadow under the brow
          const by = 0.24 - 0.1 * Math.sin(Math.PI * clamp((u - 0.1) / 0.8, 0, 1)) + (mood - 0.5) * 0.1 * (u - 0.5); if (Math.abs(v - by) < 0.028 + 0.012 * u && u > 0.12 && u < 0.9) ink(o);
          if (lid > 0.75) { if (Math.abs(v - (cy + 0.06 - 0.07 * ex * ex)) < 0.03 && Math.abs(ex) < 1.05) ink(o); else if (Math.abs(ex) < 1 && v < cy + 0.06 && v > top) o.t = 0.5; return; }
          const cut = lid > 0.25 ? cy - 0.03 : -1;
          if (e < 1 && v > cut) {
            white(o, v > cy + 0.07 ? 0.8 : 0.95); const ir = Math.hypot(u - 0.53, v - cy + 0.015);
            if (ir < 0.18) { hue(o, 0.2 + (v - cy + 0.18) * 1.9); if (ir > 0.15) hue(o, 0.05); if (ir < 0.075) ink(o); if (Math.hypot(u - 0.46, v - cy + 0.085) < 0.05 && v > cut + 0.03) white(o, 1); }
          } else if (e < 1) o.t = 0.5;
          const lash = cut > 0 ? cut : top; if (Math.abs(ex) < 1.12 && v > lash - 0.065 + 0.03 * Math.abs(ex) && v < lash + 0.015) ink(o);
          if (u < 0.2 && u > 0.07 && Math.abs(v - (cy - 0.02 - (0.2 - u) * 0.6)) < 0.03) ink(o); // flick at the outer corner
          if (e > 1 && e < 1.45 && v > cy + 0.04) o.t -= 0.07;
        } else { // glare: the eye cut off by a slanted brow
          const brow = 0.2 + u * 0.42, ex = (u - 0.52) / 0.33, ey = (v - 0.6) / 0.3, e = ex * ex + ey * ey;
          if (lid > 0.75) { if (Math.abs(v - (brow + 0.1)) < 0.05 && u > 0.12 && u < 0.92) ink(o); return; }
          if (e < 1 && v > brow + (lid > 0.25 ? 0.12 : 0)) { white(o); if (Math.hypot((u - 0.62) / 0.1, (v - 0.66) / 0.14) < 1) ink(o); else if (e > 0.8) ink(o); }
          if (Math.abs(v - brow - (lid > 0.25 ? 0.12 : 0)) < 0.06 && u > 0.1 && u < 0.94) ink(o);
        }
      };
    } },
  mouth: { label: 'Mouth', cat: 'Characters', A: [24, 0.34, 1], B: [0, 0, 1], C: [222, 0.8, 0.5], tile: false, bevel: 0, grain: 0, lum: 1.5,
    make(c) {
      const s = c.seed, kind = c.kind ?? ((Math.round(s / 7919) % 3) + 3) % 3, smile = hash(3, 4, s), open = c.lid;
      const ink = (o) => { o.k = 1; o.t = 0; o.m = 0; }, white = (o) => { o.m = 1; o.t = 0.93; o.k = 0; };
      return (u, v, o) => {
        const x = Math.abs(u - 0.5); o.h = 0.5; o.t = 0.56; o.m = 0; o.k = 0;
        if (u < 0.05 || u > 0.95 || v < 0.05 || v > 0.95) return;
        if (kind === 0) { // a curved line; a wide grin shows the inside
          const my = 0.52 - (0.6 + smile) * 1.1 * (x * x - 0.03), deep = (smile > 0.5 || open ? 0.2 : 0) + open * 0.12;
          if (v > my && v < my + deep * (1 - x / 0.3) && x < 0.3) { o.t = 0.25; if (v > my + deep * 0.55) o.t = 0.4; } // mouth inside, tongue
          if (Math.abs(v - my) < 0.045 && x < 0.32) ink(o);
          if (Math.hypot(x - 0.36, v - 0.42) < 0.09) o.t += 0.05; // cheek
        } else if (kind === 1) { // small lips: a dark line, a shaded lower lip, a shadow under it and under the nose
          const my = 0.55 - (smile - 0.3) * 1.4 * x * x, w = 0.17;
          if (Math.abs(v - 0.2) < 0.03 && x < 0.07) o.t -= 0.14;
          if (Math.abs(v - my) < 0.03 + open * 0.05 && x < w) ink(o); else if (v > my && v < my + 0.12 && x < w * 0.75 * (1 - (v - my) * 3)) o.t = 0.4; else if (v < my && v > my - 0.07 && x < w * 0.6) o.t = 0.46;
          if (Math.abs(v - my - 0.2) < 0.03 && x < 0.08) o.t -= 0.08;
        } else { // a jagged row of teeth
          const my = 0.38 + 1.2 * x * x;
          if (v > my && v < my + 0.3 && x < 0.36) { ink(o); const tooth = Math.abs(fract(x / 0.12) - 0.5) * 2; if (v < my + 0.2 * tooth && x > 0.03) white(o); }
        }
      };
    } },
  garment: { label: 'Clothing (one colour, graded; stripes or a hem band)', cat: 'Characters', A: [150, 0.45, 0.5], B: [42, 0.5, 0.85], bevel: 0, grain: 0.12, tileV: false,
    // What Ocarina's townsfolk wear, read from their textures with the right wrap modes: an 8- or 16-texel swatch of one
    // colour, lighter at the top and darker at the bottom, clamped up and down, and nothing else. No folds, belts or collars
    // painted in: those are separate pieces of the model. kind 1 adds vertical bars; kind 2 a band with a motif along the
    // bottom edge, as on a skirt's hem (seed picks the motif); kind 3 two plain lines along the bottom.
    make(c) {
      const s = c.seed, kind = c.kind || 0, n = cnt(4, c.sx), motif = Math.floor(hash(4, 2, s) * 3);
      return (u, v, o) => {
        o.h = 0.5; o.m = 0; o.t = 0.6 - 0.17 * v;
        const trim = () => { o.m = 1; o.t = 0.55; };
        if (kind === 1) { if (Math.abs(fract(u * n * 1.5) - 0.5) < 0.11) trim(); }
        else if (kind === 2 && v > 0.66) {
          const cu = fract(u * n), cv = (v - 0.7) / 0.22; // the band: a line, a motif, a line
          if (v > 0.94 && v < 0.975) trim();
          else if (cv > 0 && cv < 1) {
            if (motif === 0) { if (Math.abs(cv - 0.5 - 0.3 * Math.sin(cu * TAU)) < 0.14) trim(); } // a wave
            else if (motif === 1) { const x = Math.abs(cu - 0.5); if ((cv > 0.38 && cv < 0.62 && x < 0.36) || (x < 0.09 && cv > 0.1 && cv < 0.9) || ((cv < 0.2 || cv > 0.8) && x < 0.22)) trim(); } // a square knot
            else if (Math.abs(cu - 0.5) + Math.abs(cv - 0.5) * 0.6 < 0.28) trim(); // lozenges
          }
        } else if (kind === 3 && ((v > 0.8 && v < 0.85) || (v > 0.91 && v < 0.96))) trim();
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
  coin: { label: 'Coin sprite', cat: 'Cutouts', A: [46, 0.9, 0.95], B: [52, 0.45, 1], cutout: true, tile: false, bevel: 0, grain: 0.15, lum: 1.4,
    make() { return (u, v, o) => { const x = u - 0.5, y = v - 0.5, r = Math.hypot(x, y) / 0.44; o.a = r < 1 ? 1 : 0; const rim = r > 0.78, mark = Math.abs(x) < 0.05 && Math.abs(y) < 0.2; o.h = rim ? 0.2 : 0.6; o.t = (rim ? 0.42 : 0.6) - (x + y) * 0.35 - (mark ? 0.2 : 0); o.m = x < -0.08 && y < -0.08 && r < 0.6 ? 0.7 : 0; }; } },
  heart: { label: 'Heart sprite', cat: 'Cutouts', A: [355, 0.9, 0.95], B: [350, 0.5, 1], cutout: true, tile: false, bevel: 0, grain: 0.15, lum: 1.4,
    make() { return (u, v, o) => { const x = Math.abs(u - 0.5) / 0.42, y = (0.42 - v) / 0.42, f = x * x + Math.pow(y * 1.1 - Math.sqrt(x) * 0.75, 2); o.a = f < 1 ? 1 : 0; o.h = 1 - f; o.t = 0.5 + 0.22 * (1 - f) - (v - 0.4) * 0.3; o.m = u < 0.42 && v < 0.36 && f < 0.5 ? 0.8 : 0; }; } },
  butterfly: { label: 'Butterfly sprite', cat: 'Cutouts', A: [40, 0.9, 1], B: [20, 0.9, 0.5], cutout: true, tile: false, bevel: 0, grain: 0.2, lum: 1.3,
    make() { return (u, v, o) => { const x = Math.abs(u - 0.5), y = v - 0.5, up = Math.hypot((x - 0.24) / 0.24, (y + 0.14) / 0.3), dn = Math.hypot((x - 0.17) / 0.17, (y - 0.24) / 0.2), body = x < 0.035 && Math.abs(y) < 0.3, d = Math.min(up, dn); o.a = d < 1 || body ? 1 : 0; o.h = body ? 1 : d > 0.72 ? 0.95 : 0.1; o.t = body ? 0.15 : d > 0.72 ? 0.3 : 0.62; o.m = !body && d < 0.3 ? 0.6 : 0; }; } },
  bird: { label: 'Small bird sprite', cat: 'Cutouts', A: [205, 0.45, 0.6], B: [30, 0.3, 0.95], cutout: true, tile: false, bevel: 0, grain: 0.25,
    make() { return (u, v, o) => { const body = Math.hypot((u - 0.46) / 0.3, (v - 0.56) / 0.22), head = Math.hypot((u - 0.72) / 0.15, (v - 0.34) / 0.15), beak = u > 0.84 && u < 0.99 && Math.abs(v - 0.36) < (0.99 - u) * 0.4, tail = u < 0.24 && Math.abs(v - 0.5 + (0.24 - u) * 0.6) < 0.07, leg = v > 0.74 && v < 0.96 && (Math.abs(u - 0.42) < 0.02 || Math.abs(u - 0.54) < 0.02), eye = Math.hypot(u - 0.76, v - 0.31) < 0.035;
      o.a = body < 1 || head < 1 || beak || tail || leg ? 1 : 0; o.h = beak || leg ? 1 : body < 1 && v > 0.58 ? 0.8 : 0.1; o.t = eye ? 0.05 : beak || leg ? 0.7 : 0.5 - (v - 0.5) * 0.35 + (body < 1 && v > 0.6 ? 0.2 : 0); o.m = 0; }; } },
  fish: { label: 'Fish sprite', cat: 'Cutouts', A: [18, 0.85, 0.95], B: [45, 0.3, 1], cutout: true, tile: false, bevel: 0, grain: 0.25, lum: 1.2,
    make() { return (u, v, o) => { const body = Math.hypot((u - 0.56) / 0.34, (v - 0.5) / 0.2), tail = u < 0.3 && Math.abs(v - 0.5) < (0.3 - u) * 0.9 + 0.02, fin = Math.abs(u - 0.55) < 0.1 && v < 0.34 && v > 0.22 + Math.abs(u - 0.55), eye = Math.hypot(u - 0.76, v - 0.45) < 0.035;
      o.a = body < 1 || tail || fin ? 1 : 0; o.h = v > 0.55 ? 0.9 : 0.15; o.t = eye ? 0.05 : 0.55 - (v - 0.5) * 0.5 + (Math.abs(fract(u * 7) - 0.5) < 0.12 && body < 0.9 ? -0.1 : 0); o.m = v < 0.42 && body < 0.6 ? 0.5 : 0; }; } },
  cobweb: { label: 'Cobweb', cat: 'Cutouts', A: [220, 0.08, 0.95], B: [220, 0.1, 0.7], cutout: true, tile: false, bevel: 0, grain: 0.1,
    make() { return (u, v, o) => { const r = Math.hypot(u, v), a = Math.atan2(v, u) / (Math.PI / 2), spoke = Math.abs(fract(a * 5 + 0.5) - 0.5) * r < 0.012, sag = r + 0.035 * Math.cos(a * 5 * TAU), ring = Math.abs(fract(sag * 5.5) - 0.5) < 0.05; o.a = r < 1.02 && (spoke || ring) ? 1 : 0; o.h = 0.3; o.t = 0.72; o.m = 0; }; } },
  pottery: { label: 'Painted pottery', cat: 'Fabric and decor', A: [18, 0.6, 0.62], B: [42, 0.35, 0.92], bevel: 0.1, grain: 0.5, tileV: false,
    make(c) { const s = c.seed; return (u, v, o) => { const n = fbm(u, v, 4 * c.ax, 4, 2, s), band = v > 0.28 && v < 0.44, zig = band && Math.abs(fract(u * 4 * c.ax) - 0.5) * 0.3 > Math.abs(v - 0.36) ; o.h = zig ? 1 : band ? 0.75 : 0.1 + n * 0.2; o.t = (zig ? 0.72 : band ? 0.3 : 0.5) + (n - 0.5) * 0.14 - sstep(0.75, 1, v) * 0.15; o.m = 0; }; } },
  hay: { label: 'Hay', cat: 'Fabric and decor', A: [44, 0.7, 0.78], B: [36, 0.6, 0.45], bevel: 0.5, grain: 1.2,
    make(c) { const s = c.seed, nx = cnt(14, c.sx); return (u, v, o) => { const a = fbm(u, v, nx, 2 * c.ay, 2, s), b = fbm(u, v, 3 * c.ax, 3 * c.ay, 2, s + 3), tie = Math.abs(fract(v * c.ay + 0.25) - 0.5) < 0.035; o.h = tie ? 1 : a; o.t = tie ? 0.25 : 0.5 + (a - 0.5) * 0.5 + (b - 0.5) * 0.2; o.m = 0; }; } },
};
Object.assign(MATERIALS, NEW);
const ANIM = { flame: { glow: 1 }, gem: { glow: 0.7 }, coin: { glow: 0.7 }, heart: { glow: 0.7 }, lantern: { glow: 1 }, skyline: { glow: 1 }, face: { glow: 0.35 } };
for (const [k, v] of Object.entries(ANIM)) MATERIALS[k].anim = v;
