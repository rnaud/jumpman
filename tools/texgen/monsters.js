// Monsters built the way the N64 games build them (see CHARACTERS.md, "Monsters"): 40 to 200 triangles, one lump
// that is mostly a face, with a few very simple things attached: flat wings, stick legs, a jaw, a stalk, a row of
// segments. Eyes are their own small texture on a bump of the body; teeth and spikes are real triangles.
// Each monster is a small tree of joints with its own animations (anim.js, "creatures"; ANIMATION.md) and its own way of
// behaving in the worlds (`ai`, see app.js): what it does is what tells it apart, as in the games.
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


const { sin, cos, abs, max, min, PI } = Math, TAU = PI * 2;
const cl = (v, a = 0, b = 1) => max(a, min(b, v)), ks = (t, a, b) => { const x = cl((t - a) / (b - a)); return x * x * (3 - 2 * x); }, bp = (t, a, b) => sin(PI * cl((t - a) / (b - a))), fr = (x) => x - Math.floor(x);
/** Animations every monster has: knocked back, and beaten. node: the joint that carries the body. */
const HIT = (node = 'body') => ({ label: 'Hit', dur: 0.4, fn(n, t) { const a = bp(t, 0, 0.4), b = n(node); b.z -= 0.12 * a; b.rx -= 0.45 * a; b.sy *= 1 - 0.2 * bp(t, 0, 0.2); b.rz += 0.15 * sin(t * 40) * a; } });
const DIE = (node = 'body', air) => ({ label: 'Beaten', dur: 0.9, fn(n, t, c) { const a = ks(t, 0, 0.5), b = n(node); b.rz += 1.5 * a; b.ry += 6 * a; b.s *= 1 - 0.85 * ks(t, 0.45, 0.9); b.y += 0.25 * bp(t, 0, 0.5) - (air ? 0.5 * ks(t, 0.3, 0.9) : 0); c.P.gr = 0; } });
const rigOf = (H, nodes, clips, loose) => ({ H, nodes: Object.fromEntries(Object.entries(nodes).map(([k, v]) => [k, typeof v[0] === 'string' || v[0] === null ? v : [k === 'root' ? null : 'root', ...v]])), clips, loose });
const done = (parts, rig) => { parts.rig = rig; return parts; };

const SIZE = ['size', 'Size', 0.5, 2, 0.02, 1];
export const MONSTERS = {
  ghost: { label: 'Ghost (one lump with a face)', tall: 1.5, ai: 'fader', slots: [flat([0.94, 0.95, 1]), eyeTex(2, [0.94, 0.95, 1], [0.15, 0.2, 0.7]), { material: 'mouth', kind: 2, colorA: [0.94, 0.95, 1], colorC: [0.5, 0.1, 0.2] }],
    tweaks: [SIZE, ['fat', 'Girth', 0.6, 1.6, 0.02, 1], ['eyes', 'Eye size', 0.5, 1.8, 0.02, 1], ['tail', 'Tail', 0, 2, 0.05, 1]],
    build: (seed, _s, k) => { // Boo: 62 triangles, a ball whose only detail is the painted face
      const t = knob(k), r = 0.42 * t('size') * (0.95 + hash(1, 9, seed) * 0.1), w = t('fat'), c = [0, 0.75 + r, 0], parts = [];
      parts.push({ slot: 0, geometry: at(loft([[-r * (1 + 0.5 * t('tail')), 0.01, 0.01, -r * 0.5], [-r * 0.8, r * 0.5 * w, r * 0.5, -r * 0.15, 0, 0.12], [-r * 0.3, r * 0.95 * w, r * 0.92], [r * 0.25, r * w, r * 0.97], [r * 0.7, r * 0.7 * w, r * 0.68], [r, 0.01]], 8), ...c) });
      for (const s of [-1, 1]) { parts.push({ slot: 1, geometry: on(eye(r * 0.26 * t('eyes'), s > 0, 1.2), s * 0.42, 0.3, r * 0.88, c) }); parts.push({ bone: s > 0 ? 'armR' : 'armL', slot: 0, geometry: at(place(ball(r * 0.13, r * 0.3, r * 0.13, 4, 2), 0, 0, 0, s * 1.0), s * r * (0.85 * w + 0.15), c[1] - r * 0.05, r * 0.25) }); } // stubby arms
      parts.push({ slot: 2, geometry: on(eye(r * 0.4, false, 0.55, 0.3), 0, -0.3, r * 0.86, c) });
      const arms = (n, f) => { for (const s of [-1, 1]) f(n(s > 0 ? 'armR' : 'armL'), s); }, float = (n, t, a = 1) => { const b = n('body'); b.y += 0.035 * a * sin(t * 2.5); b.rz += 0.06 * a * sin(t * 1.3); };
      return done(parts, rigOf(c[1] + r, { root: [0, 0, 0], body: c, armR: ['body', r * 0.8 * w, c[1] + r * 0.1, r * 0.2], armL: ['body', -r * 0.8 * w, c[1] + r * 0.1, r * 0.2] }, {
        idle: { label: 'Float', fn(n, t, c) { c.P.gr = 0; float(n, t); arms(n, (a, s) => { a.rz = s * 0.2 * sin(t * 2.5 + 1); }); } },
        move: { label: 'Drift after you', move: 1, fn(n, t, c) { c.P.gr = 0; float(n, t, 0.6); n('body').rx = 0.3; arms(n, (a) => { a.rx = 0.8; }); } },
        attack: { label: 'Pounce', dur: 0.7, fn(n, t, c) { c.P.gr = 0; const a = bp(t, 0, 0.7), b = n('body'); b.s = 1 + 0.2 * a; b.z = 0.14 * a; b.rx = 0.2 * a; arms(n, (m, s) => { m.rz = s * 1.6 * a; }); } },
        hide: { label: 'Hide its face (when you look at it)', fn(n, t, c) { c.P.gr = 0; c.P.armour = 1; c.P.hot = -1; const b = n('body'); b.s = 0.85; b.rx = 0.3; b.y = -0.04 + 0.01 * sin(t * 30); arms(n, (m, s) => { m.rx = -1.5; m.ry = -s * 0.9; m.z = 0.04; }); } },
        hit: HIT(), die: DIE('body', true) }));
    } },
  chomper: { label: 'Chomper (a ball that is all jaw)', tall: 1.1, ai: 'charger', slots: [flat([0.2, 0.15, 0.35]), flat([0.75, 0.1, 0.15]), flat([1, 1, 0.92]), eyeTex(0, [0.2, 0.15, 0.35], [0.9, 0.5, 0.05])],
    tweaks: [SIZE, ['gape', 'Jaw opening', 0.1, 1, 0.02, 0.45], ['teeth', 'Teeth', 3, 11, 1, 7], ['eyes', 'Eye size', 0.5, 1.8, 0.02, 1]],
    build: (seed, _s, k) => { // Chain Chomp: 138 triangles; the teeth are triangles, the eye is a texture
      const t = knob(k), r = 0.5 * t('size') * (0.95 + hash(1, 9, seed) * 0.1), gape = t('gape', 0.45), cy = r * 1.05, parts = [], slot = { skin: 0, in: 1, tooth: 2 }, G = gape * 0.9;
      for (const p of jaws(r, Math.round(t('teeth', 7)), G)) parts.push({ bone: p.top ? 'top' : 'body', slot: slot[p.slot], double: p.slot === 'in', geometry: at(p.g, 0, cy, 0) });
      for (const s of [-1, 1]) { const e = on(eye(r * 0.27 * t('eyes'), s > 0, 1.15), s * 0.5, 0.95, r * 0.93); e.translate(0, 0, r * 0.85); e.rotateX(-G); e.translate(0, 0, -r * 0.85); parts.push({ bone: 'top', slot: 3, geometry: at(e, 0, cy, 0) }); }
      const chomp = (n, t, f, lo = 0, hi = 1) => { n('top').rx = G * (lo + (hi - lo) * (0.5 + 0.5 * sin(t * f))); };
      return done(parts, rigOf(r * 2.2, { root: [0, 0, 0], body: [0, cy, 0], top: ['body', 0, cy, -r * 0.85] }, {
        idle: { label: 'Chew', fn(n, t) { chomp(n, t, 3, 0.1, 0.9); n('body').y = 0.02 * abs(sin(t * 1.5)); n('body').ry = 0.25 * sin(t * 0.8); } },
        move: { label: 'Bounce along', move: 1, fn(n, t, c) { chomp(n, c.ph, 14); n('body').y = 0.12 * abs(sin(c.ph * 7)); n('body').rx = 0.1; } },
        windup: { label: 'Rear back', dur: 0.6, fn(n, t) { const a = ks(t, 0, 0.35), b = n('body'); b.rx = -0.4 * a; b.z = -0.1 * a; n('top').rx = -0.35 * a; b.rz = 0.05 * sin(t * 45) * a; b.s = 1 + 0.08 * a; } },
        lunge: { label: 'Lunge', move: 1, fn(n, t) { chomp(n, t, 24); const b = n('body'); b.rx = 0.3; b.sz = 1.15; b.y = 0.05 * abs(sin(t * 20)); } },
        dizzy: { label: 'Dizzy (after it misses)', fn(n, t, c) { c.P.hot = -1; const b = n('body'); b.rz = 0.25 * sin(t * 3); b.ry = 0.6 * sin(t * 2); n('top').rx = G * 0.15; b.y = 0.01; } },
        hit: HIT(), die: DIE() }));
    } },
  spider: { label: 'Spider (small body, stick legs)', tall: 0.8, ai: 'hopper', slots: [{ material: 'fur', colorA: [0.25, 0.2, 0.3] }, { material: 'stripes', colorA: [0.9, 0.75, 0.1], colorB: [0.1, 0.08, 0.1] }, eyeTex(0, [0.25, 0.2, 0.3], [0.8, 0.1, 0.1]), { material: 'spots', colorA: [0.6, 0.15, 0.2], colorB: [0.95, 0.85, 0.3] }],
    tweaks: [SIZE, ['legs', 'Pairs of legs', 2, 4, 1, 4], ['reach', 'Leg length', 0.5, 2, 0.02, 1], ['abdomen', 'Abdomen', 0.4, 2, 0.02, 1], ['eyes', 'Eye size', 0.5, 2, 0.02, 1]],
    build: (seed, _s, k) => { // Scuttlebug 76 triangles, Tektite 116, Skulltula 139: the legs are 2 to 6 triangles each
      const t = knob(k), sz = t('size'), r = 0.2 * sz, h = 0.42 * sz * Math.sqrt(t('reach')), n = Math.round(t('legs', 4)), reach = 0.62 * sz * t('reach'), ab = r * 1.5 * t('abdomen'), parts = [], nodes = { root: [0, 0, 0], body: [0, h, r * 0.4] }, legs = [];
      parts.push({ slot: 0, geometry: at(ball(r * 1.05, r * 0.85, r, 6, 3), 0, h, r * 0.5) });
      parts.push({ slot: 3, geometry: at(loft([[-ab * 0.8, 0.01], [-ab * 0.5, ab * 0.7], [0, ab * 0.95, ab], [ab * 0.5, ab * 0.6], [ab * 0.75, 0.01]], 6).rotateX(-1.2), 0, h + ab * 0.25, -ab * 0.75) }); // abdomen, tilted up
      for (const s of [-1, 1]) {
        parts.push({ slot: 2, geometry: on(eye(r * 0.42 * t('eyes'), s > 0), s * 0.5, 0.25, r * 0.85, [0, h, r * 0.5]) });
        parts.push({ slot: 1, geometry: at(place(spike(r * 0.12, r * 0.5, 3), 0, 0, 0, 0, 2.2), s * r * 0.3, h - r * 0.3, r * 1.3) }); // fangs
        for (let i = 0; i < n; i++) { const a = ((i + 0.5) / n - 0.5) * 2.2, dx = s * Math.cos(a), dz = Math.sin(a) * -1, hip = [dx * r * 0.7, h, r * 0.4 + dz * r * 0.7], knee = [dx * reach * 0.55, h + reach * 0.45, r * 0.4 + dz * reach * 0.55], foot = [dx * reach, 0, r * 0.4 + dz * reach], name = 'leg' + i + (s > 0 ? 'R' : 'L');
          nodes[name] = ['body', ...hip]; legs.push([name, s, i, (i + (s > 0 ? 0 : 1)) * PI]);
          parts.push({ bone: name, slot: 1, geometry: rod(hip, knee, r * 0.16, r * 0.11) }, { bone: name, slot: 1, geometry: rod(knee, foot, r * 0.11, r * 0.03) }); }
      }
      const H = h + reach * 0.45, L = (nd, f) => { for (const [name, s, i, ph] of legs) f(nd(name), s, i, ph); }, sink = (nd, a) => { nd('body').y = -(h * 0.45 * a) / H; L(nd, (m, s) => { m.rz = s * 0.42 * a; }); }; // the body sinks between its knees and the feet stay where they are
      return done(parts, rigOf(H, nodes, {
        idle: { label: 'Wait', fn(nd, t) { nd('body').y = 0.03 * sin(t * 2.2); L(nd, (m, s, i, ph) => { m.rz = s * 0.05 * sin(t * 2.2) + s * 0.25 * max(0, sin(t * 1.3 + ph * 1.7) - 0.9) * 10 * 0.1; }); } },
        move: { label: 'Scuttle', move: 1, fn(nd, t, c) { const w = c.ph * 9; nd('body').y = 0.02 * sin(w * 2); nd('body').rz = 0.04 * sin(w); L(nd, (m, s, i, ph) => { m.rz = s * 0.35 * max(0, sin(w + ph)); m.ry = 0.3 * cos(w + ph); }); } },
        crouch: { label: 'Gather itself', dur: 0.35, fn(nd, t) { sink(nd, ks(t, 0, 0.3)); } },
        jump: { label: 'Leap', fn(nd, t, c) { c.P.gr = 0; nd('body').rx = -0.25; nd('body').y = c.show ? 0.9 * abs(sin(t * 2.6)) : 0; L(nd, (m, s, i, ph) => { m.rz = -s * (0.45 + 0.08 * sin(t * 20 + ph)); }); } },
        land: { label: 'Land', dur: 0.3, fn(nd, t) { sink(nd, bp(t, -0.15, 0.3)); } },
        attack: { label: 'Rear up and strike', dur: 0.6, fn(nd, t) { const a = bp(t, 0, 0.6), st = ks(t, 0.3, 0.4) * (1 - ks(t, 0.45, 0.6)); nd('body').rx = -0.7 * a + 0.5 * st; L(nd, (m, s, i) => { if (i === 0) { m.rz = s * (1.1 * a - 0.9 * st); m.ry = -s * 0.4 * a; } }); } },
        hit: HIT(), die: { label: 'Beaten (on its back)', dur: 0.9, fn(nd, t, c) { const a = ks(t, 0, 0.35); c.P.gr = 2; nd('root').rz = PI * a; nd('root').y = 0.6 * bp(t, 0, 0.35); L(nd, (m, s, i, ph) => { m.rz = -s * (0.9 * a + 0.12 * sin(t * 25 + ph) * (1 - ks(t, 0.5, 0.9))); }); } } }));
    } },
  bat: { label: 'Bat (body and two flat wings)', tall: 1.9, ai: 'swooper', slots: [{ material: 'fur', colorA: [0.3, 0.2, 0.5] }, { material: 'scales', colorA: [0.45, 0.25, 0.6], colorB: [0.2, 0.1, 0.3] }, eyeTex(2, [0.3, 0.2, 0.5], [0.9, 0.8, 0.1]), flat([1, 1, 0.92])],
    tweaks: [SIZE, ['span', 'Wing span', 0.5, 2, 0.02, 1], ['ears', 'Ears', 0, 2.5, 0.05, 1], ['eyes', 'Eye size', 0.5, 2, 0.02, 1]],
    build: (seed, _s, k) => { // Keese 37 triangles, Swoop 50: the wings are flat cards with the membrane painted on
      const t = knob(k), sz = t('size'), r = 0.2 * sz, c = [0, 0.95 + r, 0], span = 0.75 * sz * t('span'), parts = [];
      parts.push({ slot: 0, geometry: at(loft([[-r * 1.5, 0.01], [-r * 0.9, r * 0.6, r * 0.55], [0, r, r * 0.95], [r * 0.7, r * 0.75], [r, 0.01]], 6), ...c) });
      for (const s of [-1, 1]) {
        parts.push({ slot: 2, geometry: on(eye(r * 0.36 * t('eyes'), s > 0), s * 0.5, 0.2, r * 0.9, c) });
        if (t('ears') > 0) parts.push({ slot: 0, geometry: at(place(spike(r * 0.3, r * 0.9 * t('ears'), 3), 0, 0, 0, -s * 0.35), s * r * 0.5, c[1] + r * 0.6, 0) });
        parts.push({ slot: 3, geometry: at(place(spike(r * 0.08, r * 0.3, 3), 0, 0, 0, 0, Math.PI), s * r * 0.22, c[1] - r * 0.35, r * 0.85) }); // fangs
        parts.push({ bone: s > 0 ? 'wingR' : 'wingL', slot: 1, double: true, geometry: at(fan([[0, r * 0.5], [span, r * 1.6], [span * 0.82, -r * 0.2], [span * 0.62, r * 0.25], [span * 0.45, -r * 0.7], [span * 0.25, -r * 0.1], [0, -r * 0.9]], s < 0), s * r * 0.6, c[1], 0) });
      }
      const wings = (n, f) => { n('wingR').rz = f(1); n('wingL').rz = -f(-1); }, air = (c) => { c.P.gr = 0; };
      return done(parts, rigOf(c[1] + r, { root: [0, 0, 0], body: c, wingR: ['body', r * 0.6, c[1], 0], wingL: ['body', -r * 0.6, c[1], 0] }, {
        idle: { label: 'Hover', fn(n, t, c) { air(c); wings(n, () => 0.7 * sin(t * 15)); n('body').y = -0.03 * sin(t * 15 + 0.6); } },
        move: { label: 'Fly', move: 1, fn(n, t, c) { air(c); wings(n, () => 0.8 * sin(t * 19)); n('body').y = -0.03 * sin(t * 19 + 0.6); n('body').rx = 0.3; } },
        swoop: { label: 'Swoop', fn(n, t, c) { air(c); wings(n, () => 0.95 + 0.08 * sin(t * 30)); n('body').rx = 1.0; n('body').rz = 0.1 * sin(t * 6); } },
        hang: { label: 'Hang asleep', fn(n, t, c) { air(c); c.P.hot = -1; n('body').rz = PI + 0.06 * sin(t * 1.4); n('body').y = 0.1; wings(n, () => -1.25 + 0.03 * sin(t * 1.4)); } },
        hit: HIT(), die: { label: 'Beaten', dur: 0.9, fn(n, t, c) { air(c); const a = ks(t, 0, 0.9); wings(n, () => 1.2); n('body').rx = 7 * a; n('body').y = 0.15 * bp(t, 0, 0.3) - 0.5 * a * a; n('body').s = 1 - 0.8 * ks(t, 0.6, 0.9); } } }));
    } },
  plant: { label: 'Biting plant (stalk, leaves, jaws)', tall: 1.6, still: true, ai: 'biter', slots: [{ material: 'spots', colorA: [0.85, 0.15, 0.12], colorB: [1, 1, 0.95] }, flat([0.55, 0.05, 0.15]), flat([1, 1, 0.92]), flat([0.2, 0.6, 0.2]), { material: 'leaves', colorA: [0.2, 0.6, 0.2] }],
    tweaks: [SIZE, ['stalk', 'Stalk height', 0.4, 2, 0.02, 1], ['head', 'Head size', 0.5, 2, 0.02, 1], ['gape', 'Jaw opening', 0.1, 1, 0.02, 0.5], ['leaves', 'Leaves', 0, 6, 1, 3], ['teeth', 'Teeth', 3, 9, 1, 5]],
    build: (seed, _s, k) => { // Piranha Plant 137 triangles, Deku Baba 50: a tube, a few flat leaves, a head that is two half balls
      const t = knob(k), sz = t('size'), h = 0.9 * sz * t('stalk'), r = 0.3 * sz * t('head'), sr = 0.06 * sz, gape = t('gape', 0.5), parts = [], tilt = -0.5, c = [0, h + r * 0.5, h * 0.2], G = gape * 0.9, H = h + r * 1.5;
      parts.push({ bone: 'stalk', slot: 3, geometry: loft([[-0.001, 0.01], [0, sr * 1.3], [h * 0.35, sr, sr, -h * 0.1], [h * 0.7, sr * 0.9, sr * 0.9, h * 0.02], [h + r * 0.2, sr * 0.9, sr * 0.9, h * 0.17]], 5) });
      const n = Math.round(t('leaves', 3)); for (let i = 0; i < n; i++) parts.push({ bone: 'root', slot: 3, double: true, geometry: fan([[0, 0], [0.16 * sz, 0.12 * sz], [0.2 * sz, 0.42 * sz], [0, 0.6 * sz], [-0.2 * sz, 0.42 * sz], [-0.16 * sz, 0.12 * sz]]).rotateX(1.15).rotateY((i / n) * Math.PI * 2 + 0.6) });
      const T = (g) => g.rotateX(tilt).translate(...c), hinge = new THREE.Vector3(0, 0, -r * 0.85).applyAxisAngle(new THREE.Vector3(1, 0, 0), tilt), slot = { skin: 0, in: 1, tooth: 2 };
      for (const p of jaws(r, Math.round(t('teeth', 5)), G)) parts.push({ bone: p.top ? 'top' : 'head', slot: slot[p.slot], double: p.slot === 'in', geometry: T(p.g) });
      // the stalk leans and stretches; the head rides its tip
      const lean = (nd, a, st = 1) => { const s = nd('stalk'), hd = nd('head'); s.rx = a; s.sy = st; hd.y += (h * st * cos(a) - 0.2 * h * sin(a) - h) / H; hd.z += (h * st * sin(a) + 0.2 * h * cos(a) - 0.2 * h) / H; hd.rx += a; }, jaw = (nd, f) => { nd('top').rx = G * f; }; // f 1: shut, 0: as built, below 0: wider
      return done(parts, rigOf(H, { root: [0, 0, 0], stalk: [0, 0, 0], head: c, top: ['head', c[0] + hinge.x, c[1] + hinge.y, c[2] + hinge.z] }, {
        sleep: { label: 'Asleep', fn(nd, t, c) { c.P.hot = -1; lean(nd, 0.75 + 0.03 * sin(t * 1.2), 0.8); nd('head').rx += 0.5; jaw(nd, 1); } },
        idle: { label: 'Awake, watching', fn(nd, t) { lean(nd, 0.1 * sin(t * 1.5)); jaw(nd, 0.45 + 0.45 * sin(t * 4)); nd('head').ry = 0.25 * sin(t * 0.9); } },
        attack: { label: 'Bite', dur: 0.8, fn(nd, t) { const w = ks(t, 0, 0.28), s = ks(t, 0.3, 0.42), o = 1 - ks(t, 0.55, 0.8); lean(nd, (-0.4 * w * (1 - s) + 1.0 * s) * o, 1 + (0.4 * s - 0.1 * w * (1 - s)) * o); jaw(nd, s > 0.9 ? 1 : -0.3 * w); } },
        hit: { label: 'Hit', dur: 0.4, fn(nd, t) { lean(nd, -0.5 * bp(t, 0, 0.4), 0.9); jaw(nd, 0.2); nd('head').rz = 0.2 * sin(t * 40) * bp(t, 0, 0.4); } },
        die: { label: 'Beaten (wilts)', dur: 1.0, fn(nd, t) { const a = ks(t, 0, 0.8); lean(nd, 1.35 * a, 1 - 0.45 * a); jaw(nd, 1); nd('head').s = 1 - 0.5 * ks(t, 0.5, 1); nd('head').rz = 0.4 * a; } } }));
    } },
  block: { label: 'Stone face (a block with a painted face)', tall: 1.5, still: true, ai: 'dropper', slots: [{ material: 'rock', colorA: [0.5, 0.55, 0.65] }, { material: 'visage', seed: 2, colorA: [0.5, 0.55, 0.65], colorC: [0.5, 0.05, 0.05] }, { material: 'blocks', colorA: [0.4, 0.44, 0.55] }],
    tweaks: [SIZE, ['wide', 'Width', 0.5, 2, 0.02, 1], ['spikes', 'Spikes', 0, 5, 1, 3]],
    build: (seed, _s, k) => { // Thwomp: 44 triangles. The face is entirely the texture
      const t = knob(k), sz = t('size'), w = 1.0 * sz * t('wide'), h = 1.2 * sz, d = 0.7 * sz, parts = [], y0 = 0.25, H = h + y0;
      parts.push({ slot: 0, geometry: at(loft([[0, 0.01], [0.001, 0.62], [h * 0.1, 0.7071], [h * 0.9, 0.7071], [h * 0.999, 0.62], [h, 0.01]], 4).rotateY(Math.PI / 4).scale(w, 1, d), 0, y0, 0) }); // a 4-sided loft turned 45 degrees is a bevelled block
      const face = new THREE.PlaneGeometry(w * 0.9, h * 0.8).toNonIndexed(); parts.push({ slot: 1, double: true, geometry: at(face, 0, y0 + h * 0.5, d * 0.5 + 0.003) });
      const n = Math.round(t('spikes', 3)); for (let i = 0; i < n; i++) for (const s of [-1, 1]) parts.push({ slot: 2, geometry: at(place(spike(h * 0.08, h * 0.16, 4), 0, 0, 0, -s * Math.PI / 2), s * w * 0.5, y0 + h * ((i + 0.5) / n) * 0.8 + h * 0.1, 0) });
      const air = (c) => { c.P.gr = 0; };
      return done(parts, rigOf(H, { root: [0, 0, 0], body: [0, y0, 0] }, {
        idle: { label: 'Hang in the air', fn(nd, t, c) { air(c); c.P.hot = -1; nd('body').y = 0.04 * sin(t * 1.8); } },
        watch: { label: 'Tremble (you are underneath)', fn(nd, t, c) { air(c); c.P.hot = -1; nd('body').rz = 0.035 * sin(t * 38); nd('body').x = 0.01 * sin(t * 51); } },
        slam: { label: 'Slam down', dur: 0.6, fn(nd, t, c) { const b = nd('body'), f = ks(t, 0, 0.14), q = bp(t, 0.14, 0.4); b.y = (c.show ? 1.2 * (1 - f) : 0) - (y0 / H) * f; b.sy = 1 - 0.14 * q; b.sx = b.sz = 1 + 0.08 * q; } },
        rest: { label: 'Sit where it fell', fn(nd, t, c) { c.P.hot = -1; nd('body').y = -y0 / H; } },
        rise: { label: 'Rise again', fn(nd, t, c) { air(c); c.P.hot = -1; nd('body').rz = 0.015 * sin(t * 9); } } }));
    } },
  worm: { label: 'Caterpillar (a head and a row of segments)', tall: 0.9, ai: 'walker', slots: [flat([0.95, 0.8, 0.15]), { material: 'spots', colorA: [0.95, 0.8, 0.15], colorB: [0.85, 0.3, 0.1] }, eyeTex(0, [0.95, 0.8, 0.15], [0.15, 0.3, 0.7]), flat([0.8, 0.15, 0.12]), flat([0.85, 0.3, 0.1])],
    tweaks: [SIZE, ['segments', 'Segments', 1, 8, 1, 4], ['head', 'Head size', 0.6, 1.8, 0.02, 1], ['eyes', 'Eye size', 0.5, 2, 0.02, 1], ['feet', 'Feet', 0, 2, 0.05, 1]],
    build: (seed, _s, k) => { // Wiggler: a 146-triangle head and identical body balls, each with two shoes
      const t = knob(k), sz = t('size'), r = 0.24 * sz, hr = r * 1.25 * t('head'), n = Math.round(t('segments', 4)), ft = r * 0.4 * t('feet'), parts = [], nodes = { root: [0, 0, 0], head: [0, ft + hr * 0.3, 0] }, feet = [];
      const shoes = (bone, i, z, y) => { if (ft > 0.001) for (const s of [-1, 1]) { const name = 'ft' + i + (s > 0 ? 'R' : 'L'); nodes[name] = [bone, s * r * 0.55, y, z]; feet.push([name, i, s]); parts.push({ bone: name, slot: 3, geometry: at(ball(ft * 0.6, ft * 0.55, ft, 5, 2), s * r * 0.55, ft * 0.55, z + ft * 0.2) }); } };
      for (let i = 1; i <= n; i++) { const z = -hr * 0.6 - (i - 0.5) * r * 1.5; nodes['seg' + i] = [0, ft + r, z]; parts.push({ bone: 'seg' + i, slot: 1, geometry: at(ball(r, r * 0.95, r, 6, 2), 0, ft + r * 0.95, z) }); shoes('seg' + i, i, z, ft + r * 0.5); }
      const c = [0, ft + hr * 1.1, 0], HD = { bone: 'head' };
      parts.push({ ...HD, slot: 0, geometry: at(ball(hr, hr * 0.95, hr, 8, 3), ...c) });
      for (const s of [-1, 1]) { parts.push({ ...HD, slot: 2, geometry: on(eye(hr * 0.36 * t('eyes'), s > 0, 1.25), s * 0.42, 0.3, hr * 0.9, c) }); parts.push({ ...HD, slot: 4, geometry: at(place(spike(hr * 0.06, hr * 0.5, 3), 0, 0, 0, -s * 0.4), s * hr * 0.3, c[1] + hr * 0.85, 0) }); }
      parts.push({ ...HD, slot: 4, geometry: on(ball(hr * 0.2, hr * 0.16, hr * 0.16, 5, 2), 0, -0.1, hr * 0.98, c) }); // nose
      shoes('head', 0, 0, ft + hr * 0.5);
      const segs = (nd, f) => { for (let i = 1; i <= n; i++) f(nd('seg' + i), i); }, crawl = (nd, w, a) => { segs(nd, (m, i) => { m.y = 0.07 * a * max(0, sin(w - i * 0.9)); m.rz = 0.14 * a * sin(w - i * 0.9); }); for (const [name, i, s] of feet) nd(name).rx = 0.7 * a * sin(w - i * 0.9 + (s > 0 ? 0 : PI)); nd('head').rz = 0.08 * a * sin(w); nd('head').y = 0.03 * a * abs(sin(w)); };
      return done(parts, rigOf(ft + hr * 2.1, nodes, {
        idle: { label: 'Look about', fn(nd, t) { segs(nd, (m, i) => { m.sy = 1 + 0.05 * sin(t * 2.2 - i * 0.7); }); nd('head').ry = 0.45 * sin(t * 0.7); nd('head').rx = 0.08 * sin(t * 1.1); } },
        move: { label: 'Crawl', move: 1, fn(nd, t, c) { crawl(nd, c.ph * 9, 1); } },
        angry: { label: 'Charge, head down', move: 1, fn(nd, t, c) { crawl(nd, c.ph * 12, 1.3); nd('head').rx = 0.35; nd('head').s = 1.1; } },
        hit: { label: 'Hit (squeezed up)', dur: 0.5, fn(nd, t) { const a = bp(t, 0, 0.5); segs(nd, (m, i) => { m.z = (0.11 * i * a * r) / 0.24; m.sy = 1 + 0.2 * a; }); nd('head').rx = -0.3 * a; } },
        die: { label: 'Beaten (segment by segment)', dur: 1.1, fn(nd, t) { segs(nd, (m, i) => { const a = ks(t, (n - i) * 0.12, (n - i) * 0.12 + 0.3); m.s = 1 - 0.95 * a; m.y = 0.3 * bp(t, (n - i) * 0.12, (n - i) * 0.12 + 0.3); }); const a = ks(t, 0.5, 1.0); nd('head').rz = 1.5 * a; nd('head').s = 1 - 0.8 * ks(t, 0.8, 1.1); } } }));
    } },
  beetle: { label: 'Spiked beetle (a shell on four feet)', tall: 0.7, ai: 'shell', slots: [flat([0.85, 0.12, 0.1]), flat([1, 0.95, 0.8]), { material: 'skin', colorA: [0.95, 0.7, 0.2] }, eyeTex(2, [0.95, 0.7, 0.2], [0.1, 0.1, 0.1]), flat([0.9, 0.9, 0.85])],
    tweaks: [SIZE, ['spikes', 'Spikes', 0, 9, 1, 5], ['dome', 'Shell height', 0.5, 2, 0.02, 1], ['head', 'Head size', 0.5, 1.8, 0.02, 1]],
    build: (seed, _s, k) => { // Spiny: 153 triangles, not one of them textured
      const t = knob(k), sz = t('size'), r = 0.4 * sz, dome = r * 0.75 * t('dome'), fy = 0.14 * sz, hr = r * 0.42 * t('head'), parts = [], nodes = { root: [0, 0, 0], body: [0, fy + dome * 0.4, 0] }, feet = [], H = fy + dome + r * 0.3;
      parts.push({ slot: 0, geometry: at(loft([[0, r * 0.95], [dome * 0.5, r * 0.85], [dome * 0.85, r * 0.5], [dome, 0.01]], 8), 0, fy, 0) });
      parts.push({ slot: 4, geometry: at(loft([[-fy * 0.3, 0.01], [-fy * 0.3 + 0.001, r * 0.8], [0, r * 1.06], [fy * 0.25, r * 0.86]], 8), 0, fy, 0) }); // rim and belly: the top edge ends inside the dome
      const n = Math.round(t('spikes', 5)); for (let i = 0; i < n; i++) { const a = i ? ((i - 1) / Math.max(1, n - 1)) * Math.PI * 2 : 0, p = i ? 0.6 : Math.PI / 2, g = spike(r * 0.16, r * 0.4, 4); g.rotateX(Math.PI / 2 - p); g.rotateY(a + 0.5); parts.push({ slot: 1, geometry: g.translate(Math.sin(a + 0.5) * Math.cos(p) * r * 0.6, fy + dome * (0.45 + 0.5 * Math.sin(p)), Math.cos(a + 0.5) * Math.cos(p) * r * 0.6) }); }
      const c = [0, fy + hr * 0.6, r * 0.9]; nodes.head = ['body', 0, fy + hr * 0.6, r * 0.55]; parts.push({ bone: 'head', slot: 2, geometry: at(ball(hr, hr * 0.9, hr, 6, 3), ...c) });
      for (const s of [-1, 1]) { parts.push({ bone: 'head', slot: 3, geometry: on(eye(hr * 0.45, s > 0), s * 0.5, 0.25, hr * 0.85, c) });
        for (const z of [-1, 1]) { const name = 'foot' + (s > 0 ? 'R' : 'L') + (z > 0 ? 'F' : 'B'); nodes[name] = ['body', s * r * 0.6, fy, z * r * 0.5]; feet.push([name, s * z > 0 ? 0 : PI]); parts.push({ bone: name, slot: 2, geometry: at(ball(r * 0.2, fy * 0.6, r * 0.26, 5, 2), s * r * 0.6, fy * 0.6, z * r * 0.5) }); } }
      const F = (nd, f) => { for (const [name, ph] of feet) f(nd(name), ph); };
      return done(parts, rigOf(H, nodes, {
        idle: { label: 'Stand', fn(nd, t, c) { c.P.spiky = 1; nd('head').ry = 0.3 * sin(t * 1.1); nd('body').y = 0.008 * sin(t * 2.4); } },
        move: { label: 'Trundle', move: 1, fn(nd, t, c) { c.P.spiky = 1; const w = c.ph * 14; F(nd, (m, ph) => { m.rx = 0.6 * sin(w + ph); }); nd('body').rz = 0.05 * sin(w); } },
        hide: { label: 'Pull into its shell', fn(nd, t, c) { c.P.spiky = 1; c.P.armour = 1; const hd = nd('head'); hd.z = (-r * 0.55) / H; hd.s = 0.6; F(nd, (m) => { m.s = 0.35; }); nd('body').y = (-fy * 0.7) / H; nd('body').rz = 0.02 * sin(t * 30); } },
        flip: { label: 'On its back (after a ground pound)', fn(nd, t, c) { c.P.gr = 2; c.P.hot = -1; nd('body').rz = PI + 0.16 * sin(t * 5); F(nd, (m, ph) => { m.rx = 0.9 * sin(t * 15 + ph); }); nd('head').ry = 0.5 * sin(t * 7); } },
        hit: HIT(), die: DIE() }));
    } },
  slime: { label: 'Slime (one lump that hops)', tall: 0.75, ai: 'hopper', hp: 2, slots: [flat([0.3, 0.78, 0.4]), eyeTex(0, [0.3, 0.78, 0.4], [0.1, 0.1, 0.1]), flat([0.75, 1, 0.8])],
    tweaks: [SIZE, ['fat', 'Girth', 0.6, 1.6, 0.02, 1], ['eyes', 'Eye size', 0.5, 2, 0.02, 1]],
    build: (seed, _s, k) => { // the simplest enemy there is: a dome with eyes, about 60 triangles. All of its character is in how it squashes and stretches
      const t = knob(k), r = 0.4 * t('size') * (0.95 + hash(1, 9, seed) * 0.1), w = t('fat'), hh = r * 1.15, parts = [];
      parts.push({ slot: 0, geometry: loft([[0, 0.01], [0.004, r * 0.95 * w, r * 0.95], [hh * 0.3, r * w, r], [hh * 0.65, r * 0.78 * w, r * 0.78], [hh * 0.92, r * 0.38 * w, r * 0.38], [hh, 0.01]], 8) });
      for (const s of [-1, 1]) parts.push({ slot: 1, geometry: on(eye(r * 0.24 * t('eyes'), s > 0, 1.25), s * 0.45, 0.35, r * 0.82, [0, hh * 0.3, 0]) });
      parts.push({ slot: 2, double: true, geometry: on(fan([[0, 0], [r * 0.16, r * 0.05], [r * 0.2, r * 0.22], [r * 0.05, r * 0.3], [-r * 0.06, r * 0.14]]), -0.9, 0.75, r * 0.86, [0, hh * 0.28, 0]) }); // a painted-on glint, as its own flat piece
      const sq = (nd, v) => { const b = nd('body'); b.sy = v; b.sx = b.sz = 1 / Math.sqrt(v); };
      return done(parts, rigOf(hh, { root: [0, 0, 0], body: [0, 0, 0] }, {
        idle: { label: 'Wobble', fn(nd, t) { sq(nd, 1 + 0.08 * sin(t * 3.2)); nd('body').rz = 0.04 * sin(t * 1.6); } },
        crouch: { label: 'Gather itself', dur: 0.35, fn(nd, t) { sq(nd, 1 - 0.38 * ks(t, 0, 0.3)); } },
        jump: { label: 'Hop', fn(nd, t, c) { c.P.gr = 0; const u = fr(t * 1.3); sq(nd, 1.28 - 0.25 * bp(u, 0.3, 0.7)); nd('body').y = c.show ? 0.9 * 4 * u * (1 - u) : 0; } },
        land: { label: 'Land', dur: 0.3, fn(nd, t) { sq(nd, 1 - 0.4 * bp(t, -0.12, 0.3)); } },
        hit: { label: 'Hit (it shrinks, and comes on again)', dur: 0.45, fn(nd, t) { sq(nd, 1 - 0.55 * bp(t, 0, 0.45)); nd('body').rz = 0.2 * sin(t * 35) * bp(t, 0, 0.45); } },
        die: { label: 'Beaten (a puddle)', dur: 0.8, fn(nd, t) { const a = ks(t, 0, 0.4); sq(nd, 1 - 0.9 * a); nd('body').s = 1 - 0.7 * ks(t, 0.5, 0.8); } } }));
    } },
  ember: { label: 'Ember (leaps out of the ground)', tall: 1.0, still: true, ai: 'leaper', slots: [flat([1, 0.5, 0.08]), flat([1, 0.85, 0.2]), eyeTex(2, [1, 0.5, 0.08], [0.1, 0.05, 0.05])],
    tweaks: [SIZE, ['flames', 'Flames', 0, 6, 1, 4], ['eyes', 'Eye size', 0.5, 2, 0.02, 1]],
    build: (seed, _s, k) => { // a ball of fire with eyes: a teardrop and a few loose flames, about 70 triangles, nothing textured but the eyes
      const t = knob(k), r = 0.3 * t('size'), cy = r * 1.1, parts = [], c = [0, cy, 0];
      parts.push({ slot: 0, geometry: at(loft([[-r, 0.01], [-r * 0.6, r * 0.8], [0, r], [r * 0.6, r * 0.72], [r * 1.3, r * 0.3], [r * 1.9, 0.01]], 7), ...c) });
      const n = Math.round(t('flames', 4)); for (let i = 0; i < n; i++) { const a = (i / n) * TAU + 0.4; parts.push({ slot: 1, geometry: at(place(spike(r * 0.28, r * (0.9 + 0.3 * hash(i, 3, seed)), 4), 0, 0, 0, -Math.sin(a) * 0.5, Math.cos(a) * 0.5 - 0.2), Math.sin(a) * r * 0.6, cy + r * 0.35, Math.cos(a) * r * 0.6 - r * 0.15) }); }
      for (const s of [-1, 1]) parts.push({ slot: 2, geometry: on(eye(r * 0.3 * t('eyes'), s > 0, 1.2), s * 0.45, 0.05, r * 0.9, c) });
      const H = cy + r * 1.9, flick = (nd, t) => { const b = nd('body'); b.sy = 1 + 0.13 * sin(t * 17); b.sx = b.sz = 1 - 0.06 * sin(t * 17); };
      return done(parts, rigOf(H, { root: [0, 0, 0], body: c }, {
        idle: { label: 'Flicker', fn(nd, t, c) { c.P.gr = 0; flick(nd, t); nd('body').y = 0.05 * sin(t * 3); nd('body').ry = t * 2; } },
        hidden: { label: 'Wait below', fn(nd, t, c) { c.P.gr = 0; c.P.hot = -1; c.P.gone = 1; nd('body').s = 0.001; } },
        leap: { label: 'Leap', dur: 1.4, fn(nd, t, c) { c.P.gr = 0; c.P.armour = 2; const u = cl(t / 1.4), b = nd('body'); flick(nd, t); b.y = c.show ? 2.2 * 4 * u * (1 - u) - 0.2 : 0; b.rx = PI * ks(u, 0.35, 0.65); b.sy *= 1.2; b.ry = t * 5; } } }));
    } },
  spitter: { label: 'Spitter (hides, then shoots)', tall: 0.9, still: true, ai: 'shooter', slots: [{ material: 'bark', colorA: [0.5, 0.36, 0.2] }, flat([0.3, 0.2, 0.12]), eyeTex(0, [0.5, 0.36, 0.2], [0.9, 0.3, 0.1]), { material: 'leaves', colorA: [0.3, 0.62, 0.2] }, flat([0.25, 0.18, 0.1])],
    tweaks: [SIZE, ['snout', 'Snout', 0.5, 2, 0.02, 1], ['leaves', 'Leaves', 0, 6, 1, 4], ['eyes', 'Eye size', 0.5, 2, 0.02, 1]],
    build: (seed, _s, k) => { // a pod with a snout, in the manner of the games' nut-spitters: a lump, a tube, a tuft of leaves, and one loose ball to shoot
      const t = knob(k), sz = t('size'), r = 0.3 * sz, hh = r * 1.9, sl = r * 0.55 * t('snout'), parts = [], mouth = [0, hh * 0.42, r * 0.9];
      parts.push({ slot: 0, geometry: loft([[0, 0.01], [0.004, r * 0.7], [hh * 0.35, r], [hh * 0.7, r * 0.85], [hh * 0.93, r * 0.4], [hh, 0.01]], 7) });
      const tube = loft([[0, r * 0.3], [sl, r * 0.26]], 6); tube.userData.double = true; parts.push({ slot: 1, geometry: at(tube.rotateX(Math.PI / 2), ...mouth) });
      parts.push({ slot: 4, geometry: at(loft([[0, 0.01], [0.002, r * 0.24]], 6).rotateX(Math.PI / 2), mouth[0], mouth[1], mouth[2] + sl * 0.4) }); // the dark of the barrel
      for (const s of [-1, 1]) parts.push({ slot: 2, geometry: on(eye(r * 0.3 * t('eyes'), s > 0, 1.2), s * 0.5, 0.5, r * 0.84, [0, hh * 0.42, 0]) });
      const n = Math.round(t('leaves', 4)); for (let i = 0; i < n; i++) parts.push({ slot: 3, double: true, geometry: at(fan([[0, 0], [r * 0.3, r * 0.2], [r * 0.34, r * 0.7], [0, r * 1.05], [-r * 0.34, r * 0.7], [-r * 0.3, r * 0.2]]).rotateX(0.75).rotateY((i / n) * TAU + 0.5), 0, hh * 0.92, 0) });
      const tip = [0, mouth[1], mouth[2] + sl]; parts.push({ bone: 'shot', slot: 4, geometry: at(ball(r * 0.22, r * 0.22, r * 0.22, 5, 3), ...tip) });
      const H = hh + r * 0.7, low = 0.12, duck = (b, a) => { b.sy *= 1 - (1 - low) * a; b.sx = b.sz = 1 - 0.15 * a; }; // ducked: flat on the ground, only the leaves showing
      const W = (fn) => function (nd, t, c) { fn(nd, t, c); const s = nd('shot'), q = c.inp.shot; if (q) { s.x = q[0] / c.R.H; s.y = q[1] / c.R.H; s.z = q[2] / c.R.H; } else if (c.show && c.dur === 0.5 && t > 0.2) { s.z = (t - 0.2) * 7; s.y = -0.3 * (t - 0.2) ** 2 * 4; } else s.s = 0.001; }; // the shot is flown by the game; on show it just flies off
      return done(parts, rigOf(H, { root: [0, 0, 0], body: [0, 0, 0], shot: tip }, {
        idle: { label: 'Up, looking for you', fn: W((nd, t) => { const b = nd('body'); b.sy = 1 + 0.03 * sin(t * 3); b.ry = 0.3 * sin(t * 1.2); }) },
        shoot: { label: 'Shoot', dur: 0.5, fn: W((nd, t) => { const b = nd('body'), a = bp(t, 0, 0.22), q = bp(t, 0.2, 0.5); b.s = 1 + 0.16 * a; b.z = -0.1 * q; b.rx = -0.25 * q; }) },
        hidden: { label: 'Hidden (when you are close)', fn: W((nd, t, c) => { c.P.hot = -1; c.P.armour = 1; const b = nd('body'); duck(b, 1); b.ry = 0.2 * sin(t * 2); }) },
        rise: { label: 'Pop up', dur: 0.3, fn: W((nd, t) => { const a = ks(t, 0, 0.22), b = nd('body'); b.sy = 1 + 0.2 * bp(t, 0.1, 0.3); duck(b, 1 - a); }) },
        hide: { label: 'Duck down', dur: 0.25, fn: W((nd, t, c) => { c.P.armour = 1; duck(nd('body'), ks(t, 0, 0.22)); }) },
        hit: { label: 'Hit', dur: 0.4, fn: W(HIT().fn) }, die: { label: 'Beaten', dur: 0.9, fn: W(DIE().fn) } }, ['shot']));
    } },
  digger: { label: 'Digger (travels underground)', tall: 1.0, ai: 'burrower', slots: [{ material: 'fur', colorA: [0.42, 0.3, 0.22] }, flat([0.95, 0.6, 0.6]), eyeTex(2, [0.42, 0.3, 0.22], [0.1, 0.1, 0.1]), flat([1, 1, 0.92]), { material: 'dirt' }, flat([0.85, 0.75, 0.6])],
    tweaks: [SIZE, ['fat', 'Girth', 0.6, 1.6, 0.02, 1], ['claws', 'Claws', 0.5, 2, 0.02, 1], ['eyes', 'Eye size', 0.5, 2, 0.02, 1]],
    build: (seed, _s, k) => { // a mole in the manner of the games' burrowers: an upright lump with a snout, two teeth, two paws, and the mound it pushes up
      const t = knob(k), sz = t('size'), r = 0.27 * sz * t('fat'), hb = 0.85 * sz, parts = [], fc = [0, hb * 0.68, 0];
      parts.push({ slot: 0, geometry: loft([[-0.02, 0.01], [0, r * 0.9], [hb * 0.45, r], [hb * 0.8, r * 0.8], [hb * 0.96, r * 0.4], [hb, 0.01]], 7) });
      parts.push({ slot: 1, geometry: on(ball(r * 0.32, r * 0.26, r * 0.3, 5, 2), 0, -0.05, r * 0.86, fc) }); // snout
      for (const s of [-1, 1]) { parts.push({ slot: 2, geometry: on(eye(r * 0.22 * t('eyes'), s > 0, 1.1), s * 0.5, 0.4, r * 0.8, fc) });
        parts.push({ slot: 3, geometry: at(place(spike(r * 0.09, r * 0.3, 3), 0, 0, 0, 0, Math.PI), s * r * 0.1, fc[1] - r * 0.25, r * 0.95) }); // buck teeth
        const cw = r * 0.5 * t('claws'), paw = ball(cw * 0.55, cw * 0.3, cw, 5, 2); parts.push({ bone: s > 0 ? 'clawR' : 'clawL', slot: 5, geometry: at(paw, s * (r + cw * 0.3), hb * 0.5, r * 0.45) });
        for (let i = -1; i <= 1; i++) parts.push({ bone: s > 0 ? 'clawR' : 'clawL', slot: 3, geometry: at(place(spike(cw * 0.12, cw * 0.55, 3), 0, 0, 0, 0, Math.PI / 2), s * (r + cw * 0.3) + i * cw * 0.3, hb * 0.5, r * 0.45 + cw * 0.8) }); }
      parts.push({ bone: 'mound', slot: 4, geometry: loft([[0, r * 1.9], [r * 0.45, r * 1.25], [r * 0.6, 0.01]], 7) });
      const H = hb, claws = (nd, f) => { f(nd('clawR'), 1); f(nd('clawL'), -1); }, under = (nd, t, w) => { nd('body').sy = 0.001; nd('body').s = 0.3; const m = nd('mound'); m.sy = 1 + 0.2 * sin(t * w); m.ry = 0.3 * sin(t * w * 0.5); };
      return done(parts, rigOf(H, { root: [0, 0, 0], body: [0, 0, 0], mound: [0, 0, 0], clawR: ['body', r, hb * 0.5, r * 0.3], clawL: ['body', -r, hb * 0.5, r * 0.3] }, {
        idle: { label: 'Up, sniffing', fn(nd, t) { nd('body').ry = 0.5 * sin(t * 2); nd('body').sy = 1 + 0.03 * sin(t * 4); claws(nd, (m, s) => { m.rz = s * 0.25 * sin(t * 4 + s); }); nd('mound').s = 0.75; } },
        under: { label: 'Underground (only the mound shows)', fn(nd, t, c) { c.P.hot = -1; c.P.armour = 1; c.P.gone = 1; under(nd, t, 5); } },
        move: { label: 'Tunnel towards you', move: 1, fn(nd, t, c) { c.P.hot = -1; c.P.armour = 1; c.P.gone = 1; under(nd, t, 14); nd('mound').z = 0.03 * sin(t * 14); } },
        surface: { label: 'Burst out', dur: 0.45, fn(nd, t) { const a = ks(t, 0.08, 0.32), b = nd('body'); b.y = 0.12 * bp(t, 0.2, 0.45); b.sy = max(0.001, a) * (1 + 0.15 * bp(t, 0.15, 0.45)); b.s = 0.3 + 0.7 * ks(t, 0.05, 0.2); claws(nd, (m, s) => { m.rz = s * 1.2 * a * (1 - ks(t, 0.3, 0.45)); }); nd('mound').s = 1 - 0.25 * a; } },
        bite: { label: 'Snap', dur: 0.5, fn(nd, t) { const a = bp(t, 0, 0.5), b = nd('body'); b.rx = 0.75 * a; b.z = 0.12 * a; claws(nd, (m) => { m.rx = -1.0 * a; }); nd('mound').s = 0.75; } },
        dive: { label: 'Dive back down', dur: 0.35, fn(nd, t, c) { c.P.armour = 1; const a = ks(t, 0, 0.3); nd('body').sy = max(0.001, 1 - a); nd('body').ry = 6 * a; nd('mound').s = 0.75 + 0.25 * a; } },
        hit: HIT(), die: DIE() }));
    } },
};
for (const c of Object.values(MONSTERS)) { c.character = true; c.enemy = true; c.view = [[1.6, 1.3, 3.2], [0, 0.75, 0]]; }
