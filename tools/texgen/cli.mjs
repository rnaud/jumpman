#!/usr/bin/env node
// Batch texture generation without a browser.
//   node tools/texgen/cli.mjs --style bk --material all --count 3 --out out/dir [--sheet] [--key value ...]
// Any generator parameter can be passed (--scale 2 --format ci4 --w 64 --h 32 --seed 5 ...).
import { generate, MATERIALS, STYLES, tmemBytes } from './texgen.js';
import zlib from 'node:zlib';
import fs from 'node:fs';
import path from 'node:path';

export function png(w, h, rgba) {
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) Buffer.from(rgba.buffer, rgba.byteOffset + y * w * 4, w * 4).copy(raw, y * (w * 4 + 1) + 1);
  const chunk = (t, d) => { const b = Buffer.alloc(12 + d.length); b.writeUInt32BE(d.length, 0); b.write(t, 4, 'latin1'); d.copy(b, 8); b.writeUInt32BE(zlib.crc32(b.subarray(4, 8 + d.length)), 8 + d.length); return b; };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 6;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const a = {}; const argv = process.argv.slice(2);
  for (let i = 0; i < argv.length; i++) if (argv[i].startsWith('--')) { const k = argv[i].slice(2), v = argv[i + 1]; if (v === undefined || v.startsWith('--')) a[k] = true; else { a[k] = isNaN(+v) ? (v === 'true' ? true : v === 'false' ? false : v) : +v; i++; } }
  const styles = a.style === 'all' ? Object.keys(STYLES) : [a.style || 'sm64'];
  const mats = !a.material || a.material === 'all' ? Object.keys(MATERIALS) : String(a.material).split(',');
  const count = a.count || 1, out = a.out || 'texgen-out', seed0 = a.seed || 1, sheet = a.sheet, normals = a.normal;
  for (const k of ['style', 'material', 'count', 'out', 'seed', 'sheet', 'normal']) delete a[k];
  for (const s of styles) if (!STYLES[s]) { console.error(`unknown style ${s}; one of ${Object.keys(STYLES)}`); process.exit(1); }
  for (const m of mats) if (!MATERIALS[m]) { console.error(`unknown material ${m}; one of ${Object.keys(MATERIALS)}`); process.exit(1); }
  fs.mkdirSync(out, { recursive: true });
  const manifest = [], tiles = [];
  for (const style of styles) for (const material of mats) for (let i = 0; i < count; i++) {
    const t = generate({ ...a, style, material, seed: seed0 + i });
    const name = `${style}_${material}_${seed0 + i}.png`;
    fs.writeFileSync(path.join(out, name), png(t.width, t.height, t.data));
    if (normals) fs.writeFileSync(path.join(out, name.replace('.png', '_n.png')), png(t.width, t.height, t.normal));
    manifest.push({ file: name, ...t.meta, tmem: tmemBytes(t.width, t.height, t.meta.format) });
    tiles.push(t);
  }
  fs.writeFileSync(path.join(out, 'manifest.json'), JSON.stringify(manifest, null, 1));
  if (sheet) { // contact sheet: each texture tiled 2x2 at 2x zoom
    const cell = 264, cols = Math.min(tiles.length, 10), rows = Math.ceil(tiles.length / cols);
    const S = new Uint8ClampedArray(cols * cell * rows * cell * 4).fill(255);
    tiles.forEach((t, n) => {
      const ox = (n % cols) * cell + 4, oy = Math.floor(n / cols) * cell + 4, z = 128 / Math.max(t.width, t.height);
      for (let y = 0; y < 256; y++) for (let x = 0; x < 256; x++) {
        const sx = Math.floor(x / z) % t.width, sy = Math.floor(y / z) % t.height, j = (sy * t.width + sx) * 4, k = ((oy + y) * cols * cell + ox + x) * 4;
        const al = t.data[j + 3] / 255;
        S[k] = t.data[j] * al + 255 * (1 - al); S[k + 1] = t.data[j + 1] * al; S[k + 2] = t.data[j + 2] * al + 255 * (1 - al); S[k + 3] = 255;
      }
    });
    fs.writeFileSync(path.join(out, 'sheet.png'), png(cols * cell, rows * cell, S));
  }
  console.log(`${manifest.length} textures -> ${out}`);
}
