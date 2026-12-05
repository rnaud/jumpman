// Monsters built the way the N64 games build them (see CHARACTERS.md, "Monsters"): 40 to 200 triangles, one lump
// that is mostly a face, with a few very simple things attached: flat wings, stick legs, a jaw, a stalk, a row of
// segments. Eyes are their own small texture on a bump of the body; teeth and spikes are real triangles.
import * as THREE from 'three';
import { box, at } from './assets.js';
import { hash } from './texgen.js';
import { loft, ball, place } from './characters.js';

const spike = (r, len, n = 3) => { const g = loft([[0, r], [len, 0.01]], n); g.userData.double = true; return g; }; // teeth, horns and spikes are open cones: 3 or 4 triangles

const knob = (k) => (n, d = 1) => (k && Number.isFinite(k[n]) ? k[n] : d);
const flat = (c) => ({ material: 'flatcolor', colorA: c }), eyeTex = (kind, body, iris) => ({ material: 'eye', kind, colorA: body, ...(iris ? { colorC: iris } : {}) });
const Y = new THREE.Vector3(0, 1, 0);
/** An eye: a shallow bump carrying the eye texture, facing +z. The texture's border is the body colour, so the bump's rim melts into the body. */
function eye(r, mirror, tall = 1, depth = 0.45) { const g = ball(r, r * tall, r * depth, 6, 2), p = g.attributes.position, uv = g.attributes.uv; for (let i = 0; i < p.count; i++) { const u = p.getX(i) / (2 * r) + 0.5; uv.setXY(i, mirror ? 1 - u : u, p.getY(i) / (2 * r * tall) + 0.5); } return g; }
/** Stand a +z-facing piece on a ball of radius R centred on c, at a compass angle and an elevation. */
function on(g, yaw, pitch, R, c = [0, 0, 0]) { g.rotateX(-pitch); g.rotateY(yaw); return g.translate(c[0] + R * Math.sin(yaw) * Math.cos(pitch), c[1] + R * Math.sin(pitch), c[2] + R * Math.cos(yaw) * Math.cos(pitch)); }
/** A tapering stick between two points. */
function rod(a, b, r0, r1, n = 3) { const d = new THREE.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]), len = d.length(), g = loft([[0, r0], [len, r1]], n); g.userData.double = true; g.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(Y, d.normalize())); return g.translate(a[0], a[1], a[2]); }
/** A flat shape from a list of [x, y] points (a fan from the first), in the x-y plane. Drawn two-sided. */
function fan(pts, mirror) { const P = [], U = [], xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]), x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys); for (let i = 1; i < pts.length - 1; i++) for (const [x, y] of [pts[0], pts[i], pts[i + 1]]) { P.push(mirror ? -x : x, y, 0); U.push((x - x0) / (x1 - x0), (y - y0) / (y1 - y0)); } const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2)); g.computeVertexNormals(); return g; }
const flap = (rate, amp, phase = 0, axis = 'z') => ({ axis, amp, phase, rate, always: true });
/** A ball cut into two jaws with a ring of teeth, mouth facing +z, hinge at the back. Returns pieces { g, slot: 'skin' | 'in' | 'tooth', top }. */
function jaws(r, teeth, gape, n = 6) {
  const out = [], half = (s) => loft([[0, r], [s * r * 0.5, r * 0.87], [s * r * 0.87, r * 0.5], [s * r, 0.01]].sort((a, b) => a[0] - b[0]), n);
  for (const s of [1, -1]) {
    out.push({ g: half(s), slot: 'skin', top: s > 0 }, { g: loft(s > 0 ? [[0, 0.01], [0, r]] : [[0, r], [0, 0.01]], n), slot: 'in', top: s > 0 });
    for (let i = 0; i < teeth; i++) { const a = ((i + 0.5) / teeth - 0.5) * 2.3, t = spike(r * 0.13, r * 0.3, 3); if (s > 0) t.rotateX(Math.PI); out.push({ g: t.translate(Math.sin(a) * r * 0.9, 0, Math.cos(a) * r * 0.9), slot: 'tooth', top: s > 0 }); }
  }
  for (const p of out) if (p.top) { p.g.translate(0, 0, r * 0.85); p.g.rotateX(-gape); p.g.translate(0, 0, -r * 0.85); } // the upper jaw is built open; the chomp swings it shut and back
  return out;
}

const SIZE = ['size', 'Size', 0.5, 2, 0.02, 1];
export const MONSTERS = {
  ghost: { label: 'Ghost (one lump with a face)', tall: 1.5, slots: [flat([0.94, 0.95, 1]), eyeTex(2, [0.94, 0.95, 1], [0.15, 0.2, 0.7]), { material: 'mouth', kind: 2, colorA: [0.94, 0.95, 1], colorC: [0.5, 0.1, 0.2] }],
    tweaks: [SIZE, ['fat', 'Girth', 0.6, 1.6, 0.02, 1], ['eyes', 'Eye size', 0.5, 1.8, 0.02, 1], ['tail', 'Tail', 0, 2, 0.05, 1]],
    build: (seed, _s, k) => { // Boo: 62 triangles, a ball whose only detail is the painted face
      const t = knob(k), r = 0.42 * t('size') * (0.95 + hash(1, 9, seed) * 0.1), w = t('fat'), c = [0, 0.75 + r, 0], parts = [], B = { bob: true };
      parts.push({ ...B, slot: 0, geometry: at(loft([[-r * (1 + 0.5 * t('tail')), 0.01, 0.01, -r * 0.5], [-r * 0.8, r * 0.5 * w, r * 0.5, -r * 0.15, 0, 0.12], [-r * 0.3, r * 0.95 * w, r * 0.92], [r * 0.25, r * w, r * 0.97], [r * 0.7, r * 0.7 * w, r * 0.68], [r, 0.01]], 8), ...c) });
      for (const s of [-1, 1]) { parts.push({ ...B, slot: 1, geometry: on(eye(r * 0.26 * t('eyes'), s > 0, 1.2), s * 0.42, 0.3, r * 0.88, c) }); parts.push({ ...B, slot: 0, geometry: at(place(ball(r * 0.13, r * 0.3, r * 0.13, 4, 2), 0, 0, 0, s * 1.0), s * r * (0.85 * w + 0.15), c[1] - r * 0.05, r * 0.25) }); } // stubby arms
      parts.push({ ...B, slot: 2, geometry: on(eye(r * 0.4, false, 0.55, 0.3), 0, -0.3, r * 0.86, c) });
      return parts;
    } },
  chomper: { label: 'Chomper (a ball that is all jaw)', tall: 1.1, slots: [flat([0.2, 0.15, 0.35]), flat([0.75, 0.1, 0.15]), flat([1, 1, 0.92]), eyeTex(0, [0.2, 0.15, 0.35], [0.9, 0.5, 0.05])],
    tweaks: [SIZE, ['gape', 'Jaw opening', 0.1, 1, 0.02, 0.45], ['teeth', 'Teeth', 3, 11, 1, 7], ['eyes', 'Eye size', 0.5, 1.8, 0.02, 1]],
    build: (seed, _s, k) => { // Chain Chomp: 138 triangles; the teeth are triangles, the eye is a texture
      const t = knob(k), r = 0.5 * t('size') * (0.95 + hash(1, 9, seed) * 0.1), gape = t('gape', 0.45), cy = r * 1.05, parts = [], hinge = [0, cy, -r * 0.85], top = { pivot: hinge, anim: flap(1.3, gape * 0.8, 0, 'x') }, slot = { skin: 0, in: 1, tooth: 2 };
      for (const p of jaws(r, Math.round(t('teeth', 7)), gape * 0.9)) parts.push({ ...(p.top ? top : { pivot: [0, 0, 0], anim: { axis: 'z', amp: 0.06, phase: 0 } }), slot: slot[p.slot], double: p.slot === 'in', geometry: at(p.g, 0, cy, 0) });
      for (const s of [-1, 1]) { const e = on(eye(r * 0.27 * t('eyes'), s > 0, 1.15), s * 0.5, 0.95, r * 0.93); e.translate(0, 0, r * 0.85); e.rotateX(-gape * 0.9); e.translate(0, 0, -r * 0.85); parts.push({ ...top, slot: 3, geometry: at(e, 0, cy, 0) }); }
      return parts;
    } },
  spider: { label: 'Spider (small body, stick legs)', tall: 0.8, slots: [{ material: 'fur', colorA: [0.25, 0.2, 0.3] }, { material: 'stripes', colorA: [0.9, 0.75, 0.1], colorB: [0.1, 0.08, 0.1] }, eyeTex(0, [0.25, 0.2, 0.3], [0.8, 0.1, 0.1]), { material: 'spots', colorA: [0.6, 0.15, 0.2], colorB: [0.95, 0.85, 0.3] }],
    tweaks: [SIZE, ['legs', 'Pairs of legs', 2, 4, 1, 4], ['reach', 'Leg length', 0.5, 2, 0.02, 1], ['abdomen', 'Abdomen', 0.4, 2, 0.02, 1], ['eyes', 'Eye size', 0.5, 2, 0.02, 1]],
    build: (seed, _s, k) => { // Scuttlebug 76 triangles, Tektite 116, Skulltula 139: the legs are 2 to 6 triangles each
      const t = knob(k), sz = t('size'), r = 0.2 * sz, h = 0.42 * sz * Math.sqrt(t('reach')), n = Math.round(t('legs', 4)), reach = 0.62 * sz * t('reach'), ab = r * 1.5 * t('abdomen'), parts = [], B = { pivot: [0, 0, 0], anim: { axis: 'z', amp: 0.05, phase: 0 } };
      parts.push({ ...B, slot: 0, geometry: at(ball(r * 1.05, r * 0.85, r, 6, 3), 0, h, r * 0.5) });
      parts.push({ ...B, slot: 3, geometry: at(loft([[-ab * 0.8, 0.01], [-ab * 0.5, ab * 0.7], [0, ab * 0.95, ab], [ab * 0.5, ab * 0.6], [ab * 0.75, 0.01]], 6).rotateX(-1.2), 0, h + ab * 0.25, -ab * 0.75) }); // abdomen, tilted up
      for (const s of [-1, 1]) {
        parts.push({ ...B, slot: 2, geometry: on(eye(r * 0.42 * t('eyes'), s > 0), s * 0.5, 0.25, r * 0.85, [0, h, r * 0.5]) });
        parts.push({ ...B, slot: 1, geometry: at(place(spike(r * 0.12, r * 0.5, 3), 0, 0, 0, 0, 2.2), s * r * 0.3, h - r * 0.3, r * 1.3) }); // fangs
        for (let i = 0; i < n; i++) { const a = ((i + 0.5) / n - 0.5) * 2.2, dx = s * Math.cos(a), dz = Math.sin(a) * -1, hip = [dx * r * 0.7, h, r * 0.4 + dz * r * 0.7], knee = [dx * reach * 0.55, h + reach * 0.45, r * 0.4 + dz * reach * 0.55], foot = [dx * reach, 0, r * 0.4 + dz * reach];
          const leg = { pivot: hip, anim: { axis: 'z', amp: 0.22, phase: (i + (s > 0 ? 0 : 1)) * Math.PI } };
          parts.push({ ...leg, slot: 1, geometry: rod(hip, knee, r * 0.16, r * 0.11) }, { ...leg, slot: 1, geometry: rod(knee, foot, r * 0.11, r * 0.03) }); }
      }
      return parts;
    } },
  bat: { label: 'Bat (body and two flat wings)', tall: 1.9, slots: [{ material: 'fur', colorA: [0.3, 0.2, 0.5] }, { material: 'scales', colorA: [0.45, 0.25, 0.6], colorB: [0.2, 0.1, 0.3] }, eyeTex(2, [0.3, 0.2, 0.5], [0.9, 0.8, 0.1]), flat([1, 1, 0.92])],
    tweaks: [SIZE, ['span', 'Wing span', 0.5, 2, 0.02, 1], ['ears', 'Ears', 0, 2.5, 0.05, 1], ['eyes', 'Eye size', 0.5, 2, 0.02, 1]],
    build: (seed, _s, k) => { // Keese 37 triangles, Swoop 50: the wings are flat cards with the membrane painted on
      const t = knob(k), sz = t('size'), r = 0.2 * sz, c = [0, 0.95 + r, 0], span = 0.75 * sz * t('span'), parts = [], B = { bob: true };
      parts.push({ ...B, slot: 0, geometry: at(loft([[-r * 1.5, 0.01], [-r * 0.9, r * 0.6, r * 0.55], [0, r, r * 0.95], [r * 0.7, r * 0.75], [r, 0.01]], 6), ...c) });
      for (const s of [-1, 1]) {
        parts.push({ ...B, slot: 2, geometry: on(eye(r * 0.36 * t('eyes'), s > 0), s * 0.5, 0.2, r * 0.9, c) });
        if (t('ears') > 0) parts.push({ ...B, slot: 0, geometry: at(place(spike(r * 0.3, r * 0.9 * t('ears'), 3), 0, 0, 0, -s * 0.35), s * r * 0.5, c[1] + r * 0.6, 0) });
        parts.push({ ...B, slot: 3, geometry: at(place(spike(r * 0.08, r * 0.3, 3), 0, 0, 0, 0, Math.PI), s * r * 0.22, c[1] - r * 0.35, r * 0.85) }); // fangs
        parts.push({ ...B, slot: 1, double: true, pivot: [s * r * 0.6, c[1], 0], anim: flap(2.2, 0.7, s > 0 ? 0 : Math.PI), geometry: at(fan([[0, r * 0.5], [span, r * 1.6], [span * 0.82, -r * 0.2], [span * 0.62, r * 0.25], [span * 0.45, -r * 0.7], [span * 0.25, -r * 0.1], [0, -r * 0.9]], s < 0), s * r * 0.6, c[1], 0) });
      }
      return parts;
    } },
  plant: { label: 'Biting plant (stalk, leaves, jaws)', tall: 1.6, still: true, slots: [{ material: 'spots', colorA: [0.85, 0.15, 0.12], colorB: [1, 1, 0.95] }, flat([0.55, 0.05, 0.15]), flat([1, 1, 0.92]), flat([0.2, 0.6, 0.2]), { material: 'leaves', colorA: [0.2, 0.6, 0.2] }],
    tweaks: [SIZE, ['stalk', 'Stalk height', 0.4, 2, 0.02, 1], ['head', 'Head size', 0.5, 2, 0.02, 1], ['gape', 'Jaw opening', 0.1, 1, 0.02, 0.5], ['leaves', 'Leaves', 0, 6, 1, 3], ['teeth', 'Teeth', 3, 9, 1, 5]],
    build: (seed, _s, k) => { // Piranha Plant 137 triangles, Deku Baba 50: a tube, a few flat leaves, a head that is two half balls
      const t = knob(k), sz = t('size'), h = 0.9 * sz * t('stalk'), r = 0.3 * sz * t('head'), sr = 0.06 * sz, gape = t('gape', 0.5), parts = [], tilt = -0.5, c = [0, h + r * 0.5, h * 0.2];
      parts.push({ slot: 3, geometry: loft([[-0.001, 0.01], [0, sr * 1.3], [h * 0.35, sr, sr, -h * 0.1], [h * 0.7, sr * 0.9, sr * 0.9, h * 0.02], [h + r * 0.2, sr * 0.9, sr * 0.9, h * 0.17]], 5) });
      const n = Math.round(t('leaves', 3)); for (let i = 0; i < n; i++) parts.push({ slot: 3, double: true, geometry: fan([[0, 0], [0.16 * sz, 0.12 * sz], [0.2 * sz, 0.42 * sz], [0, 0.6 * sz], [-0.2 * sz, 0.42 * sz], [-0.16 * sz, 0.12 * sz]]).rotateX(1.15).rotateY((i / n) * Math.PI * 2 + 0.6) });
      const T = (g) => g.rotateX(tilt).translate(...c), hinge = new THREE.Vector3(0, 0, -r * 0.85).applyAxisAngle(new THREE.Vector3(1, 0, 0), tilt), slot = { skin: 0, in: 1, tooth: 2 };
      for (const p of jaws(r, Math.round(t('teeth', 5)), gape * 0.9)) parts.push({ pivot: [c[0] + hinge.x, c[1] + hinge.y, c[2] + hinge.z], anim: flap(1.2, gape * 0.45, p.top ? 0 : Math.PI, 'x'), slot: slot[p.slot], double: p.slot === 'in', geometry: T(p.g) });
      return parts;
    } },
  block: { label: 'Stone face (a block with a painted face)', tall: 1.5, still: true, slots: [{ material: 'rock', colorA: [0.5, 0.55, 0.65] }, { material: 'visage', seed: 2, colorA: [0.5, 0.55, 0.65], colorC: [0.5, 0.05, 0.05] }, { material: 'blocks', colorA: [0.4, 0.44, 0.55] }],
    tweaks: [SIZE, ['wide', 'Width', 0.5, 2, 0.02, 1], ['spikes', 'Spikes', 0, 5, 1, 3]],
    build: (seed, _s, k) => { // Thwomp: 44 triangles. The face is entirely the texture
      const t = knob(k), sz = t('size'), w = 1.0 * sz * t('wide'), h = 1.2 * sz, d = 0.7 * sz, parts = [], y0 = 0.25, B = { bob: true };
      parts.push({ ...B, slot: 0, geometry: at(loft([[0, 0.01], [0.001, 0.62], [h * 0.1, 0.7071], [h * 0.9, 0.7071], [h * 0.999, 0.62], [h, 0.01]], 4).rotateY(Math.PI / 4).scale(w, 1, d), 0, y0, 0) }); // a 4-sided loft turned 45 degrees is a bevelled block
      const face = new THREE.PlaneGeometry(w * 0.9, h * 0.8).toNonIndexed(); parts.push({ ...B, slot: 1, double: true, geometry: at(face, 0, y0 + h * 0.5, d * 0.5 + 0.003) });
      const n = Math.round(t('spikes', 3)); for (let i = 0; i < n; i++) for (const s of [-1, 1]) parts.push({ ...B, slot: 2, geometry: at(place(spike(h * 0.08, h * 0.16, 4), 0, 0, 0, -s * Math.PI / 2), s * w * 0.5, y0 + h * ((i + 0.5) / n) * 0.8 + h * 0.1, 0) });
      return parts;
    } },
  worm: { label: 'Caterpillar (a head and a row of segments)', tall: 0.9, slots: [flat([0.95, 0.8, 0.15]), { material: 'spots', colorA: [0.95, 0.8, 0.15], colorB: [0.85, 0.3, 0.1] }, eyeTex(0, [0.95, 0.8, 0.15], [0.15, 0.3, 0.7]), flat([0.8, 0.15, 0.12]), flat([0.85, 0.3, 0.1])],
    tweaks: [SIZE, ['segments', 'Segments', 1, 8, 1, 4], ['head', 'Head size', 0.6, 1.8, 0.02, 1], ['eyes', 'Eye size', 0.5, 2, 0.02, 1], ['feet', 'Feet', 0, 2, 0.05, 1]],
    build: (seed, _s, k) => { // Wiggler: a 146-triangle head and identical body balls, each with two shoes
      const t = knob(k), sz = t('size'), r = 0.24 * sz, hr = r * 1.25 * t('head'), n = Math.round(t('segments', 4)), fr = r * 0.4 * t('feet'), parts = [];
      const shoes = (z, y, ph) => { if (fr > 0.001) for (const s of [-1, 1]) parts.push({ slot: 3, pivot: [s * r * 0.55, y, z], anim: { axis: 'x', amp: 0.6, phase: ph + (s > 0 ? 0 : Math.PI) }, geometry: at(ball(fr * 0.6, fr * 0.55, fr, 5, 2), s * r * 0.55, fr * 0.55, z + fr * 0.2) }); };
      for (let i = 1; i <= n; i++) { const z = -hr * 0.6 - (i - 0.5) * r * 1.5, sway = { pivot: [0, fr + r, z], anim: { axis: 'z', amp: 0.16, phase: i * 0.9 } }; parts.push({ ...sway, slot: 1, geometry: at(ball(r, r * 0.95, r, 6, 2), 0, fr + r * 0.95, z) }); shoes(z, fr + r * 0.5, i * 0.9); }
      const c = [0, fr + hr * 1.1, 0], H = { pivot: [0, fr + hr * 0.3, 0], anim: { axis: 'z', amp: 0.08, phase: 0 } };
      parts.push({ ...H, slot: 0, geometry: at(ball(hr, hr * 0.95, hr, 8, 3), ...c) });
      for (const s of [-1, 1]) { parts.push({ ...H, slot: 2, geometry: on(eye(hr * 0.36 * t('eyes'), s > 0, 1.25), s * 0.42, 0.3, hr * 0.9, c) }); parts.push({ ...H, slot: 4, geometry: at(place(spike(hr * 0.06, hr * 0.5, 3), 0, 0, 0, -s * 0.4), s * hr * 0.3, c[1] + hr * 0.85, 0) }); }
      parts.push({ ...H, slot: 4, geometry: on(ball(hr * 0.2, hr * 0.16, hr * 0.16, 5, 2), 0, -0.1, hr * 0.98, c) }); // nose
      shoes(0, fr + hr * 0.5, 0);
      return parts;
    } },
  beetle: { label: 'Spiked beetle (a shell on four feet)', tall: 0.7, slots: [flat([0.85, 0.12, 0.1]), flat([1, 0.95, 0.8]), { material: 'skin', colorA: [0.95, 0.7, 0.2] }, eyeTex(2, [0.95, 0.7, 0.2], [0.1, 0.1, 0.1]), flat([0.9, 0.9, 0.85])],
    tweaks: [SIZE, ['spikes', 'Spikes', 0, 9, 1, 5], ['dome', 'Shell height', 0.5, 2, 0.02, 1], ['head', 'Head size', 0.5, 1.8, 0.02, 1]],
    build: (seed, _s, k) => { // Spiny: 153 triangles, not one of them textured
      const t = knob(k), sz = t('size'), r = 0.4 * sz, dome = r * 0.75 * t('dome'), fy = 0.14 * sz, hr = r * 0.42 * t('head'), parts = [], B = { pivot: [0, fy, 0], anim: { axis: 'z', amp: 0.06, phase: 0 } };
      parts.push({ ...B, slot: 0, geometry: at(loft([[0, r * 0.95], [dome * 0.5, r * 0.85], [dome * 0.85, r * 0.5], [dome, 0.01]], 8), 0, fy, 0) });
      parts.push({ ...B, slot: 4, geometry: at(loft([[-fy * 0.3, 0.01], [-fy * 0.3 + 0.001, r * 0.8], [0, r * 1.06], [fy * 0.25, r * 0.86]], 8), 0, fy, 0) }); // rim and belly: the top edge ends inside the dome
      const n = Math.round(t('spikes', 5)); for (let i = 0; i < n; i++) { const a = i ? ((i - 1) / Math.max(1, n - 1)) * Math.PI * 2 : 0, p = i ? 0.6 : Math.PI / 2, g = spike(r * 0.16, r * 0.4, 4); g.rotateX(Math.PI / 2 - p); g.rotateY(a + 0.5); parts.push({ ...B, slot: 1, geometry: g.translate(Math.sin(a + 0.5) * Math.cos(p) * r * 0.6, fy + dome * (0.45 + 0.5 * Math.sin(p)), Math.cos(a + 0.5) * Math.cos(p) * r * 0.6) }); }
      const c = [0, fy + hr * 0.6, r * 0.9]; parts.push({ ...B, slot: 2, geometry: at(ball(hr, hr * 0.9, hr, 6, 3), ...c) });
      for (const s of [-1, 1]) { parts.push({ ...B, slot: 3, geometry: on(eye(hr * 0.45, s > 0), s * 0.5, 0.25, hr * 0.85, c) });
        for (const z of [-1, 1]) parts.push({ slot: 2, pivot: [s * r * 0.6, fy, z * r * 0.5], anim: { axis: 'x', amp: 0.6, phase: (s * z > 0 ? 0 : Math.PI) }, geometry: at(ball(r * 0.2, fy * 0.6, r * 0.26, 5, 2), s * r * 0.6, fy * 0.6, z * r * 0.5) }); }
      return parts;
    } },
};
for (const c of Object.values(MONSTERS)) { c.character = true; c.enemy = true; c.view = [[1.6, 1.3, 3.2], [0, 0.75, 0]]; }
