import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFExporter } from 'three/addons/exporters/GLTFExporter.js';
import { generate, resolve, MATERIALS, STYLES, FORMATS, OVERLAYS, CATEGORIES, tmemBytes } from './texgen.js';
import { ASSETS as PROPS, bake } from './assets.js';
import { WORLDS, blobShadow } from './worlds.js';
import { MONSTERS } from './monsters.js';
import { CHARACTERS, FEATURES, COLOURS, PALETTES, restyle, vary } from './characters.js';
import { makePlayer, stepPlayer } from './player.js';
import { measure } from './measure.js';
import { makeRig, makeState, play, update, parentRel, CLIPS, CLIP_GROUPS, PARENT } from './anim.js';

const ASSETS = { ...PROPS, ...CHARACTERS, ...MONSTERS, ...WORLDS };
const LINK = new URLSearchParams(location.hash.slice(1)), AUDIT = LINK.has('audit'); // #audit paints every inside face magenta: a hole in a model shows at once

const $ = (id) => document.getElementById(id);
const SLIDERS = [
  ['overlayAmount', 'Overlay amount', 0, 1, 0.05], ['scale', 'Pattern size', 0.5, 4, 0.5], ['vary', 'Variation', 0, 2, 0.05], ['gap', 'Gap width', 0, 3, 0.05],
  ['bevel', 'Bevel light', 0, 2.5, 0.05], ['contrast', 'Contrast', 0, 1, 0.01], ['bright', 'Brightness', 0.4, 1.8, 0.02],
  ['sat', 'Saturation', 0, 2.2, 0.02], ['hue', 'Hue shift', -180, 180, 1], ['hueShift', 'Shadow hue drift', 0, 50, 1],
  ['grain', 'Grain', 0, 0.2, 0.005], ['speckle', 'Speckle', 0, 0.4, 0.01], ['dither', 'Dither', 0, 1, 0.05],
];

// ---- state: one parameter set per texture slot of the current object
const state = { style: 'sm64', asset: 'plane', slot: 0, slots: [], display: {}, tweaks: {}, wseed: Math.max(1, Math.floor(+LINK.get('wseed')) || 1) }; // tweaks: shape slider values per character
const tex = []; // per slot: { result, canvas, texture }

// ---- three.js scene with an N64-like material: texture x vertex colour, three-point filtering
const renderer = new THREE.WebGLRenderer({ canvas: $('view'), antialias: false, preserveDrawingBuffer: true });
const SKY = 0x6fa8dc;
renderer.setClearColor(SKY);
const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(45, 1, 0.1, 400);
camera.position.set(5, 3.6, 6.5);
const controls = new OrbitControls(camera, renderer.domElement); controls.target.set(0, 1.1, 0); controls.enableDamping = true;
const group = new THREE.Group(); scene.add(group);

const VERT = `attribute vec3 color; varying vec2 vUv; varying vec3 vCol; varying vec3 vPos;
#ifdef USE_BLEND
attribute float mixk; varying float vMix;
#endif
uniform float lit; uniform float twoSided; uniform vec3 ambient; uniform vec3 sun; uniform vec3 lightDir;
void main(){ vUv = uv; vCol = color;
  if (lit > 0.5) { // lit at run time per vertex, the way the games light characters (and Mario 64 lights everything)
    float d = dot(normalize(normalMatrix * normal), lightDir); vCol = ambient + (sun - ambient) * (twoSided > 0.5 ? abs(d) : max(d, 0.0));
  }
  vec4 mv = modelViewMatrix * vec4(position, 1.0); vPos = mv.xyz; gl_Position = projectionMatrix * mv;
#ifdef USE_BLEND
  vMix = mixk;
#endif
}`;
const FRAG = `uniform sampler2D map; uniform sampler2D nmap; uniform vec2 size; uniform int mode; uniform vec3 tint; uniform float cut; uniform vec3 fogColor; uniform vec2 fogRange;
uniform float time; uniform float glow; uniform float shine; uniform float bump; uniform float lamp; uniform float dual; uniform vec2 scroll; uniform vec2 scroll2; uniform float vi;
float bayer(vec2 p){ float m[16] = float[16](0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0); return m[int(mod(p.x, 4.0)) + int(mod(p.y, 4.0)) * 4] / 16.0; }
varying vec2 vUv; varying vec3 vCol; varying vec3 vPos;
#ifdef USE_BLEND
uniform sampler2D map2; uniform vec2 size2; uniform vec3 tint2; varying float vMix;
#endif
vec4 threePoint(sampler2D m, vec2 sz, vec2 uv){ // the N64's cheap bilinear: blends 3 texels instead of 4, which gives the diamond look
  vec2 o = fract(uv * sz - 0.5); o -= step(1.0, o.x + o.y);
  vec4 c0 = texture2D(m, uv - o / sz);
  vec4 c1 = texture2D(m, uv - vec2(o.x - sign(o.x), o.y) / sz);
  vec4 c2 = texture2D(m, uv - vec2(o.x, o.y - sign(o.y)) / sz);
  return c0 + abs(o.x) * (c1 - c0) + abs(o.y) * (c2 - c0);
}
vec4 samp(vec2 uv){ return mode == 0 ? threePoint(map, size, uv) : texture2D(map, uv); }
void main(){
  vec2 uv = vUv + scroll * time; // scrolling texture: water, lava, waterfalls
  vec4 c = samp(uv);
  if (dual > 0.5) c = mix(c, samp(vUv + scroll2 * time + vec2(0.37, 0.61)), 0.5); // second copy sliding another way
  if (c.a < cut) discard;
  c.rgb *= tint;
#ifdef USE_BLEND
  c.rgb = mix(c.rgb, (mode == 0 ? threePoint(map2, size2, vUv) : texture2D(map2, vUv)).rgb * tint2, clamp(vMix, 0.0, 1.0)); // second ground texture, faded in per vertex
#endif
  vec3 dp1 = dFdx(vPos), dp2 = dFdy(vPos), fn = normalize(cross(dp1, dp2)), n = fn, v = normalize(-vPos);
  vec3 L = normalize((viewMatrix * vec4(-0.5, 0.8, 0.35, 0.0)).xyz), light = vCol;
  float spec = 0.0;
  if (bump > 0.0) { // modern extra: per-pixel light from the normal map, on top of the vertex shading
    vec3 t = texture2D(nmap, uv).xyz * 2.0 - 1.0; vec2 d1 = dFdx(vUv), d2 = dFdy(vUv);
    vec3 p2 = cross(dp2, fn), p1 = cross(fn, dp1), T = p2 * d1.x + p1 * d2.x, B = p2 * d1.y + p1 * d2.y;
    float inv = inversesqrt(max(max(dot(T, T), dot(B, B)), 1e-12));
    n = normalize(T * inv * t.x + B * inv * t.y + fn * t.z);
    light *= clamp(1.0 + (dot(n, L) - dot(fn, L)) * 1.6 * bump, 0.2, 2.0);
    float fall = 1.0 / (1.0 + dot(vPos, vPos) * 0.03); // a lamp carried at the camera: relief changes as you move, which is what sells it
    light += lamp * fall * vec3(1.0, 0.86, 0.62) * (0.15 + 0.9 * pow(max(dot(n, v), 0.0), 2.0));
    spec = 0.22 * pow(max(dot(n, normalize(L + v)), 0.0), 20.0) + lamp * fall * 0.3 * pow(max(dot(n, v), 0.0), 24.0);
  }
  light = mix(light, vec3(1.0 + 0.07 * sin(time * 2.3)), glow); // glowing surfaces ignore shading
  vec3 col = c.rgb * light + spec * (1.0 - glow);
  if (shine > 0.0) { // fake reflection that moves with the camera
    float s = pow(max(dot(n, normalize(L + v)), 0.0), 10.0), fr = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    col += shine * (s * vec3(1.0, 0.97, 0.9) + fr * fogColor * 0.6);
  }
  float f = clamp((-vPos.z - fogRange.x) / (fogRange.y - fogRange.x), 0.0, 1.0); // N64-style distance fog
  col = mix(col, fogColor, f);
  if (vi > 0.5) col = floor(col * 31.0 + bayer(gl_FragCoord.xy)) / 31.0; // the N64 frame buffer: 5 bits per channel, dithered
  gl_FragColor = vec4(col, 1.0);
#ifdef AUDIT
  if (!gl_FrontFacing) gl_FragColor = vec4(1.0, 0.0, 1.0, 1.0);
#endif
}`;
const TIME = { value: 0 }, BUMP = { value: 0 }, LAMP = { value: 0 }, VI = { value: 0 };
// two lights: Mario 64's, fixed to the camera (upper right, behind the viewer), and a sun fixed to the world
const LIGHT_CAM = { value: new THREE.Vector3(1, 1, 1).normalize() }, LIGHT_SUN = { value: new THREE.Vector3() }, SUN_WORLD = new THREE.Vector3(-0.5, 0.8, 0.35).normalize();
// blob shadows: a disc whose vertex colours darken whatever is behind it
const shadowMaterial = new THREE.ShaderMaterial({ transparent: true, depthWrite: false, blending: THREE.CustomBlending, blendSrc: THREE.ZeroFactor, blendDst: THREE.SrcColorFactor, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2,
  vertexShader: 'attribute vec3 color; varying vec3 vCol; void main(){ vCol = color; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }', fragmentShader: 'varying vec3 vCol; void main(){ gl_FragColor = vec4(vCol, 1.0); }' });

// textures that do not tile (doors, windows, capped edges) are clamped, as the games do
function setWrap(texture, meta) {
  const rep = state.display.wrap === 'mirror' ? THREE.MirroredRepeatWrapping : THREE.RepeatWrapping;
  texture.wrapS = meta.tile ? rep : THREE.ClampToEdgeWrapping; texture.wrapT = meta.tileV ? rep : THREE.ClampToEdgeWrapping;
}
function makeMaterial(t, double, t2, sky, lit) {
  const d = state.display, m = t.result.meta;
  t.texture.magFilter = t.texture.minFilter = d.filter === 'linear' ? THREE.LinearFilter : THREE.NearestFilter;
  setWrap(t.texture, m); setWrap(t.ntexture, m);
  t.ntexture.magFilter = t.ntexture.minFilter = d.filter === 'nearest' ? THREE.NearestFilter : THREE.LinearFilter;
  t.texture.needsUpdate = t.ntexture.needsUpdate = true;
  const an = m.anim, a = ASSETS[state.asset];
  const uniforms = { fogColor: { value: new THREE.Color(a.sky ?? SKY) }, fogRange: { value: new THREE.Vector2(...(sky ? [1e5, 2e5] : a.fog || [1e5, 2e5])) }, map: { value: t.texture }, size: { value: new THREE.Vector2(t.result.width, t.result.height) }, mode: { value: d.filter === 'n64' ? 0 : 1 },
    tint: { value: new THREE.Vector3(...m.tint) }, cut: { value: m.alpha ? 0.5 : -1 }, nmap: { value: t.ntexture }, time: TIME, bump: sky ? { value: 0 } : BUMP, lamp: LAMP, vi: VI,
    glow: { value: an.glow || 0 }, shine: { value: an.shine || 0 }, dual: { value: an.scroll2 ? 1 : 0 }, scroll: { value: new THREE.Vector2(...(an.scroll || [0, 0])) }, scroll2: { value: new THREE.Vector2(...(an.scroll2 || [0, 0])) } };
  // run-time lighting: everything in a Mario 64 style world (camera light, half-bright ambient), characters everywhere (world sun, the world's shadow colour as ambient)
  const cam = a.lighting === 'camera' || !a.world, L = a.light, amb = cam || !L ? [0.5, 0.5, 0.5] : L.shade.map((v) => Math.min(1, v * 1.7 + 0.12));
  Object.assign(uniforms, { lit: { value: lit && !sky ? 1 : 0 }, twoSided: { value: double ? 1 : 0 }, ambient: { value: new THREE.Vector3(...amb) }, sun: { value: new THREE.Vector3(...(cam || !L ? [1, 1, 1] : L.sun)) }, lightDir: cam ? LIGHT_CAM : LIGHT_SUN });
  const opt = { vertexShader: VERT, fragmentShader: FRAG, side: sky ? THREE.BackSide : double || AUDIT ? THREE.DoubleSide : THREE.FrontSide, uniforms };
  if (AUDIT && !double && !sky) opt.defines = { AUDIT: 1 };
  if (t2) { // second texture blended in by vertex weight
    t2.texture.magFilter = t2.texture.minFilter = t.texture.magFilter; setWrap(t2.texture, t2.result.meta); t2.texture.needsUpdate = true;
    opt.defines = { USE_BLEND: 1 }; Object.assign(uniforms, { map2: { value: t2.texture }, size2: { value: new THREE.Vector2(t2.result.width, t2.result.height) }, tint2: { value: new THREE.Vector3(...t2.result.meta.tint) } });
  }
  if (sky) Object.assign(opt, { depthWrite: false, depthTest: false });
  const made = new THREE.ShaderMaterial(opt);
  if (t.shut) { const c = t.shut.texture; c.magFilter = c.minFilter = t.texture.magFilter; setWrap(c, m); c.needsUpdate = true; made.userData.lids = [t.texture, c]; made.userData.mouth = t.kind === 'mouth'; }
  return made;
}

/** Generate a texture and wrap it for the viewer. With normal-map lighting on, the painted light is left out. */
function makeTex(spec, t = { canvas: document.createElement('canvas'), ncanvas: document.createElement('canvas') }) {
  const r = generate({ ...spec, style: state.style, flat: BUMP.value > 0 });
  t.result = r; t.kind = spec.material; t.canvas.width = r.width; t.canvas.height = r.height;
  t.canvas.getContext('2d').putImageData(new ImageData(r.data, r.width, r.height), 0, 0);
  if (t.texture) t.texture.dispose();
  t.texture = new THREE.CanvasTexture(t.canvas); t.texture.generateMipmaps = false; t.texture.colorSpace = THREE.NoColorSpace;
  t.ncanvas.width = r.width; t.ncanvas.height = r.height; t.ncanvas.getContext('2d').putImageData(new ImageData(r.normal, r.width, r.height), 0, 0);
  if (t.ntexture) t.ntexture.dispose();
  t.ntexture = new THREE.CanvasTexture(t.ncanvas); t.ntexture.generateMipmaps = false; t.ntexture.colorSpace = THREE.NoColorSpace;
  t.shut = (spec.material === 'eye' || spec.material === 'mouth') && !spec.lid ? makeTex({ ...spec, lid: 1 }, t.shut || undefined) : null; // the same eye, closed: swapped in to blink, as the games do
  return t;
}
function regen(i) { tex[i] = makeTex(state.slots[i], tex[i]); }

/** Turn built parts into meshes. Parts may carry pos / ry (own position), billboard, anim (swinging limb), shadow, sky. */
function addMeshes(parts, target, texOf, shade, allLit = false) {
  const built = new Set();
  const bb = new THREE.Box3(); for (const p of parts) if (!p.sky && !p.shadow) { p.geometry.computeBoundingBox(); bb.union(p.geometry.boundingBox); }
  const mats = {};
  for (const p of parts) {
    let mesh; if (p.geometry.userData.double) p.double = true; // open shells and cones say so themselves
    if (p.shadow) mesh = new THREE.Mesh(p.geometry, shadowMaterial);
    else {
      const lit = allLit || p.lit || ASSETS[state.asset].lighting === 'camera', key = p.slot + (p.double ? 'd' : '') + (p.slot2 != null ? '+' + p.slot2 : '') + (p.sky ? 's' : '') + (lit ? 'L' : '');
      if (!p.geometry.attributes.normal) p.geometry.computeVertexNormals();
      const g = p.baked ? p.geometry : bake(p.geometry, shade, bb.min.y, bb.max.y);
      const fig = p.shadow ? null : p.char != null ? parts.chars[p.char] : parts.rig ? (parts.fig ||= { rig: parts.rig, s: 1 }) : null;
      if (fig) { // a figure with a skeleton: each piece is kept in its bone's own frame and placed by the bone every frame (anim.js)
        fig.R ||= makeRig(fig.rig, fig.s); fig.st ||= makeState('idle', fig.R); fig.meshes ||= []; fig.base ||= new THREE.Matrix4(); (target.userData.figs ||= new Set()).add(fig);
        const bone = p.bone || fig.R.root, og = fig.R.o[bone], P = g.attributes.position, bl = p.blend || (p.bone ? null : fig.R.blend); let w = p.fixed ? Float32Array.from(p.fixed) : null;
        if (bl) { w = new Float32Array(P.count); for (let i = 0; i < P.count; i++) { const x = Math.max(0, Math.min(1, (P.getY(i) - bl[0]) / (bl[1] - bl[0]))); w[i] = 1 - x * x * (3 - 2 * x); } } // how much each vertex stays with the bone above
        if (w && !w.some((x) => x > 0)) w = null;
        g.translate(-og.x, -og.y, -og.z); p.rigged = { bone, fig, w };
      }
      if (p.pivot && !p.pos) { const o = p.joint || p.pivot; g.translate(-o[0], -o[1], -o[2]); p.pos = p.pivot; if (p.joint) p.off = p.joint.map((v, i) => v - p.pivot[i]); } // a prop viewed on its own
      mesh = new THREE.Mesh(g, mats[key] || (mats[key] = makeMaterial(texOf(p.slot), !!p.double, p.slot2 != null ? texOf(p.slot2) : null, p.sky, lit)));
    }
    if (p.pos) mesh.position.set(...p.pos);
    mesh.rotation.order = 'YXZ'; mesh.rotation.y = p.ry || 0;
    if (p.off && !p.shadow) Object.assign(mesh.userData = {}, { off: p.off, base: new THREE.Vector3(...p.pos), bend: p.bend, lag: p.lag, fixed: p.fixed, p0: p.fixed && Float32Array.from(mesh.geometry.attributes.position.array), n0: p.fixed && Float32Array.from(mesh.geometry.attributes.normal.array) });
    mesh.userData = { ...mesh.userData, slot: p.slot, double: !!p.double, shadow: p.shadow, sky: p.sky, billboard: p.billboard, bob: p.bob, anim: p.anim, spin: p.spin, sway: p.sway, tag: p.tag, ent: p.ent, piv: p.piv, ry: p.ry || 0, y0: mesh.position.y, nonsolid: p.nonsolid || p.shadow || p.sky || !!p.pivot };
    if (p.rigged) { built.add(p.rigged.fig); const { bone, fig, w } = p.rigged; Object.assign(mesh.userData, { bone, fig, w, nonsolid: true, p0: w && Float32Array.from(mesh.geometry.attributes.position.array), n0: w && Float32Array.from(mesh.geometry.attributes.normal.array) }); mesh.matrixAutoUpdate = false; mesh.frustumCulled = false; fig.meshes.push(mesh); mesh.userData.ext = extremes(mesh.geometry); }
    if (p.sky) { mesh.renderOrder = -10; mesh.frustumCulled = false; }
    if (p.shadow) mesh.renderOrder = 5;
    target.add(mesh);
  }
  for (const fig of built) batchFigure(fig, target);
}
/** Draw a figure as one mesh instead of one per piece: the pieces stay as they are (bone, weights, own geometry) but leave the scene, and every frame
 *  their vertices are written, already placed by their bones, into one shared geometry with one group per texture. A person of 29 pieces becomes about
 *  12 draws and two buffer uploads. Left as separate meshes: blinking eyes and talking mouths (their texture is swapped per mesh) and tagged pieces. */
function batchFigure(fig, target) {
  if (LINK.has('nobatch')) return; // for comparing against one mesh per piece
  const ps = fig.meshes.filter((m) => m.parent === target && !m.userData.tag && !m.userData.batched && !m.material.userData.lids && !m.material.userData.mouth && m.geometry.attributes.uv && m.geometry.attributes.color);
  if (ps.length < 3) return;
  const mats = [...new Set(ps.map((m) => m.material))]; ps.sort((a, b) => mats.indexOf(a.material) - mats.indexOf(b.material));
  const n = ps.reduce((t, m) => t + m.geometry.attributes.position.count, 0), P = new Float32Array(n * 3), N = new Float32Array(n * 3), U = new Float32Array(n * 2), C = new Float32Array(n * 3), I = [], g = new THREE.BufferGeometry(); let at = 0, mat = null, g0 = 0;
  for (const m of ps) { const q = m.geometry, c = q.attributes.position.count;
    if (m.material !== mat) { if (mat) g.addGroup(g0, I.length - g0, mats.indexOf(mat)); mat = m.material; g0 = I.length; }
    U.set(q.attributes.uv.array, at * 2); C.set(q.attributes.color.array, at * 3); if (q.index) for (const i of q.index.array) I.push(at + i); else for (let i = 0; i < c; i++) I.push(at + i);
    m.userData.batched = at; at += c; target.remove(m); }
  g.addGroup(g0, I.length - g0, mats.indexOf(mat));
  g.setAttribute('position', new THREE.BufferAttribute(P, 3).setUsage(THREE.DynamicDrawUsage)); g.setAttribute('normal', new THREE.BufferAttribute(N, 3).setUsage(THREE.DynamicDrawUsage)); g.setAttribute('uv', new THREE.BufferAttribute(U, 2)); g.setAttribute('color', new THREE.BufferAttribute(C, 3)); g.setIndex(I);
  const B = new THREE.Mesh(g, mats), u0 = ps[0].userData; B.matrixAutoUpdate = false; B.frustumCulled = false;
  B.userData = { slot: u0.slot, double: false, nonsolid: true, ent: u0.ent, piv: u0.piv, ry: 0, y0: 0, bone: fig.R.root, pieces: ps, whole: true };
  (fig.batches ||= []).push(B); fig.home = target; target.add(B);
}
/** Write a figure's pieces into its one mesh, each placed by its bone (the pieces have already been skinned and draped in their own frames). */
function fillBatch(B, st, base) {
  const P = B.geometry.attributes.position, N = B.geometry.attributes.normal, p = P.array, nn = N.array;
  for (const m of B.userData.pieces) { const e = st.M[m.userData.bone].elements, a = m.geometry.attributes.position.array, b = m.geometry.attributes.normal.array;
    for (let i = 0, o = m.userData.batched * 3; i < a.length; i += 3, o += 3) { const x = a[i], y = a[i + 1], z = a[i + 2], nx = b[i], ny = b[i + 1], nz = b[i + 2];
      p[o] = e[0] * x + e[4] * y + e[8] * z + e[12]; p[o + 1] = e[1] * x + e[5] * y + e[9] * z + e[13]; p[o + 2] = e[2] * x + e[6] * y + e[10] * z + e[14];
      nn[o] = e[0] * nx + e[4] * ny + e[8] * nz; nn[o + 1] = e[1] * nx + e[5] * ny + e[9] * nz; nn[o + 2] = e[2] * nx + e[6] * ny + e[10] * nz; } }
  P.needsUpdate = true; N.needsUpdate = true; B.matrix.copy(base); B.matrixWorldNeedsUpdate = true;
}
function clearGroup(g) { for (const m of g.children) { m.geometry.dispose(); for (const q of m.userData.pieces || []) q.geometry.dispose(); for (const x of [].concat(m.material)) if (x !== shadowMaterial) x.dispose(); } g.clear(); g.userData.figs = null; }
// ---- figures with a skeleton
const _base = new THREE.Matrix4(), _rel = new THREE.Matrix4(), _sc = new THREE.Vector3();
/** Move a mesh's shared vertices (a joint ring, the waist of a trunk) part of the way back to the bone above. */
/** The vertices of a piece that reach furthest in 14 directions: enough to tell how low it comes however it is turned. */
function extremes(g) {
  const P = g.attributes.position, out = [], v = new THREE.Vector3();
  for (const d of [[1, 0, 0], [0, 1, 0], [0, 0, 1], [1, 1, 1], [1, 1, -1], [1, -1, 1], [1, -1, -1]]) for (const s of [1, -1]) { let best = -1e9, at = 0; for (let i = 0; i < P.count; i++) { const q = (P.getX(i) * d[0] + P.getY(i) * d[1] + P.getZ(i) * d[2]) * s; if (q > best) { best = q; at = i; } } out.push(new THREE.Vector3().fromBufferAttribute(P, at)); }
  return out;
}
function skin(m, rel) {
  const u = m.userData, e = rel.elements, P = m.geometry.attributes.position.array, N = m.geometry.attributes.normal.array, p0 = u.p0, n0 = u.n0, W = u.w;
  for (let v = 0, i = 0; v < W.length; v++, i += 3) { const w = W[v]; if (!w) continue; const x = p0[i], y = p0[i + 1], z = p0[i + 2], a = n0[i], b = n0[i + 1], c = n0[i + 2];
    P[i] = x + (e[0] * x + e[4] * y + e[8] * z + e[12] - x) * w; P[i + 1] = y + (e[1] * x + e[5] * y + e[9] * z + e[13] - y) * w; P[i + 2] = z + (e[2] * x + e[6] * y + e[10] * z + e[14] - z) * w;
    N[i] = a + (e[0] * a + e[4] * b + e[8] * c - a) * w; N[i + 1] = b + (e[1] * a + e[5] * b + e[9] * c - b) * w; N[i + 2] = c + (e[2] * a + e[6] * b + e[10] * c - c) * w; }
  m.geometry.attributes.position.needsUpdate = true; m.geometry.attributes.normal.needsUpdate = true;
}
/** Hang a skirt over the legs. Each vertex keeps its direction from the hips and is moved out to clear every part of a leg at or above its own height
 *  (D.pts: [x, z, depth, radius] in the hips' frame), so the cloth tents over a raised knee and covers the legs of a figure sitting down. */
function drape(m, D, e, low) {
  const u = m.userData, P = m.geometry.attributes.position.array, p0 = u.p0;
  for (let i = 0; i < p0.length; i += 3) { const x = p0[i], y = p0[i + 1], z = p0[i + 2], f = Math.max(0, Math.min(1, -y / (0.3 * D.d))), kk = f * f * (3 - 2 * f), r0 = Math.hypot(x, z);
    if (!kk || r0 < 1e-4) { P[i] = x; P[i + 1] = y; P[i + 2] = z; continue; }
    const dx = x / r0, dz = z / r0, d = -y * D.sy, th = Math.atan2(dx, dz), half = Math.PI / 8; let need = r0 * D.wide, top = 1e9; // the skirt has 8 sides: a vertex answers for the whole eighth of a turn around it, or the flat between two vertices would cut the leg
    for (const q of D.pts) if (q[2] <= d + 0.1 * D.d) { const l = Math.hypot(q[0], q[1]), a = Math.abs(Math.atan2(Math.sin(th - Math.atan2(q[0], q[1])), Math.cos(th - Math.atan2(q[0], q[1])))); if (a < 1.9) { const n = (l * Math.cos(Math.max(0, a - half)) + q[3]) / Math.cos(half); if (n > need) need = n; if (a < 0.9) top = Math.min(top, q[2] - q[3] * 1.6 - 0.01 * D.d); } }
    const len = Math.hypot(r0 - D.rt, y); need = Math.min(need, Math.max(r0 * D.wide, D.rt + len * 1.15)); // cloth is only so long: a leg that reaches further comes out from under the hem
    const fr = Math.max(0, Math.min(1, (-y / D.d - 0.6) / 0.4)), d1 = top < d ? Math.min(d, top + Math.max(0, Math.hypot(r0 - D.rt, y) * 1.2 - Math.hypot(need - D.rt, Math.max(0, top))) * fr * fr * (3 - 2 * fr)) : d; // only the hem hangs: the rings above it rest on the leg // cloth pushed out by a leg lies over it, and only what length is left hangs below the leg
    const r = r0 + (need - r0) * kk; let X = dx * r, Y = y + (-d1 - y) * kk, Z = dz * r;
    if (e) { const h = e[1] * X + e[5] * Y + e[9] * Z + e[13]; if (h < low) { const up = low - h; X += e[1] * up; Y += e[5] * up; Z += e[9] * up; } } // cloth that reaches the floor lies on it
    P[i] = X; P[i + 1] = Y; P[i + 2] = Z; }
  m.geometry.attributes.position.needsUpdate = true;
}
/** Put a figure's pieces where its bones are. fig.base: where the figure stands; fig.flat: squashed flat by a stomp. */
function poseFigure(fig) {
  const st = fig.st, sc = st.scale || [1, 1, 1]; _base.copy(fig.base).scale(_sc.set(sc[0], sc[1] * (fig.flat ?? 1), sc[2]));
  if (st.ground && !fig.bind) { // standing, sitting, lying: the lowest point of the figure rests on the floor
    let low = st.rest ? 1e9 : 0; for (const m of fig.meshes) { const u = m.userData, e = st.M[u.bone].elements; if (u.bone === 'skirt' || (st.stowed && u.bone.startsWith('prop')) || fig.R.loose?.has(u.bone)) continue; for (const v of u.ext) low = Math.min(low, e[1] * v.x + e[5] * v.y + e[9] * v.z + e[13]); }
    if (low < 0 || (st.rest && low < 1e8)) for (const b of Object.keys(st.M)) st.M[b].elements[13] -= low;
  }
  for (const m of fig.meshes) { const u = m.userData; m.matrix.multiplyMatrices(_base, st.M[u.bone]); m.matrixWorldNeedsUpdate = true; if (!m.parent && fig.home) m.matrixWorld.multiplyMatrices(fig.home.matrixWorld, m.matrix); /* a piece drawn as part of the whole is not in the scene, but the checks still ask where it is */ if (u.bone === 'skirt' && u.p0) drape(m, st.drape || { sy: 1, wide: 1, pts: [], d: 1, rt: 0 }, st.ground && !fig.bind ? st.M.skirt.elements : null, fig.R.H * 0.004); else if (u.w && !fig.R.beast) skin(m, parentRel(fig.R, st, u.bone, _rel)); }
  for (const B of fig.batches || []) fillBatch(B, st, _base);
}
/** Advance every figure in a group. A figure plays fig.clip with fig.inp (see anim.js update); fig.bind shows it as modelled, unposed. */
const TALKS = new Set(['talk', 'laugh', 'cheer', 'yawn', 'scared', 'angry']);
function stepFigures(target, dt) {
  for (const fig of target.userData.figs || []) {
    const st = fig.st;
    if (fig.bind) { for (const b of Object.keys(st.M)) st.M[b].makeTranslation(fig.R.o[b].x, fig.R.o[b].y, fig.R.o[b].z); st.scale = [1, 1, 1]; st.drape = null; }
    else { const C = fig.R.clips; if (fig.clip) play(st, C[fig.clip] ? fig.clip : 'idle', false, C); if (fig.loop && st.done && st.t > C[st.clip].dur + 0.5) play(st, st.clip, true, C); update(fig.R, st, dt, fig.inp || {}); }
    fig.talk = !fig.bind && TALKS.has(st.clip);
    poseFigure(fig);
  }
}
/** Per-frame motion: sprites face the camera, limbs swing, pickups bob, the backdrop follows the camera. walkK: 0 to 1 how much of the walk cycle to play. */
/** Turn a tube about its joint, leaving the ring that it shares with the limb above where it is: the skin stretches across the joint, as in the games. */
function fold(m, b) {
  const u = m.userData; if (u.folded === b) return; u.folded = b;
  const P = m.geometry.attributes.position, N = m.geometry.attributes.normal, c = Math.cos(b), s = Math.sin(b);
  for (const [A, src] of [[P, u.p0], [N, u.n0]]) { const d = A.array; for (let i = 0, v = 0; i < d.length; i += 3, v++) { const y = src[i + 1], z = src[i + 2]; if (u.fixed[v]) { d[i + 1] = y; d[i + 2] = z; } else { d[i + 1] = y * c - z * s; d[i + 2] = y * s + z * c; } } A.needsUpdate = true; }
}
function animate(target, walkK, phase) {
  for (const m of target.children) {
    const u = m.userData; if (u.whole) continue;
    if (m.material.userData.mouth) { // the mouth opens and shuts while its owner talks: the open mouth is a second texture, swapped in as the eyelids are
      if (!u.mouthHook) { u.mouthHook = true; m.onBeforeRender = () => { const mat = m.material, f = m.userData.fig, tt = TIME.value * 13 + (f ? (f.x || 0) * 3 + (f.z || 0) : 0), open = f && f.talk && Math.sin(tt) + Math.sin(tt * 0.63) > 0.1; mat.uniforms.map.value = mat.userData.lids[open ? 1 : 0]; mat.uniformsNeedUpdate = true; }; }
    } else if (m.material.userData.lids) m.material.uniforms.map.value = m.material.userData.lids[(TIME.value + (m.parent.id % 5) * 0.7) % 3.4 > 3.26 ? 1 : 0];
    if (u.sky) m.position.copy(camera.position);
    if (u.billboard) { m.getWorldPosition(tmp); m.rotation.y = Math.atan2(camera.position.x - tmp.x, camera.position.z - tmp.z) - target.rotation.y; }
    if (u.bob) m.position.y = u.y0 + 0.12 * Math.sin(TIME.value * 3 + m.position.x);
    if (u.spin) m.rotation[u.spin[0]] = TIME.value * u.spin[1] * Math.PI * 2;
    if (u.sway) m.rotation[u.billboard ? 'z' : 'y'] = (u.ry || 0) + u.sway * (Math.sin(TIME.value * 1.7 + m.position.x) + 0.4 * Math.sin(TIME.value * 4.1 + m.position.z));
    if (u.tag === 'flame' && m.visible) { const k = 1 + 0.12 * Math.sin(TIME.value * 17 + m.position.x * 5); m.scale.set(2 - k, k, 1); }
    if (u.anim) { // actors walk on their own clock
      const a = u.actor, k = u.anim.always ? 1 : a ? a.moving : walkK, ph = (u.anim.always ? TIME.value * 7 * u.anim.rate : a ? a.phase : phase) + u.anim.phase, th = u.anim.amp * k * Math.sin(ph);
      if (u.off) { // forearm or shin: carried round by the limb above, then folded at its own joint
        const b = u.bend * k * Math.max(0, Math.sin(ph + u.lag)), c = Math.cos(th), s = Math.sin(th), [ox, oy, oz] = u.off, ly = oy * c - oz * s, lz = oy * s + oz * c, cy = Math.cos(m.rotation.y), sy = Math.sin(m.rotation.y);
        m.position.set(u.base.x + ox * cy + lz * sy, u.base.y + ly * m.scale.y, u.base.z - ox * sy + lz * cy);
        if (u.fixed) { m.rotation.x = th; fold(m, b); } else m.rotation.x = th + b;
      } else m.rotation[u.anim.axis] = th;
    }
  }
}

function rebuildScene() {
  clearGroup(group);
  const built = ASSETS[state.asset].build(state.slots[0].seed, state.display.shade, state.tweaks[state.asset]);
  if (ASSETS[state.asset].tweaks) $('shapeInfo').textContent = `${built.reduce((n, p) => n + p.geometry.attributes.position.count / 3, 0)} triangles in ${built.length} pieces. Ocarina's townsfolk have about 400, Mario about 750.`;
  addMeshes(built, group, (i) => tex[i], state.display.shade, !!ASSETS[state.asset].character);
  if (ASSETS[state.asset].character) addMeshes([{ shadow: true, geometry: blobShadow(0, 0.01, 0, 0.45) }], group);
  walk.solids = group.children.filter((m) => !m.userData.nonsolid && m.material.uniforms.cut.value < 0); // sprites, shadows and see-through cards do not block walking
  buildActors(built);
  if (walk.on) buildAvatar();
  fillClips();
}

function drawSwatches() {
  const t = tex[state.slot], r = t.result;
  for (const [id, n] of [['sw1', 1], ['sw3', 3]]) {
    const cv = $(id), z = Math.floor(192 / (Math.max(r.width, r.height) * n)) || 1;
    cv.width = r.width * n * z; cv.height = r.height * n * z;
    const g = cv.getContext('2d'); g.imageSmoothingEnabled = false;
    for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) g.drawImage(t.canvas, x * r.width * z, y * r.height * z, r.width * z, r.height * z);
  }
  const m = r.meta, bytes = tmemBytes(r.width, r.height, m.format);
  const an = m.anim, beh = [an.scroll && (an.scroll2 ? 'two scrolling layers' : 'scrolls'), an.glow && 'glows (ignores shading)', an.shine && 'shiny'].filter(Boolean).join(', ');
  $('info').textContent = (beh ? `In game: ${beh}. ` : '') + `${r.width}×${r.height} ${m.format.toUpperCase()}${m.colors ? `, ${m.colors} colours` : ''}: ${bytes} bytes of the N64's 4096-byte texture memory${bytes > 4096 ? ' (too big for real hardware)' : ''}.`;
}

function refresh(what = 'slot') {
  if (what === 'all') state.slots.forEach((_, i) => regen(i)); else if (what === 'slot') regen(state.slot);
  rebuildScene(); drawSwatches();
}

// ---- UI
state.clip = 'walk';
$('sheetBtn').onclick = () => sheet(3, group.rotation.y + 0.6);
/** The animations of the figure on show, in the Animation list. People share one set; each kind of monster has its own. */
function clipsOnShow() { return [...(group.userData.figs || [])][0]?.R.clips || CLIPS; }
function fillClips() {
  const sel = $('clip'), C = clipsOnShow(); if (sel._for !== C) { sel._for = C; sel.innerHTML = ''; for (const gname of [...new Set(Object.values(C).map((c) => c.group || 'Animations'))]) { const og = document.createElement('optgroup'); og.label = gname; for (const [name, c] of Object.entries(C)) if ((c.group || 'Animations') === gname) og.append(new Option(c.label, name)); sel.append(og); } }
  if (!C[state.clip]) state.clip = C.walk ? 'walk' : C.move ? 'move' : Object.keys(C)[0]; sel.value = state.clip;
}
$('clip').onchange = () => { state.clip = $('clip').value; $('animate').checked = true; };
const fill = (sel, entries) => { sel.innerHTML = ''; for (const [v, l] of entries) sel.add(new Option(l, v)); };
fill($('style'), Object.entries(STYLES).map(([k, v]) => [k, v.label]));
for (const [label, set] of [['Objects', PROPS], ['Characters', CHARACTERS], ['Monsters', MONSTERS], ['Test worlds', WORLDS]]) { const g = document.createElement('optgroup'); g.label = label; for (const [k, v] of Object.entries(set)) g.append(new Option(v.label, k)); $('asset').append(g); }
for (const cat of CATEGORIES) { const g = document.createElement('optgroup'); g.label = cat; for (const [k, v] of Object.entries(MATERIALS)) if (v.cat === cat) g.append(new Option(v.label, k)); $('material').append(g); }
fill($('overlay'), Object.entries(OVERLAYS).map(([k, v]) => [k, v.label]));
fill($('format'), Object.entries(FORMATS));
for (const id of ['w', 'h']) fill($(id), [8, 16, 32, 64, 128].map((n) => [n, `${n} px`]));
for (const [k, label, min, max, step] of SLIDERS) {
  const l = document.createElement('label');
  l.innerHTML = `${label} <input type="range" id="p_${k}" min="${min}" max="${max}" step="${step}"><output></output>`;
  $('sliders').append(l);
  l.querySelector('input').addEventListener('input', (e) => { state.slots[state.slot][k] = +e.target.value; l.querySelector('output').textContent = e.target.value; refresh(); });
}
const hex = (c) => '#' + c.map((v) => Math.round(v * 255).toString(16).padStart(2, '0')).join('');
const unhex = (s) => [1, 3, 5].map((i) => parseInt(s.slice(i, i + 2), 16) / 255);

// ---- character shape sliders: built for whichever character is showing
/** Put the swapped features' textures in place: skin, hair and eye colour, eye and mouth style, outfit. */
function relook() { const a = ASSETS[state.asset], seed = state.slots[0]?.seed || 1; state.slots = restyle(a, state.tweaks[state.asset]).map((sp) => ({ seed, ...sp })); state.slot = Math.min(state.slot, state.slots.length - 1); refresh('all'); syncUI(); }
function shapeUI() {
  const a = ASSETS[state.asset], box = $('shapeSliders'), t = state.tweaks[state.asset] || {};
  $('shape').style.display = a.tweaks ? '' : 'none'; box.innerHTML = ''; if (!a.tweaks) return;
  const sw = $('swapBox'); sw.innerHTML = '';
  if (a.swaps) {
    for (const [k, label, choices] of FEATURES) {
      const l = document.createElement('label'); l.className = 'wide'; l.innerHTML = `${label} <select></select>`; const sel = l.querySelector('select'); fill(sel, choices); sel.value = t[k] ?? '-'; sw.append(l);
      sel.onchange = () => { const tw = (state.tweaks[state.asset] ||= {}); if (sel.value === '-') delete tw[k]; else tw[k] = sel.value; if (k === 'outfit') for (const c of ['mainColor', 'secondColor', 'trimColor']) delete tw[c]; shapeUI(); relook(); };
    }
    for (const [k, label] of COLOURS) {
      const l = document.createElement('label'); l.className = 'wide'; l.innerHTML = `${label} <span class="row" style="margin:0"><input type="color" value="${t[k] ? hex(t[k]) : '#808080'}"><button>Own</button></span>`; sw.append(l);
      l.querySelector('input').oninput = (e) => { (state.tweaks[state.asset] ||= {})[k] = unhex(e.target.value); relook(); };
      l.querySelector('button').onclick = () => { if (state.tweaks[state.asset]) delete state.tweaks[state.asset][k]; shapeUI(); relook(); };
    }
  }
  for (const [k, label, min, max, step, neutral] of a.tweaks) {
    const l = document.createElement('label'), val = t[k] ?? neutral;
    l.innerHTML = `${label} <input type="range" min="${min}" max="${max}" step="${step}" value="${val}"><output>${+(+val).toFixed(2)}</output>`; box.append(l);
    l.querySelector('input').addEventListener('input', (e) => { (state.tweaks[state.asset] ||= {})[k] = +e.target.value; l.querySelector('output').textContent = e.target.value; rebuildScene(); });
  }
}
$('shapeReset').onclick = () => { delete state.tweaks[state.asset]; shapeUI(); relook(); };
$('shapeRandom').onclick = () => { state.tweaks[state.asset] = vary(ASSETS[state.asset], Math.floor(Math.random() * 1e6)); // a new individual from one number
  shapeUI(); relook(); };

function syncUI() {
  const p = resolve({ ...state.slots[state.slot], style: state.style });
  $('style').value = state.style; $('asset').value = state.asset; $('material').value = p.material; $('seed').value = p.seed;
  $('overlay').value = p.overlay; $('w').value = p.w; $('h').value = p.h; $('format').value = p.format; $('rot').checked = !!p.rot;
  for (const [k] of SLIDERS) { const el = $('p_' + k); el.value = p[k]; el.nextElementSibling.textContent = +(+p[k]).toFixed(3); }
  const r = tex[state.slot]?.result;
  if (r) { // show the colours actually in use
    const px = r.data, mid = [0, 0, 0]; for (let i = 0; i < px.length; i += 4) for (let k = 0; k < 3; k++) mid[k] += px[i + k] / 255 / (px.length / 4);
    $('colorA').value = p.colorA ? hex(p.colorA) : hex(mid.map((v, k) => v * r.meta.tint[k])); $('colorB').value = p.colorB ? hex(p.colorB) : '#808080';
  }
  $('filter').value = state.display.filter; $('wrap').value = state.display.wrap; $('shade').value = state.display.shade; $('shade').nextElementSibling.textContent = state.display.shade;
  $('slots').innerHTML = '';
  if (state.slots.length > 4) { // worlds use many textures: a list instead of tabs
    const sel = document.createElement('select'); sel.style.flex = '1';
    state.slots.forEach((s, i) => sel.add(new Option(`Texture ${i + 1} of ${state.slots.length}: ${MATERIALS[s.material].label}${s.overlay && s.overlay !== 'none' ? ' + ' + OVERLAYS[s.overlay].label.toLowerCase() : ''}`, i)));
    sel.value = state.slot; sel.onchange = () => { state.slot = +sel.value; syncUI(); drawSwatches(); }; $('slots').append(sel);
  } else
  state.slots.forEach((s, i) => { const b = document.createElement('button'); b.textContent = `Texture ${i + 1}: ${MATERIALS[s.material].label}`; b.className = i === state.slot ? 'on' : ''; b.onclick = () => { state.slot = i; syncUI(); drawSwatches(); }; $('slots').append(b); });
}

function setAsset(name) {
  state.asset = name; state.slot = 0;
  const a = ASSETS[name];
  if (walk.on) setWalk(false);
  $('explore').style.display = a.world ? '' : 'none'; $('worldSeed').style.display = a.seeded ? '' : 'none';
  if (a.seeded) { a.seed = state.wseed; $('wseed').value = a.seed; } // a generated world is built, and its textures listed, for this number
  if (a.world) { state.style = a.style; const st = STYLES[a.style]; state.display = { filter: st.filter, wrap: st.wrap, shade: st.shade }; $('spin').checked = false; }
  group.rotation.y = 0; renderer.setClearColor(a.sky ?? SKY);
  const [pos, target] = a.view || [[5, 3.6, 6.5], [0, 1.1, 0]]; camera.position.set(...pos); controls.target.set(...target);
  state.slots = (a.slots ? restyle(a, state.tweaks[name]) : []).map((sp) => ({ seed: state.slots[0]?.seed || 1, ...(typeof sp === 'string' ? { material: sp } : sp) }));
  refresh('all'); syncUI(); shapeUI();
}
function setStyle(name) {
  state.style = name; const st = STYLES[name];
  state.display = { filter: st.filter, wrap: st.wrap, shade: st.shade };
  state.slots = state.slots.map((s) => ({ material: s.material, seed: s.seed, rot: s.rot, overlay: s.overlay, overlayAmount: s.overlayAmount })); // drop overrides so the look's numbers apply
  refresh('all'); syncUI();
}
const set = (k, v) => { state.slots[state.slot][k] = v; refresh(); syncUI(); };
$('style').onchange = (e) => setStyle(e.target.value);
$('asset').onchange = (e) => setAsset(e.target.value);
$('material').onchange = (e) => { const s = state.slots[state.slot]; state.slots[state.slot] = { material: e.target.value, seed: s.seed, overlay: s.overlay, overlayAmount: s.overlayAmount }; refresh(); syncUI(); };
$('overlay').onchange = (e) => set('overlay', e.target.value);
$('seed').onchange = (e) => set('seed', Math.max(1, +e.target.value | 0));
$('reroll').onclick = () => set('seed', 1 + Math.floor(Math.random() * 99999));
$('w').onchange = (e) => set('w', +e.target.value); $('h').onchange = (e) => set('h', +e.target.value);
$('format').onchange = (e) => set('format', e.target.value);
$('rot').onchange = (e) => set('rot', e.target.checked);
$('colorA').oninput = (e) => set('colorA', unhex(e.target.value)); $('colorB').oninput = (e) => set('colorB', unhex(e.target.value));
$('resetA').onclick = () => set('colorA', null); $('resetB').onclick = () => set('colorB', null);
for (const k of ['filter', 'wrap']) $(k).onchange = (e) => { state.display[k] = e.target.value; refresh('none'); };
$('shade').oninput = (e) => { state.display.shade = +e.target.value; e.target.nextElementSibling.textContent = e.target.value; refresh('none'); };
$('lowres').onchange = resize;
$('bump').onchange = (e) => { BUMP.value = e.target.checked ? 1 : 0; LAMP.value = BUMP.value && walk.on ? 1 : 0; refresh('all'); if (walk.on) buildAvatar(); };
$('explore').onclick = () => setWalk(!walk.on);
const setWorld = (n) => { const on = walk.on; state.wseed = Math.max(1, n | 0); setAsset(state.asset); if (on) setWalk(true); }; // another generated world of the same kind; if you were on foot you stay on foot
$('wseed').onchange = (e) => setWorld(+e.target.value); $('newWorld').onclick = () => setWorld(1 + Math.floor(Math.random() * 99999));

// ---- export
function download(blob, name) { const a = document.createElement('a'); a.href = URL.createObjectURL(blob); a.download = name; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 2000); }
const pngBlob = (canvas) => new Promise((res) => canvas.toBlob(res, 'image/png'));
const texName = (i) => `${state.style}_${state.slots[i].material}_${state.slots[i].seed}`;
$('savePng').onclick = async () => download(await pngBlob(tex[state.slot].canvas), texName(state.slot) + '.png');
$('saveNormal').onclick = async () => download(await pngBlob(tex[state.slot].ncanvas), texName(state.slot) + '_n.png');
$('saveGlb').onclick = () => {
  const out = new THREE.Group();
  const mats = {}, mk = (i, double) => {
    const t = new THREE.CanvasTexture(tex[i].canvas); t.magFilter = THREE.NearestFilter; t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; t.colorSpace = THREE.SRGBColorSpace; t.name = texName(i);
    const m = tex[i].result.meta; setWrap(t, m); t.flipY = false;
    return new THREE.MeshBasicMaterial({ map: t, vertexColors: true, color: new THREE.Color(...m.tint), alphaTest: m.alpha ? 0.5 : 0, side: double ? THREE.DoubleSide : THREE.FrontSide, name: texName(i),
      userData: Object.keys(m.anim).length ? { n64: m.anim } : {} }); // scroll / glow / shine hints, written as glTF extras
  };
  group.children.flatMap((m) => m.userData.pieces || [m]).forEach((mesh, n) => {
    if (mesh.userData.shadow || mesh.userData.sky) return; // viewer-only helpers
    const g = mesh.geometry.clone(), uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setY(i, 1 - uv.getY(i)); // glTF has V pointing down
    const { slot, double } = mesh.userData, key = slot + (double ? 'd' : ''), m = new THREE.Mesh(g, mats[key] || (mats[key] = mk(slot, double))); m.name = `${state.asset}_${n}${mesh.userData.billboard ? '_billboard' : ''}`; m.position.copy(mesh.position); m.rotation.set(0, mesh.userData.ry, 0); out.add(m);
    if (mesh.userData.fig) { const u = mesh.userData, o = u.fig.R.o[u.bone]; if (u.p0) { g.attributes.position.array.set(u.p0); g.attributes.normal.array.set(u.n0); } g.translate(o.x, o.y, o.z); m.name += '_' + u.bone; m.position.set(0, 0, 0); m.rotation.set(0, 0, 0); m.applyMatrix4(u.fig.base); } // a figure is saved as modelled, each piece named after its bone
  });
  new GLTFExporter().parse(out, (buf) => download(new Blob([buf], { type: 'model/gltf-binary' }), `${state.asset}_${state.style}_${state.slots[0].seed}.glb`), (e) => alert('GLB export failed: ' + e), { binary: true });
};

const CRC = (() => { const t = new Uint32Array(256); for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; t[n] = c; } return (b) => { let c = -1; for (const v of b) c = t[(c ^ v) & 255] ^ (c >>> 8); return ~c >>> 0; }; })();
function zip(files) { // store-only zip
  const enc = new TextEncoder(), parts = [], central = []; let off = 0;
  for (const [name, data] of files) {
    const n = enc.encode(name), crc = CRC(data), h = new DataView(new ArrayBuffer(30));
    h.setUint32(0, 0x04034b50, true); h.setUint16(4, 20, true); h.setUint32(14, crc, true); h.setUint32(18, data.length, true); h.setUint32(22, data.length, true); h.setUint16(26, n.length, true);
    const c = new DataView(new ArrayBuffer(46));
    c.setUint32(0, 0x02014b50, true); c.setUint16(4, 20, true); c.setUint16(6, 20, true); c.setUint32(16, crc, true); c.setUint32(20, data.length, true); c.setUint32(24, data.length, true); c.setUint16(28, n.length, true); c.setUint32(42, off, true);
    parts.push(h.buffer, n, data); central.push(c.buffer, n); off += 30 + n.length + data.length;
  }
  const size = central.reduce((s, b) => s + b.byteLength, 0), e = new DataView(new ArrayBuffer(22));
  e.setUint32(0, 0x06054b50, true); e.setUint16(8, files.length, true); e.setUint16(10, files.length, true); e.setUint32(12, size, true); e.setUint32(16, off, true);
  return new Blob([...parts, ...central, e.buffer], { type: 'application/zip' });
}
$('savePack').onclick = async () => {
  const files = [], manifest = [], cv = document.createElement('canvas'), seed = state.slots[state.slot].seed;
  for (const material of Object.keys(MATERIALS)) {
    const r = generate({ style: state.style, material, seed }); cv.width = r.width; cv.height = r.height;
    cv.getContext('2d').putImageData(new ImageData(r.data, r.width, r.height), 0, 0);
    const name = `${state.style}_${material}_${seed}.png`;
    files.push([name, new Uint8Array(await (await pngBlob(cv)).arrayBuffer())]); manifest.push({ file: name, normal: name.replace('.png', '_n.png'), ...r.meta });
    cv.getContext('2d').putImageData(new ImageData(r.normal, r.width, r.height), 0, 0);
    files.push([name.replace('.png', '_n.png'), new Uint8Array(await (await pngBlob(cv)).arrayBuffer())]);
  }
  files.push(['manifest.json', new TextEncoder().encode(JSON.stringify(manifest, null, 1))]);
  download(zip(files), `n64-textures_${state.style}_${seed}.zip`);
};

// ---- first-person walk mode for the test worlds
const EYE = 1.05, RADIUS = 0.3, STEP = 0.55;
const walk = { on: false, feet: new THREE.Vector3(), vy: 0, yaw: 0, pitch: 0, ground: false, keys: new Set(), solids: [], drag: false, third: true, stick: [0, 0], phase: 0, moving: 0, P: makePlayer(), focus: new THREE.Vector3(), lookT: 9 };
const avatar = new THREE.Group(), avatarShadow = new THREE.Group(); scene.add(avatar, avatarShadow); avatar.visible = avatarShadow.visible = false;
const heroName = () => { const n = LINK.get('hero') || ASSETS[state.asset].hero; return CHARACTERS[n] && CHARACTERS[n].build ? n : 'hero'; };
/** The player's body: the hero character with its own textures in the current look, plus a blob shadow. */
function buildAvatar() {
  clearGroup(avatar);
  const name = heroName(), c = CHARACTERS[name], k = state.tweaks[name], t = restyle(c, k).map((sp) => makeTex(sp)); // a world may name who you play (the depot: a realistic adult); #hero=name overrides it
  addMeshes(c.build(state.slots[0].seed, 0, k), avatar, (i) => t[i], state.display.shade, true);
  clearGroup(avatarShadow); addMeshes([{ shadow: true, geometry: blobShadow(0, 0, 0, 0.42) }], avatarShadow);
}
const ray = new THREE.Raycaster(), DOWN = new THREE.Vector3(0, -1, 0), tmp = new THREE.Vector3(), dir = new THREE.Vector3();
function cast(x, y, z, d, far) { ray.set(tmp.set(x, y, z), d); ray.near = 0; ray.far = far; const hs = ray.intersectObjects(walk.solids, false); for (const h of hs) if (h.object.visible) return h; }
function lock() { try { renderer.domElement.requestPointerLock()?.catch?.(() => {}); } catch {} } // refused in some embedded views: dragging still looks around
function spawn() {
  const a = ASSETS[state.asset], [x, z, yaw] = a.spawn || [0, 0, 0], h = cast(x, 60, z, DOWN, 200);
  walk.feet.set(x, h ? h.point.y : 0, z); walk.yaw = yaw; walk.pitch = walk.third ? -0.26 : 0; walk.P = makePlayer(); walk.P.facing = yaw + Math.PI; walk.focus.copy(walk.feet); walk.lookT = 9; if (walk.carry) { walk.carry.held = false; walk.carry.vx = 0; walk.carry.vz = 0; walk.carry.vy = 0; walk.carry = null; }
}
function setWalk(on) {
  walk.on = on; controls.enabled = !on; walk.keys.clear();
  $('explore').textContent = on ? 'Stop exploring (Esc)' : 'Explore on foot'; $('hud').style.display = on ? '' : 'none'; document.body.classList.toggle('walking', on);
  if (on && !$('lowres').checked) { $('lowres').checked = true; resize(); } // exploring shows the picture the console would output
  LAMP.value = on && BUMP.value ? 1 : 0; avatar.visible = avatarShadow.visible = on; if (on) buildAvatar(); walk.stick = [0, 0]; $('stat').style.display = on ? '' : 'none'; if (!on) $('say').style.display = 'none';
  camera.fov = on ? 62 : 45; camera.near = on ? 0.05 : 0.1; camera.updateProjectionMatrix();
  if (on) { $('spin').checked = false; group.rotation.y = 0; group.updateMatrixWorld(true); document.activeElement?.blur(); spawn(); lock(); }
  else { if (document.pointerLockElement) document.exitPointerLock(); const [pos, target] = ASSETS[state.asset].view || [[5, 3.6, 6.5], [0, 1.1, 0]]; camera.position.set(...pos); controls.target.set(...target); }
}
const ENV = { cast, STEP, EYE, RADIUS, ladders: [], water(x, z) { for (const q of walk.pools || []) if (x > q.x0 && x < q.x1 && z > q.z0 && z < q.z1) return q.y; return null; } }, TAU = Math.PI * 2, wrapA = (a) => Math.atan2(Math.sin(a), Math.cos(a)), clampN = (v, a, b) => Math.max(a, Math.min(b, v));
// ---- things that live in a world: gems, people, enemies, signs, lifts and doors (declared by worlds.js, run here)
let actors = [], worldHalf = 60, AC = null;
const game = { gems: 0, total: 0, health: 3, coins: 0, flags: {} };
const SOUNDS = { jump: [320, 620, 0.12, 'square'], double: [380, 760, 0.12, 'square'], triple: [450, 1000, 0.22, 'square'], long: [300, 520, 0.16, 'square'], backflip: [300, 700, 0.2, 'square'], side: [340, 720, 0.18, 'square'], wallkick: [420, 840, 0.1, 'square'],
  gem: [990, 1480, 0.14, 'triangle'], stomp: [300, 90, 0.15, 'square'], hurt: [200, 70, 0.3, 'sawtooth'], pound: [140, 50, 0.2, 'sawtooth'], splash: [900, 200, 0.25, 'triangle'], punch: [240, 160, 0.07, 'square'], throw: [260, 520, 0.12, 'triangle'], spin: [500, 800, 0.1, 'triangle'], coin: [1320, 1760, 0.07, 'square'], heart: [520, 1040, 0.25, 'triangle'], smash: [180, 60, 0.12, 'sawtooth'], cut: [700, 300, 0.06, 'sawtooth'], open: [260, 780, 0.35, 'triangle'], prize: [400, 900, 0.12, 'square'], click: [150, 110, 0.06, 'square'], tick: [1000, 900, 0.03, 'square'], spring: [200, 900, 0.22, 'triangle'], thud: [110, 60, 0.12, 'square'], cluck: [600, 420, 0.07, 'square'], grab: [500, 400, 0.06, 'triangle'], win: [660, 1320, 0.5, 'triangle'] };
function beep(kind) {
  const sd = SOUNDS[kind]; if (!sd || !walk.on) return;
  try { AC = AC || new AudioContext(); const [f0, f1, d, type] = sd, t = AC.currentTime, o = AC.createOscillator(), g = AC.createGain(); o.type = type; o.frequency.setValueAtTime(f0, t); o.frequency.exponentialRampToValueAtTime(f1, t + d); g.gain.setValueAtTime(0.05, t); g.gain.exponentialRampToValueAtTime(0.001, t + d); o.connect(g).connect(AC.destination); o.start(t); o.stop(t + d); } catch {}
}
function buildActors(parts) {
  actors = (parts.ents || []).map((def, id) => ({ def, id, meshes: [], x: def.x, y: def.y, z: def.z, yaw: def.ry || 0, moving: 0, phase: id * 1.7, t: (id * 0.37) % 3, tx: def.x, tz: def.z, walk: false, gone: false, squash: 1, squashT: 0, open: 0, time: id * 1.3, tall: (ASSETS[def.name]?.tall ?? (def.name === 'critter' ? 0.75 : 1.5)) * (def.s || 1), hp: ASSETS[def.name]?.hp ?? 1 }));
  for (const m of group.children) if (m.userData.ent != null) { actors[m.userData.ent].meshes.push(m); m.userData.actor = actors[m.userData.ent]; }
  for (const fig of parts.chars || []) { if (fig.ent != null) actors[fig.ent].fig = fig; else fig.base.makeRotationY(fig.ry).setPosition(fig.x, fig.y, fig.z); fig.clip = 'idle'; fig.inp = {}; if (fig.st) fig.st.t = fig.st.ph = (fig.x * 7.3 + fig.z * 3.1) % 5; } // out of step with each other
  walk.pools = parts.pools || []; ENV.ladders = parts.ladders || []; walk.carry = null; game.coins = 0; game.flags = {};
  for (const a of actors) { a.tags = {}; for (const m of a.meshes) if (m.userData.tag) (a.tags[m.userData.tag] ||= []).push(m); for (const m of a.tags.off || []) m.visible = false; if (a.def.hid) { a.hid = true; for (const m of a.meshes) m.visible = false; } a.by = a.y; }
  sparks.life.fill(0); sparks.geo.attributes.position.array.fill(-999); sparks.geo.attributes.position.needsUpdate = true;
  game.total = actors.filter((a) => a.def.kind === 'gem').length; game.gems = 0; game.health = 3; worldHalf = parts.half || 60;
}
function poseActor(a) {
  const c = Math.cos(a.yaw), s = Math.sin(a.yaw);
  if (a.fig) { a.fig.base.makeRotationY(a.yaw).setPosition(a.x, a.y + (a.lift || 0), a.z); if (a.size && a.size !== 1) a.fig.base.scale(tmp.set(a.size, a.size, a.size)); a.fig.flat = a.squash; }
  for (const m of a.meshes) { if (m.userData.bone) continue; const [px, py, pz] = m.userData.piv; m.position.set(a.x + px * c + pz * s, a.y + py * a.squash, a.z - px * s + pz * c); m.userData.y0 = m.position.y; if (m.userData.base) m.userData.base.copy(m.position); if (!m.userData.billboard) m.rotation.y = a.yaw; m.scale.y = a.squash; }
}
const vanish = (a) => { a.gone = true; for (const m of a.meshes) m.visible = false; };
/** The player is hurt and thrown back from (dx, dz). */
function hurt(P, dx, dz) { if (P.hurt > 0) return; game.health--; P.hurt = 1.3; P.vy = 6; P.ground = false; P.action = 'fall'; P.facing = Math.atan2(-dx, -dz); P.fVel = -5; P.ledge = null; beep('hurt'); if (game.health <= 0) { game.health = 3; spawn(); } }
/** An enemy is landed on or pounded: beaten, or with more than one life knocked back (a slime shrinks). */
function beat(a, quiet) { a.hp = (a.hp ?? 1) - 1; if (!quiet) beep('stomp'); if (a.hp <= 0) { const c = a.fig?.R.clips.die; if (c) { a.st = 'die'; a.tm = 0; a.dieT = Math.min(c.dur || 1, 1.3); } else a.squashT = 0.35; return; } a.st = 'hit'; a.tm = 0; if (ASSETS[a.def.name].ai === 'hopper') a.size = (a.size || 1) * 0.7; }
// ---- small bits that fly: shards, leaves, sparkles, smoke. One pool of square points, as the games use flat sprites for all of it.
const sparks = { n: 400, i: 0, life: new Float32Array(400), vel: new Float32Array(1200), g: new Float32Array(400), geo: new THREE.BufferGeometry() };
sparks.geo.setAttribute('position', new THREE.Float32BufferAttribute(new Float32Array(1200).fill(-999), 3)); sparks.geo.setAttribute('color', new THREE.Float32BufferAttribute(new Float32Array(1200), 3));
sparks.pts = new THREE.Points(sparks.geo, new THREE.PointsMaterial({ size: 0.16, vertexColors: true, sizeAttenuation: true })); sparks.pts.frustumCulled = false; scene.add(sparks.pts);
function spark(x, y, z, vx, vy, vz, c, life, g) { const s = sparks, i = (s.i = (s.i + 1) % s.n), P = s.geo.attributes.position, C = s.geo.attributes.color, k = 0.8 + Math.random() * 0.4; P.setXYZ(i, x, y, z); C.setXYZ(i, c[0] * k, c[1] * k, c[2] * k); s.vel[i * 3] = vx; s.vel[i * 3 + 1] = vy; s.vel[i * 3 + 2] = vz; s.life[i] = life; s.g[i] = g; }
function burst(x, y, z, c, n = 8, v = 3) { for (let i = 0; i < n; i++) { const a = Math.random() * TAU; spark(x, y, z, Math.cos(a) * v * Math.random(), v * (0.5 + Math.random()), Math.sin(a) * v * Math.random(), c, 0.5 + Math.random() * 0.4, 14); } }
function puff(x, y, z, c, rise, life) { spark(x + (Math.random() - 0.5) * 0.3, y, z + (Math.random() - 0.5) * 0.3, 0.25 + (Math.random() - 0.5) * 0.3, rise, (Math.random() - 0.5) * 0.3, c, life, 0); }
function stepSparks(dt) { const s = sparks, P = s.geo.attributes.position; let any = false; for (let i = 0; i < s.n; i++) { if (s.life[i] <= 0) continue; any = true; s.life[i] -= dt; if (s.life[i] <= 0) { P.setY(i, -999); continue; } s.vel[i * 3 + 1] -= s.g[i] * dt; P.setXYZ(i, P.getX(i) + s.vel[i * 3] * dt, P.getY(i) + s.vel[i * 3 + 1] * dt, P.getZ(i) + s.vel[i * 3 + 2] * dt); } if (any || s.dirty) P.needsUpdate = s.geo.attributes.color.needsUpdate = true; s.dirty = any; }
const POUNDED = new Set(['enemy', 'break', 'chest', 'prize', 'post', 'carry']), SHARDS = { pot: [0.7, 0.4, 0.25], jar: [0.35, 0.45, 0.65], tuft: [0.35, 0.7, 0.25], crate: [0.6, 0.42, 0.2], barrel: [0.55, 0.38, 0.2], bonepile: [0.9, 0.88, 0.78], snowman: [0.95, 0.97, 1], icicles: [0.7, 0.9, 1], drum: [0.7, 0.3, 0.15], fruitcrate: [0.9, 0.5, 0.2], haybale: [0.85, 0.7, 0.3] };
/** What was hidden in something comes out: it hops up from (x, y, z) and can be picked up a moment later. */
function release(a, x = a.x, y = a.y, z = a.z, under = 0) { for (const o of actors) if (o.def.owner === a.id && o.hid && !o.gone) { const ox = (o.def.x - a.def.x) * (under ? 2 : 1), oz = (o.def.z - a.def.z) * (under ? 2 : 1); o.hid = false; o.x = x + ox; o.z = z + oz; o.y = y + 0.1; const h = cast(o.x, y + 1 - under, o.z, DOWN, 6 + under); o.by = h ? Math.min(h.point.y, y) : y; if (o.by < y - 3 - under) o.by = y; o.vy = 6.5; o.pop = 0; for (const m of o.meshes) m.visible = true; poseActor(o); } }
function smash(a) { if (walk.carry === a) walk.carry = null; a.held = false; a.vx = a.vz = a.vy = null; burst(a.x, a.y + 0.4, a.z, SHARDS[a.def.name] || [0.6, 0.6, 0.6], a.def.name === 'tuft' ? 7 : 12, 3.5); beep(a.def.name === 'tuft' ? 'cut' : 'smash'); vanish(a); if (!a.def.once) a.respawn = 40; release(a); }
/** Things that stand still and answer: breakables, chests, prize blocks, posts, buttons, springs and fires. */
function thing(a, d, dt, on, dist, dx, dz, dy, P, p) {
  const k = d.kind, atk = on && P.attack && dist < (P.attack === 'punch' ? 1.35 : 1.0) && dy > -1.2 && dy < 1.3 && (dist < 0.4 || (-dx * Math.sin(P.facing) - dz * Math.cos(P.facing)) / dist > 0.2), pound = a.pounded; a.pounded = 0;
  if (d.rad && on && dist < d.rad + 0.3 && dist > 0.01 && dy > -0.9 && dy < 0.6) { p.x = a.x + (dx / dist) * (d.rad + 0.3); p.z = a.z + (dz / dist) * (d.rad + 0.3); } // it is in the way
  if (k === 'break') { if (atk || pound || (d.name === 'tuft' && on && P.slide && dist < 0.8 && Math.abs(dy) < 0.8)) { smash(a); if (atk && d.name !== 'tuft') P.fVel *= 0.4; } }
  else if (k === 'chest') {
    if (!a.used && (atk || pound)) { a.used = true; a.tm = 0; beep('open'); }
    if (a.used && a.tm < 1) { a.tm = Math.min(1, a.tm + dt * 2); const e = a.tm * a.tm * (3 - 2 * a.tm); for (const m of a.tags.lid || []) m.rotation.x = -1.9 * e; if (a.tm > 0.5 && !a.out) { a.out = true; release(a, a.x + Math.sin(a.yaw) * 1.2, a.y, a.z + Math.cos(a.yaw) * 1.2); burst(a.x, a.y + 0.8, a.z, [1, 0.9, 0.4], 10, 3); } }
  } else if (k === 'prize') {
    const under = on && !P.ground && P.vy > 0 && Math.abs(dx) < 0.62 && Math.abs(dz) < 0.62 && p.y + EYE > a.y - 0.45 && p.y < a.y - 0.6;
    if (!a.used && (under || pound || atk)) { a.used = true; a.tm = 0; beep('prize'); if (under) P.vy = -1; release(a, a.x, a.y + 0.95, a.z, 2.1); for (const m of a.tags.on || []) m.visible = false; for (const m of a.tags.off || []) m.visible = true; }
    if (a.used && a.tm < 0.25) { a.tm += dt; const o = Math.sin(Math.min(1, a.tm / 0.25) * Math.PI) * 0.25; for (const m of a.meshes) if (!m.userData.shadow) m.position.y = m.userData.y0 + o; }
  } else if (k === 'post') {
    if (pound === 2 && (a.sunk || 0) < 3) { a.sunk = (a.sunk || 0) + 1; a.y = d.y - a.sunk * 0.3; beep('thud'); burst(a.x, d.y + 0.1, a.z, [0.55, 0.45, 0.3], 6, 2); if (on && Math.abs(p.x - a.x) < 0.4 && Math.abs(p.z - a.z) < 0.4) p.y = Math.max(d.y, p.y - 0.3); poseActor(a); for (const m of a.meshes) m.updateMatrixWorld(); if (a.sunk === 3) release(a, a.x + 0.9, d.y, a.z); }
  } else if (k === 'button') {
    let down = on && P.ground && dist < 0.6 && Math.abs(dy) < 0.4; if (!down) for (const o of actors) if (o.def.kind === 'carry' && !o.gone && !o.held && o.vx == null && Math.hypot(o.x - a.x, o.z - a.z) < 0.7 && Math.abs(o.y - a.y) < 0.5) down = true;
    if (down && !a.down) { beep('click'); if (d.hold !== 'while') game.flags[d.flag] = d.hold || Infinity; }
    if (d.hold === 'while') game.flags[d.flag] = down ? 1 : 0;
    else if (Number.isFinite(game.flags[d.flag]) && game.flags[d.flag] > 0) { const f0 = game.flags[d.flag], f1 = (game.flags[d.flag] = Math.max(0, f0 - dt)), step = f1 < 3 ? 0.25 : 0.5; if (Math.floor(f0 / step) !== Math.floor(f1 / step)) beep('tick'); }
    a.down = down; const sunk = down || (d.hold == null && game.flags[d.flag] > 0); for (const m of a.tags.plate || []) m.position.y = m.userData.y0 - (sunk ? 0.11 : 0);
  } else if (k === 'spring') {
    if (on && P.ground && dist < 0.6 && Math.abs(dy) < 0.6 && !(a.tm > 0)) { P.vy = d.power || 16; P.ground = false; P.action = 'triple'; P.airT = 0; P.chain = 0; P.slide = null; a.tm = 0.35; beep('spring'); }
    if (a.tm > 0) a.tm -= dt; const o = a.tm > 0 ? Math.sin((a.tm / 0.35) * Math.PI) * 0.3 : 0; for (const m of a.tags.pad || []) m.position.y = m.userData.y0 + o; for (const m of a.tags.coil || []) m.scale.y = 1 + o / 0.3;
  } else if (k === 'fire') {
    const lit = !d.period || (TIME.value + a.id) % d.period < d.period * 0.5, s = d.s || 1; for (const m of a.tags.flame || []) m.visible = lit;
    if (lit && Math.random() < dt * 6) spark(a.x + (Math.random() - 0.5) * 0.3, a.y + 0.6 * s, a.z + (Math.random() - 0.5) * 0.3, 0, 1.5 + Math.random(), 0, [1, 0.6, 0.15], 0.7, -1);
    const [f0, f1] = d.name === 'flamejet' ? [0.2, 1.9] : d.name === 'brazier' ? [1.2, 2.0] : [0, 1.0]; if (lit && on && dist < (d.r || 0.55) * s && dy < f1 * s && dy + 1.2 > f0 * s) hurt(P, dx, dz);
  }
}
/** Small animals that take no part in the game but make a place look inhabited. */
function ambient(a, d, dt, on, dist, p) {
  const t = TIME.value + a.id * 7.31, r = d.r || 3, m = a.meshes[0]; a.tm = (a.tm || 0) + dt;
  if (d.name === 'butterfly' || d.name === 'firefly') {
    const sl = d.name === 'firefly' ? 0.35 : 1; a.x = d.x + r * Math.sin(t * 0.31 * sl + a.id) * Math.cos(t * 0.17 * sl); a.z = d.z + r * Math.cos(t * 0.23 * sl + a.id * 2) * Math.sin(t * 0.13 * sl + 1); a.y = d.y + 0.7 + 0.5 * Math.sin(t * 0.9 * sl) + (d.name === 'firefly' ? 0.5 : 0.15 * Math.sin(t * 9));
    poseActor(a); if (m) { if (d.name === 'butterfly') m.scale.x = 0.25 + 0.75 * Math.abs(Math.sin(t * 13)); else m.visible = Math.sin(t * 2.3) > -0.3; }
  } else if (d.name === 'bird') { // pecks about on the ground, flies off when you come near, and comes back when you have gone
    if (a.st == null) { a.st = 'peck'; a.x = d.x + Math.cos(a.id * 2.4) * r * 0.5; a.z = d.z + Math.sin(a.id * 2.4) * r * 0.5; a.hx = a.x; a.hz = a.z; }
    if (a.st === 'peck') { const hop = Math.max(0, Math.sin(t * 5)) * (Math.sin(t * 0.7) > 0.3 ? 0.12 : 0); a.y = d.y + hop; if (hop > 0.01) { a.x += Math.cos(a.id + Math.floor(t * 0.7)) * dt * 0.5; a.z += Math.sin(a.id + Math.floor(t * 0.7)) * dt * 0.5; } if (on && dist < 4.5) { a.st = 'fly'; a.tm = 0; const q = Math.hypot(a.x - p.x, a.z - p.z) || 1; a.fx = (a.x - p.x) / q; a.fz = (a.z - p.z) / q; beep('cut'); } }
    else if (a.st === 'fly') { a.x += a.fx * 5 * dt; a.z += a.fz * 5 * dt; a.y += 3.2 * dt; if (a.tm > 3) { a.st = 'away'; a.tm = 0; if (m) m.visible = false; } }
    else if (a.st === 'away') { if (a.tm > 5 && (!on || Math.hypot(p.x - a.hx, p.z - a.hz) > 9)) { a.st = 'land'; a.tm = 0; a.x = a.hx; a.z = a.hz; if (m) m.visible = true; } }
    else if (a.st === 'land') { a.y = d.y + 6 * Math.max(0, 1 - a.tm / 1.5); if (a.tm > 1.5) a.st = 'peck'; }
    poseActor(a); if (m) m.scale.y = a.st === 'fly' || a.st === 'land' ? 0.6 + 0.4 * Math.abs(Math.sin(t * 16)) : 1;
  } else if (d.name === 'fish') { // out of sight under the water, except when it jumps
    if (a.vis === undefined) { a.vis = false; if (m) m.visible = false; }
    const cyc = 5 + (a.id % 4), u = ((t % cyc) / 0.9), n = Math.floor(t / cyc), ang = a.id * 1.7 + n * 2.4, vis = u < 1;
    if (vis) { a.x = d.x + Math.cos(ang) * r * 0.6 + Math.cos(ang + 1.6) * (u - 0.5) * 1.6; a.z = d.z + Math.sin(ang) * r * 0.6 + Math.sin(ang + 1.6) * (u - 0.5) * 1.6; a.y = d.y - 0.3 + Math.sin(u * Math.PI) * 1.0; poseActor(a); if (m) m.rotation.z = (0.5 - u) * 2.2; }
    if (vis !== !!a.vis) { a.vis = vis; burst(a.x, d.y + 0.05, a.z, [0.8, 0.92, 1], 5, 1.6); if (m) m.visible = vis; }
  }
}
/** A hen: it wanders, runs from you, can be carried, flutters down when thrown, and lets you down gently if you jump holding it. */
function hen(a, d, dt, on, dist, dx, dz, P) {
  if (a.held) { if (!P.ground && P.vy < -2.6) P.vy = -2.6; a.squash = 1 + 0.08 * Math.sin(TIME.value * 30); if (Math.random() < dt * 0.7) beep('cluck'); return; }
  a.squash = 1; if (a.vx != null) return;
  let speed = 0, yaw = a.yaw;
  if (on && dist < 2.6) { yaw = Math.atan2(-dx, -dz); speed = 2.4; a.t = 0; } else [yaw, speed] = wander(a, d, dt, 1.0);
  a.yaw += clampN(wrapA(yaw - a.yaw), -6 * dt, 6 * dt);
  if (speed) { const sx = Math.sin(a.yaw), sz = Math.cos(a.yaw), nx = a.x + sx * speed * dt, nz = a.z + sz * speed * dt, h = cast(nx, a.y + 0.6, nz, DOWN, 1.2); if (h && Math.abs(h.point.y - a.y) < 0.35 && state.slots[h.object.userData.slot]?.material !== 'lava' && !cast(a.x, a.y + 0.3, a.z, dir.set(sx, 0, sz), 0.5)) { a.x = nx; a.z = nz; a.y = h.point.y; a.squash = 1 + 0.1 * Math.abs(Math.sin(TIME.value * (speed > 1 ? 22 : 9))); } else a.t = 0; }
}
// Who fights whom. Everything that fights belongs to a side; sides that differ attack each other on sight, and every side but the town's attacks the player.
const SIDES = { ghoul: 'undead', bones: 'undead', ghost: 'undead', ogre: 'ogre', knight: 'town', plant: 'plant', spitter: 'plant', ember: 'none', block: 'none' };
const sideOf = (a) => a.def.side || ASSETS[a.def.name]?.side || SIDES[a.def.name] || 'beast', fights = (a) => a.def.kind === 'enemy' || !!a.def.fights;
const hostile = (a, e) => { const x = sideOf(a), y = sideOf(e); return x !== y && x !== 'none' && y !== 'none'; };
/** One creature hurts another: nothing if the other is armoured, hidden or just hit; spikes hurt whoever touches them. */
function harm(a, t, blow) {
  if (t.gone || t.st === 'die' || t.safe > 0 || (t.B && (t.B.gone || t.B.armour))) return;
  if (t.B && t.B.spiky && !blow && !(a.safe > 0)) { a.safe = 0.9; return beat(a, true); }
  t.safe = 0.9; beat(t, true);
}
function revive(a) { const d = a.def; Object.assign(a, { gone: false, x: d.x, y: d.y, z: d.z, hp: ASSETS[d.name]?.hp ?? 1, st: 'idle', tm: 0, size: 1, lift: 0, squash: 1, squashT: 0, shot: null, respawn: null, safe: 0 }); for (const m of a.meshes) m.visible = true; poseActor(a); }
/** Wander about its home spot: returns [way to face, speed]. */
function wander(a, d, dt, v) {
  a.t -= dt; if (a.t <= 0) { a.t = 2 + Math.random() * 3; const r = Math.random() * d.roam, an = Math.random() * TAU; a.tx = d.x + Math.sin(an) * r; a.tz = d.z + Math.cos(an) * r; a.walk = Math.random() < 0.75; }
  const ex = a.tx - a.x, ez = a.tz - a.z; return a.walk && Math.hypot(ex, ez) > 0.25 ? [Math.atan2(ex, ez), v] : [a.yaw, 0];
}
/** A spitter's shot flies on its own once fired. */
function flyShot(a, dt, on, P, p) {
  const s = a.shot; s.t += dt; s.x += s.vx * dt; s.y += s.vy * dt; s.z += s.vz * dt; s.vy -= 4 * dt;
  const e = s.at; if (e && !e.gone && Math.hypot(s.x - e.x, s.z - e.z) < 0.6 && s.y > e.y - 0.2 && s.y < e.y + e.tall + 0.3) { harm(a, e, true); a.shot = null; }
  else if (on && Math.hypot(s.x - p.x, s.z - p.z) < 0.5 && s.y > p.y - 0.2 && s.y < p.y + 1.5) { hurt(P, p.x - s.x, p.z - s.z); a.shot = null; }
  else if (s.t > 2.4 || cast(s.x, s.y + 0.3, s.z, DOWN, 0.3)) a.shot = null;
}
/** What an enemy does this frame. Each kind has its own way (`ai` in monsters.js and characters.js); what it does is what makes it that enemy.
 *  Returns speed, yaw (way to face), clip, and how it can be touched: hot (it hurts), armour (landing on it does nothing), spiky (landing on it hurts),
 *  gone (not there at all), strike (reach of a blow in front of it, this frame), fixed (it does not turn), turn (how fast it turns). */
function brain(a, d, s) {
  const A = ASSETS[d.name], ai = A.ai || 'walker', to = Math.atan2(s.dx, s.dz), leash = Math.hypot(a.x - d.x, a.z - d.z) < (d.roam || 0) + 7, see = s.near && leash;
  const o = { speed: 0, yaw: a.yaw, clip: 'idle', hot: true }, go = (st) => { a.st = st; a.tm = 0; }, st0 = a.st ||= 'idle'; a.tm = (a.tm || 0) + s.dt;
  const roam = (v, clip = 'move') => { const [y, sp] = wander(a, d, s.dt, v); o.yaw = y; o.speed = sp; if (sp) o.clip = clip; };
  const chase = (v, clip = 'move') => { o.yaw = to; o.speed = v; o.clip = clip; };
  if (a.st === 'hit') { o.clip = a.fig?.R.clips.hit ? 'hit' : 'hurt'; o.hot = false; if (a.tm > 0.45) go('idle'); return o; }
  switch (ai) {
    case 'walker': // burr, caterpillar: wanders, runs at you when it sees you
      if (see) chase(2.6, a.fig?.R.clips.angry ? 'angry' : 'move'); else if (d.roam) roam(1.3);
      break;
    case 'stalker': // ghoul: shambles after you and swipes when it reaches you
      if (see) { chase(s.dist > 1.4 ? 2.6 : 0, 'chase'); if (s.dist < 1.5 && a.tm > 1.2) go('strike'); } else if (d.roam) roam(1.1, 'lurch');
      if (a.st === 'strike') { o.clip = 'slash'; o.speed = 0; if (a.tm > 0.2 && a.tm < 0.3) o.strike = 1.7; if (a.tm > 0.6) go('idle'); } else if (!o.speed) o.clip = 'idle';
      break;
    case 'shell': // spiked beetle: cannot be landed on; a ground pound nearby flips it on its back, and then it can
      if (a.pounded) { a.pounded = 0; go('flip'); }
      if (a.st === 'flip') { o.clip = 'flip'; o.hot = false; o.fixed = true; if (a.tm > 4) go('idle'); break; }
      o.spiky = true;
      if (see && !s.P.ground && s.dist < 2.6) { o.clip = 'hide'; o.armour = true; } else if (see) chase(1.5); else if (d.roam) roam(0.9);
      break;
    case 'charger': // chomper: rears back, then hurtles in a straight line; dizzy for a moment if it misses
      if (a.st === 'idle') { if (see && s.dist < 8 && a.tm > 0.8) go('windup'); else if (d.roam) roam(1.2); }
      else if (a.st === 'windup') { o.yaw = to; o.turn = 8; o.clip = 'windup'; if (a.tm > 0.6) go('lunge'); }
      else if (a.st === 'lunge') { o.fixed = true; o.speed = 7.5; o.clip = 'lunge'; if (a.tm > 0.85 || a.blocked) go('dizzy'); }
      else if (a.st === 'dizzy') { o.fixed = true; o.clip = 'dizzy'; o.hot = false; if (a.tm > 1.5) go('idle'); }
      a.blocked = false;
      break;
    case 'hopper': { // spider, slime: gathers itself and jumps at you; only on the ground between jumps
      const sp = d.name === 'slime' ? [1.7, 0.55, 0.75] : [3.6, 1.2, 0.7];
      if (a.st === 'idle') { a.lift = 0; if (a.tm > (see ? 0.5 : 1.6)) { go('crouch'); a.aim = see ? to : a.yaw + (Math.random() - 0.5) * 3; } }
      else if (a.st === 'crouch') { o.clip = 'crouch'; o.yaw = a.aim; o.turn = 9; if (a.tm > 0.35) go('air'); }
      else if (a.st === 'air') { const u = Math.min(1, a.tm / sp[2]); a.lift = 4 * sp[1] * u * (1 - u); o.clip = 'jump'; o.fixed = true; o.speed = see || d.roam ? sp[0] : 0; if (u >= 1) { a.lift = 0; go('land'); } }
      else if (a.st === 'land') { o.clip = 'land'; if (a.tm > 0.3) go('idle'); }
      break; }
    case 'swooper': { // bat: circles overhead, dives through you and climbs away
      const high = 2.3 + 0.15 * Math.sin(TIME.value * 2 + a.id);
      if (a.st === 'idle') { a.lift = high; roam(1.6); if (!o.speed) o.clip = 'idle'; if (see && s.dist < 7 && a.tm > 1.5) go('swoop'); }
      else if (a.st === 'swoop') { const u = Math.min(1, a.tm / 1.7); a.lift = high - (high - 0.55) * Math.sin(Math.PI * u) ** 0.7; o.yaw = to; o.turn = u < 0.5 ? 5 : 1; o.speed = 4.6; o.clip = u < 0.55 ? 'swoop' : 'move'; if (u >= 1) go('idle'); }
      break; }
    case 'biter': // plant: asleep until you come near, then snaps at whatever is in front of it
      if (a.st === 'idle') { if (s.near && s.dist < 5) { o.yaw = to; o.turn = 2.5; if (s.dist < 2.4 && a.tm > 1.1) go('attack'); } else { o.clip = 'sleep'; o.hot = false; } }
      else if (a.st === 'attack') { o.clip = 'attack'; o.fixed = true; if (a.tm > 0.32 && a.tm < 0.5) o.strike = 2.3; if (a.tm > 0.8) go('idle'); }
      o.rad = 0.4;
      break;
    case 'dropper': { // stone face: hangs overhead, falls on whoever walks under it, cannot be hurt
      const high = 2.9; o.fixed = true; o.armour = true; o.hot = false; a.lift ??= high;
      if (a.st === 'idle') { a.lift = high; if (s.on && s.dist < 1.5 && s.dy < 1) go('watch'); }
      else if (a.st === 'watch') { o.clip = 'watch'; if (a.tm > 0.4) go('slam'); }
      else if (a.st === 'slam') { o.clip = 'slam'; const was = a.lift; a.lift = Math.max(0, a.lift - 22 * s.dt); if (was > 0.1 && s.dist < 1.0 && s.p.y < a.y + was && s.p.y + 1.4 > a.y + a.lift) { if (s.actor) harm(a, s.actor, true); else hurt(s.P, s.dx, s.dz); } if (a.tm > 0.6) go('rest'); }
      else if (a.st === 'rest') { o.clip = 'rest'; a.lift = 0; if (a.tm > 1.1) go('rise'); }
      else if (a.st === 'rise') { o.clip = 'rise'; a.lift = Math.min(high, a.lift + 1.9 * s.dt); if (a.lift >= high) go('idle'); }
      o.gone = true; // it is never touched as other enemies are: only being under it when it falls hurts
      break; }
    case 'fader': { // ghost: comes for you only while your back is turned; hides its face, and cannot be touched, when you look at it
      const watched = Math.cos(wrapA(Math.atan2(-s.dx, -s.dz) - s.P.facing)) > 0.35;
      if (see && watched) { o.clip = 'hide'; o.armour = true; o.hot = false; o.yaw = to; }
      else if (see) { chase(2.3); if (s.dist < 1.5) o.clip = 'attack'; } else if (d.roam) roam(0.9);
      break; }
    case 'shooter': { // spitter: shoots from a distance, ducks into the ground when you walk up to it; jump on it from further off
      const scared = s.near && s.dist < 2.7 && s.P.ground; o.rad = 0.45;
      if (a.st === 'idle') go('hidden');
      if (a.st === 'hidden') { o.clip = 'hidden'; o.hot = false; o.armour = true; if (s.near && !scared && s.dist < 11 && a.tm > 0.6) go('rise'); }
      else if (a.st === 'rise') { o.clip = 'rise'; o.yaw = to; if (a.tm > 0.3) go('up'); }
      else if (a.st === 'up') { o.yaw = to; o.turn = 6; if (scared || !s.near) go('hide'); else if (a.tm > 1.5 && !a.shot) go('shoot'); }
      else if (a.st === 'shoot') { o.clip = 'shoot'; o.yaw = to; o.turn = 6; if (a.tm > 0.2 && !a.fired) { a.fired = true; const R = a.fig.R, t0 = R.o.shot, c = Math.cos(a.yaw), sn = Math.sin(a.yaw), v = 7.5, T = Math.max(0.3, s.dist / v); a.shot = { o: [t0.x, t0.y, t0.z], x: a.x + t0.x * c + t0.z * sn, y: a.y + t0.y, z: a.z - t0.x * sn + t0.z * c, vx: sn * v, vz: c * v, vy: (s.p.y + 0.6 - a.y - t0.y) / T + 2 * T, t: 0, at: s.actor }; beep('skid'); } if (a.tm > 0.5) { a.fired = false; go('up'); } }
      else if (a.st === 'hide') { o.clip = 'hide'; o.armour = true; if (a.tm > 0.25) go('hidden'); }
      break; }
    case 'burrower': // digger: tunnels to you as a moving mound, bursts out and snaps, stays up a moment, dives again
      if (a.st === 'idle') go('under');
      if (a.st === 'under') { o.gone = true; o.hot = false; o.clip = 'under'; if (see && a.tm > 1) { chase(3, 'move'); if (s.dist < 1.4) go('surface'); } else if (d.roam) roam(1.4); }
      else if (a.st === 'surface') { o.clip = 'surface'; o.yaw = to; o.hot = a.tm > 0.25; o.gone = !o.hot; if (a.tm > 0.45) go('bite'); }
      else if (a.st === 'bite') { o.clip = 'bite'; o.fixed = true; if (a.tm > 0.2 && a.tm < 0.32) o.strike = 1.5; if (a.tm > 0.5) go('up'); }
      else if (a.st === 'up') { o.yaw = to; o.turn = 2; if (a.tm > 1.5) go('dive'); }
      else if (a.st === 'dive') { o.clip = 'dive'; o.armour = true; if (a.tm > 0.35) go('under'); }
      break;
    case 'leaper': { // ember: waits out of sight, leaps high and falls back; it burns from every side
      o.fixed = true; o.spiky = true;
      if (a.st === 'idle' || a.st === 'wait') { a.st = 'wait'; a.lift = 0; o.clip = 'hidden'; o.gone = true; if (a.tm > 1.3 + (a.id % 3) * 0.4) go('leap'); }
      else { const u = Math.min(1, a.tm / 1.4); a.lift = 4 * 3.0 * u * (1 - u) - 0.3; o.clip = 'leap'; if (u >= 1) go('wait'); }
      break; }
    case 'fighter': // skeleton: keeps its shield up, when landing on it does nothing; drops its guard to strike, and that is the moment
      if (!see) { if (d.roam) roam(1.0, 'walk'); a.st = 'idle'; break; }
      if (a.st === 'idle') { if (s.dist > 1.7) chase(1.9, 'walk'); else go('guard'); }
      else if (a.st === 'guard') { o.yaw = to; o.clip = 'block'; o.armour = true; if (s.dist > 3.2) go('idle'); else if (a.tm > 1.5) go('strike'); }
      else if (a.st === 'strike') { o.clip = 'slash'; o.yaw = to; o.turn = 2; if (a.tm > 0.2 && a.tm < 0.3) o.strike = 2.0; if (a.tm > 0.55) go('open'); }
      else if (a.st === 'open') { o.yaw = to; o.turn = 1.5; if (a.tm > 1.0) go('guard'); }
      break;
    case 'brute': // ogre: slow, hits hard and far, and takes three landings
      if (a.st === 'idle') { if (see) { if (s.dist > 2.2) chase(1.3, 'walk'); else if (a.tm > 0.5) go('chop'); } else if (d.roam) roam(0.8, 'walk'); }
      else if (a.st === 'chop') { o.clip = 'chop'; o.yaw = to; o.turn = 1.5; if (a.tm > 0.3 && a.tm < 0.42) o.strike = 2.7; if (a.tm > 0.65) go('rest'); }
      else if (a.st === 'rest') { o.turn = 1; o.yaw = to; if (a.tm > 1.1) go('idle'); }
      o.rad = 0.7;
      break;
  }
  if (a.st !== st0) a.tm = 0;
  return o;
}
function stepActors(dt) {
  const p = walk.feet, on = walk.on, P = walk.P; let say = '';
  for (const a of actors) {
    if (a.gone) { if (a.respawn != null && (a.respawn -= dt) <= 0 && (!on || Math.hypot(p.x - a.def.x, p.z - a.def.z) > 14)) { revive(a); if (a.def.kind === 'break' || a.def.kind === 'carry') for (const o of actors) if (o.def.owner === a.id && o.def.kind !== 'gem' && o.gone) { o.gone = false; o.hid = true; o.x = o.def.x; o.z = o.def.z; o.y = o.by = o.def.y; } } continue; } // what was beaten comes back once you are well away
    a.safe = Math.max(0, (a.safe || 0) - dt);
    const d = a.def, dx = p.x - a.x, dz = p.z - a.z, dist = Math.hypot(dx, dz), dy = p.y - a.y;
    if (d.kind === 'gem' || d.kind === 'coin' || d.kind === 'heart') { // things to collect; some wait hidden inside a pot, a chest or behind a button
      if (d.flag) { const show = game.flags[d.flag] > 0; if (show === a.hid) { a.hid = !show; for (const m of a.meshes) m.visible = show; if (show) burst(a.x, a.y + 0.6, a.z, [1, 0.9, 0.4], 4, 1.5); } }
      if (a.hid) continue;
      if (a.pop != null) { a.pop += dt; a.vy -= 22 * dt; a.y += a.vy * dt; if (a.y <= a.by) { a.y = a.by; a.pop = null; } poseActor(a); if (a.pop != null && a.pop < 0.25) continue; }
      if (on && dist < (d.kind === 'coin' ? 1.0 : 0.85) && dy > -1.4 && dy < 1.2) {
        vanish(a); burst(a.x, a.y + 0.7, a.z, d.kind === 'heart' ? [1, 0.4, 0.5] : d.kind === 'coin' ? [1, 0.9, 0.3] : [0.5, 0.95, 1], 5, 2);
        if (d.kind === 'gem') { game.gems++; beep(game.gems === game.total ? 'win' : 'gem'); } else if (d.kind === 'coin') { game.coins++; beep('coin'); } else { game.health = Math.min(3, game.health + 1); beep('heart'); }
      }
      continue;
    }
    if (d.kind === 'smoke') { a.t -= dt; if (a.t <= 0) { a.t = d.every || 0.3; puff(a.x, a.y, a.z, d.color || [0.75, 0.75, 0.78], d.rise || 1.4, d.life || 3.5); } continue; }
    if (d.kind === 'amb') { ambient(a, d, dt, on, dist, p); continue; }
    if (d.kind === 'break' || d.kind === 'chest' || d.kind === 'prize' || d.kind === 'post' || d.kind === 'button' || d.kind === 'spring' || d.kind === 'fire') { thing(a, d, dt, on, dist, dx, dz, dy, P, p); continue; }
    if (d.kind === 'sign') { if (on && dist < 2.4 && Math.abs(dy) < 1.5) say = d.say; continue; }
    if (d.kind === 'lift' || d.kind === 'door' || d.kind === 'gate' || d.kind === 'spin' || d.kind === 'fall') { // solid movers: whoever stands on one is carried along
      let f;
      const stood = on && P.floor && a.meshes.includes(P.floor.object);
      if (d.kind === 'spin') { // a turntable: whoever stands on it goes round with it
        const w = (d.rate || 0.5) * dt; a.yaw += w; if (stood) { const ox = p.x - a.x, oz = p.z - a.z, cs = Math.cos(w), sn = Math.sin(w); p.x = a.x + ox * cs + oz * sn; p.z = a.z - ox * sn + oz * cs; P.facing += w; walk.yaw += w; }
        poseActor(a); for (const m of a.meshes) m.updateMatrixWorld(); continue;
      }
      if (d.kind === 'fall') { // a platform that gives way: it shakes, drops, and is back a few seconds later
        if (a.st == null) { if (stood) { a.st = 'shake'; a.tm = 0; } } else a.tm += dt;
        if (a.st === 'shake') { a.x = d.x + Math.sin(a.tm * 60) * 0.03; if (a.tm > 0.7) { a.st = 'drop'; a.tm = 0; a.vy = 0; a.x = d.x; beep('thud'); } }
        else if (a.st === 'drop') { a.vy -= 20 * dt; const ny = a.y + a.vy * dt; if (stood) p.y += ny - a.y; a.y = ny; if (a.tm > 3) { a.st = 'back'; a.tm = 0; a.y = d.y - 4; } }
        else if (a.st === 'back') { a.y = d.y - 4 * Math.max(0, 1 - a.tm / 0.8); for (const m of a.meshes) m.visible = true; if (a.tm > 0.8) { a.y = d.y; a.st = null; } }
        if (a.st === 'drop' && a.tm > 1.2) for (const m of a.meshes) m.visible = false;
        poseActor(a); for (const m of a.meshes) m.updateMatrixWorld(); continue;
      }
      if (d.kind === 'door' || d.kind === 'gate') { a.open += clampN(((d.kind === 'gate' ? game.flags[d.flag] > 0 : on && dist < 5) ? 1 : 0) - a.open, -1.3 * dt, 1.3 * dt); f = a.open * a.open * (3 - 2 * a.open); } else { a.time += dt; f = 0.5 - 0.5 * Math.cos((TAU * a.time) / d.period); }
      const [A, B] = d.path, nx = A[0] + (B[0] - A[0]) * f, ny = A[1] + (B[1] - A[1]) * f, nz = A[2] + (B[2] - A[2]) * f;
      if (stood) { p.x += nx - a.x; p.y += ny - a.y; p.z += nz - a.z; }
      a.x = nx; a.y = ny; a.z = nz; poseActor(a); for (const m of a.meshes) m.updateMatrixWorld();
      continue;
    }
    if (a.st === 'die') { a.tm += dt; a.fig.clip = 'die'; a.fig.inp = { speed: 0 }; if (a.tm > a.dieT + 0.25) { vanish(a); a.respawn = 30; } else { if (a.tm > a.dieT) a.size = (a.size || 1) * Math.max(0, 1 - dt * 8); poseActor(a); } continue; } // beaten: it plays its own end, then is gone
    if (d.kind === 'carry') { // a thing to pick up: at rest, held over the head, or flying
      if (d.fragile && !a.held && a.vx == null && on && ((P.attack && dist < (P.attack === 'punch' ? 1.3 : 0.9) && Math.abs(dy) < 1.2) || a.pounded)) { a.pounded = 0; smash(a); continue; }
      if (d.alive) hen(a, d, dt, on, dist, dx, dz, P);
      if (d.rad && on && !a.held && a.vx == null && dist < d.rad + 0.3 && dist > 0.01 && Math.abs(dy) < 0.6) { p.x = a.x + (dx / dist) * (d.rad + 0.3); p.z = a.z + (dz / dist) * (d.rad + 0.3); }
      if (a.held) { const H = [...(avatar.userData.figs || [])][0]?.R.H || 1.3, e = clampN(((a.heldT += dt) - 0.12) / 0.3, 0, 1), u = e * e * (3 - 2 * e), fx = Math.sin(P.facing), fz = Math.cos(P.facing); a.x = p.x + fx * 0.5 * (1 - u); a.z = p.z + fz * 0.5 * (1 - u); a.y = p.y + H * 1.16 * u + 0.02; a.yaw = P.facing; }
      else if (a.vx != null) {
        a.vy -= 20 * dt; const nx = a.x + a.vx * dt, nz = a.z + a.vz * dt, sp = Math.hypot(a.vx, a.vz);
        if (sp > 0.1 && cast(a.x, a.y + 0.3, a.z, dir.set(a.vx / sp, 0, a.vz / sp), 0.4 + sp * dt)) a.vx = a.vz = 0; else { a.x = nx; a.z = nz; }
        a.y += a.vy * dt;
        if (sp > 2) for (const e of actors) if (e.def.kind === 'enemy' && !e.gone && e.st !== 'die' && Math.hypot(e.x - a.x, e.z - a.z) < 0.95 && a.y > e.y + (e.lift || 0) - 0.5 && a.y < e.y + (e.lift || 0) + e.tall + 0.3) { e.pounded = 2; a.vx *= -0.2; a.vz *= -0.2; a.vy = 3; beep('stomp'); } // what it hits is struck as if landed on
        if (sp > 2) for (const e of actors) if (e !== a && !e.gone && (e.def.kind === 'break' || e.def.kind === 'chest' || (e.def.kind === 'carry' && e.def.fragile && e.vx == null)) && Math.hypot(e.x - a.x, e.z - a.z) < 0.8 && Math.abs(a.y - e.y) < 1.2) { e.pounded = 2; if (e.def.kind === 'carry') smash(e); a.vx *= -0.2; a.vz *= -0.2; }
        if (d.alive && a.vy < -2.5) a.vy = -2.5;
        const h = a.vy < 0 && cast(a.x, a.y + 0.6, a.z, DOWN, 0.6 - a.vy * dt);
        if (h && d.fragile) { a.y = h.point.y; smash(a); continue; }
        if (h) { a.y = h.point.y; a.vx = a.vz = a.vy = null; beep(d.alive ? 'cluck' : 'land'); if (state.slots[h.object.userData.slot]?.material === 'lava') vanish(a); } else if (a.y < -30) vanish(a);
      }
      poseActor(a); for (const m of a.meshes) if (m.userData.shadow) m.visible = !a.held && a.vx == null && !a.gone;
      continue;
    }
    if (a.squashT > 0) { a.squashT -= dt; a.squash = Math.max(0.12, a.squashT / 0.35); if (a.squashT <= 0) { vanish(a); a.respawn = 30; } else poseActor(a); continue; }
    const enemy = fights(a), foe = enemy && sideOf(a) !== 'town', near = on && dist < (enemy ? 9 : 3.4) && Math.abs(dy) < (enemy ? 4 : 2.5); let speed = 0, wantYaw = a.yaw, B = null, T = null, td = foe && near ? dist : 1e9;
    if (enemy) for (const e of actors) if (e !== a && !e.gone && e.st !== 'die' && fights(e) && hostile(a, e) && !(e.B && e.B.gone)) { const dd = Math.hypot(e.x - a.x, e.z - a.z); if (dd < 8 && dd < td - 1.5 && Math.abs(e.y + (e.lift || 0) - a.y) < 3) { td = dd; T = e; } } // it goes for whichever enemy of its side is nearest: you, or another creature
    a.fear = false;
    if (enemy && (foe || T)) {
      const ty = T ? T.y + (T.lift || 0) : 0;
      B = brain(a, d, T ? { dist: td, dx: T.x - a.x, dz: T.z - a.z, dy: ty - a.y, near: true, dt, on: true, P: { ground: !(T.lift > 0.3), facing: T.yaw, vy: 0, action: 'walk', hurt: 0 }, p: { x: T.x, y: ty, z: T.z }, actor: T } : { dist, dx, dz, dy, near, dt, on, P, p });
      speed = B.speed; wantYaw = B.yaw;
      if (T) { const blow = B.strike && td < B.strike && Math.cos(wrapA(Math.atan2(T.x - a.x, T.z - a.z) - a.yaw)) > 0.5, touch = B.hot && !B.gone && td < (B.rad ?? 0.55) + 0.5 && Math.abs(ty - a.y - (a.lift || 0)) < 1.3; if (blow || touch) harm(a, T, blow); }
    } else {
      if (enemy) a.st = 'idle'; // a guard with nobody to fight is one of the townsfolk
      let scare = null, sd = 4.5; if (!enemy) for (const e of actors) if (!e.gone && e.def.kind === 'enemy' && e.st !== 'die' && !(e.B && e.B.gone) && sideOf(e) !== 'none') { const dd = Math.hypot(e.x - a.x, e.z - a.z); if (dd < sd && Math.abs(e.y - a.y) < 2) { sd = dd; scare = e; } }
      if (scare && Math.hypot(a.x - d.x, a.z - d.z) < (d.roam || 0) + 9) { wantYaw = Math.atan2(a.x - scare.x, a.z - scare.z); speed = 3; a.fear = true; a.t = 0; } // townsfolk run from anything that bites
      else if (d.post) { if (a.fig) a.fig.R.sitH = d.sit || 0; speed = 0; wantYaw = d.ry || 0; if (near && dist < 2.7 && d.say) say = d.say; if (near && d.post === 'guard') wantYaw = Math.atan2(dx, dz); } // someone at a post stays there: seated or working they only look round at you, a sentry turns
      else if (near) { wantYaw = Math.atan2(dx, dz); if (dist < 2.7 && d.say) say = d.say; } // people stop and turn to you
      else if (d.roam) [wantYaw, speed] = wander(a, d, dt, 1.1);
    }
    a.B = B;
    if (ASSETS[d.name]?.still) speed = 0; // rooted things turn to face you but stay put
    if (!B || !B.fixed) a.yaw += clampN(wrapA(wantYaw - a.yaw), -(B?.turn ?? 4) * dt, (B?.turn ?? 4) * dt);
    if (speed) { // walk only where there is level ground ahead and no lava
      const sx = Math.sin(a.yaw), sz = Math.cos(a.yaw), nx = a.x + sx * speed * dt, nz = a.z + sz * speed * dt, h = cast(nx, a.y + 0.8, nz, DOWN, 1.5);
      if (h && Math.abs(h.point.y - a.y) < 0.45 && state.slots[h.object.userData.slot]?.material !== 'lava' && !cast(a.x, a.y + 0.5, a.z, dir.set(sx, 0, sz), 0.6)) { a.x = nx; a.z = nz; a.y = h.point.y; } else { a.t = 0; speed = 0; a.blocked = true; }
    }
    a.moving += ((speed ? 1 : 0) - a.moving) * Math.min(1, dt * 8); a.phase += speed * dt * 4;
    if (a.fig) { // people talk and watch you; each enemy plays what its behaviour says
      const f = a.fig, c = Math.cos(a.yaw), sn = Math.sin(a.yaw), close = near && dist < 2.7;
      f.clip = B ? B.clip : a.fear ? (speed ? 'run' : 'scared') : speed ? 'walk' : d.post && !(close && d.say && d.post === 'guard') ? d.post : close && d.say ? 'talk' : 'idle';
      f.inp = { speed, look: near ? new THREE.Vector3(dx * c - dz * sn, dy + 1.0, dx * sn + dz * c) : null, shot: a.shot ? [(a.shot.x - a.x) * c - (a.shot.z - a.z) * sn - a.shot.o[0], a.shot.y - a.y - a.shot.o[1], (a.shot.x - a.x) * sn + (a.shot.z - a.z) * c - a.shot.o[2]] : null };
    }
    if (B && on && !B.gone && foe) { // touching: land on it from above to beat it, unless it is armoured or spiked; anything else hurts
      const top = a.y + (a.lift || 0), ey = p.y - top, rad = (B.rad ?? 0.55) * (d.s || 1) * (a.size || 1) + 0.3, tall = a.tall * (a.size || 1);
      const atk = P.attack, reach = atk === 'punch' ? 1.3 : rad + 0.2;
      if (a.pounded) { if (a.pounded === 2 && !B.armour) beat(a); a.pounded = 0; }
      else if (atk && a.st !== 'hit' && dist < reach && ey > -1.3 && ey < tall + 0.4 && (dist < 0.3 || (-dx * Math.sin(P.facing) - dz * Math.cos(P.facing)) / dist > 0.3)) { // a punch, a dive or a slide kick reaches it first
        if (B.spiky) hurt(P, dx, dz); else if (B.armour) { P.fVel = -3; P.punchT = 0; beep('land'); } else { beat(a); P.fVel *= 0.4; }
      }
      else if (dist < rad && ey > -1.3 && ey < tall + 0.3) { // the player's body, feet to head, meets it
        const above = (P.vy < -0.5 && ey > tall * 0.4) || P.action === 'pound';
        if (above && !B.spiky) { P.vy = walk.keys.has('Space') ? 12 : 8.5; P.ground = false; P.action = 'jump'; P.chain = 1; P.airT = 0; if (B.armour) beep('land'); else beat(a); }
        else if (B.hot || (above && B.spiky)) hurt(P, dx, dz);
      }
      if (B.strike && dist < B.strike && Math.abs(ey) < 1.6 && Math.cos(wrapA(Math.atan2(dx, dz) - a.yaw)) > 0.5) hurt(P, dx, dz); // a blow that reaches further than its body
    }
    if (a.shot) flyShot(a, dt, on, P, p);
    poseActor(a);
  }
  for (const f of group.userData.figs || []) if (f.ent == null) { const dx = p.x - f.x, dz = p.z - f.z, c = Math.cos(f.ry), sn = Math.sin(f.ry); f.inp = { look: on && Math.hypot(dx, dz) < 5 ? new THREE.Vector3(dx * c - dz * sn, p.y + 1.0 - f.y, dx * sn + dz * c) : null }; }
  if (on) {
    $('stat').textContent = `◆ ${game.gems}/${game.total}   ● ${game.coins}   ${'♥'.repeat(game.health)}${'♡'.repeat(3 - game.health)}${game.total && game.gems === game.total ? '   All gems found!' : ''}`;
    $('say').style.display = say ? '' : 'none'; if (say) $('say').textContent = say;
  }
}
/** Picking up, carrying and throwing: the action button takes hold of what is in front of you, and throws what you hold. */
function carrying(inp, dt) {
  const P = walk.P, p = walk.feet, edge = inp.act && !walk.pAct; walk.pAct = inp.act; if (!inp.act) walk.actHeld = false; walk.pickT = Math.max(0, (walk.pickT || 0) - dt); walk.throwT = Math.max(0, (walk.throwT || 0) - dt);
  const fx = Math.sin(P.facing), fz = Math.cos(P.facing), c = walk.carry;
  if (c && (P.hurt > 1.2 || P.swim || P.ladder || P.ledge)) { c.held = false; c.vx = c.vz = c.vy = 0; walk.carry = null; } // knocked out of your hands
  else if (c && edge && !walk.pickT) { c.held = false; c.vx = fx * (7 + P.fVel * 0.6); c.vz = fz * (7 + P.fVel * 0.6); c.vy = 4.2; walk.carry = null; walk.throwT = 0.42; beep('throw'); walk.actHeld = true; }
  else if (!c && edge && P.ground && !P.slide && !P.punchT) {
    let best = null, bd = 1.5;
    for (const a of actors) if (a.def.kind === 'carry' && !a.gone && a.vx == null) { const dx = a.x - p.x, dz = a.z - p.z, d = Math.hypot(dx, dz); if (d < bd && Math.abs(a.y - p.y) < 0.8 && (d < 0.4 || (dx * fx + dz * fz) / d > 0.3)) { best = a; bd = d; } }
    if (best) { walk.carry = best; best.held = true; best.heldT = 0; walk.pickT = 0.5; P.fVel = 0; beep('grab'); walk.actHeld = true; }
  }
  if (walk.actHeld) inp.act = false; // one press does one thing
  if (walk.pickT) { inp.mag = 0; inp.jump = false; inp.act = false; }
  if (walk.carry) inp.crouch = false;
  inp.heavy = !!walk.carry;
}
const FIDGETS = [['search', 3.2], ['yawn', 2.8], ['stretch', 3.0]];
function stepWalk(dt) {
  const k = walk.keys, P = walk.P, p = walk.feet;
  const f = (k.has('KeyW') || k.has('ArrowUp') ? 1 : 0) - (k.has('KeyS') || k.has('ArrowDown') ? 1 : 0) - walk.stick[1], s = (k.has('KeyD') ? 1 : 0) - (k.has('KeyA') ? 1 : 0) + walk.stick[0];
  const turn = (k.has('ArrowLeft') ? 1 : 0) - (k.has('ArrowRight') ? 1 : 0); if (turn) { walk.yaw += turn * 2.2 * dt; walk.lookT = 0; }
  walk.lookT += dt;
  const sn = Math.sin(walk.yaw), cs = Math.cos(walk.yaw), mx = -sn * f + cs * s, mz = -cs * f - sn * s; // the stick is read relative to the camera, as in the games
  const inp = { mag: Math.min(1, Math.hypot(mx, mz)), yaw: Math.atan2(mx, mz), jump: k.has('Space'), crouch: k.has('ShiftLeft') || k.has('ShiftRight') || k.has('KeyZ'), act: k.has('KeyE') || k.has('KeyX') || k.has('KeyF'), heavy: !!walk.carry };
  carrying(inp, dt);
  if (!walk.third && inp.mag > 0.05) P.facing = inp.yaw;
  stepPlayer(P, p, inp, dt, ENV);
  for (const e of P.events) { beep(e); if (e === 'pound') for (const a of actors) if (!a.gone && POUNDED.has(a.def.kind) && Math.hypot(a.x - p.x, a.z - p.z) < 2.2 && Math.abs(a.y + (a.lift || 0) - p.y) < 0.9) a.pounded = Math.hypot(a.x - p.x, a.z - p.z) < 1.4 ? 2 : 1; } // a ground pound flattens what is right under it and shakes what is near
  if (P.floor && state.slots[P.floor.object.userData.slot]?.material === 'lava') { beep('hurt'); game.health = 3; return spawn(); } // lava sends you back to the start
  if (p.y < -25 || Math.abs(p.x) > worldHalf + 5 || Math.abs(p.z) > worldHalf + 5) return spawn();
  const speed = Math.abs(P.fVel), A = P.action, flip = A === 'backflip' || A === 'side' || A === 'triple' || A === 'pound';
  walk.moving += ((P.ground ? Math.min(1, speed / 2) : 1) - walk.moving) * Math.min(1, dt * 10); if (P.ground) walk.phase += speed * dt * 2.2; else walk.phase = 1.3;
  // the body plays the clip that goes with what the movement code is doing; flips, leans and crouches are all in the clips (anim.js)
  let clip = P.ledge ? (P.climb > 0 ? 'climbup' : 'ledge') : P.ladder ? 'ladder' : P.swim ? (speed > 0.6 ? 'swim' : 'tread')
    : !P.ground ? ({ jump: walk.carry ? 'carry' : 'jump', double: 'double', triple: 'triple', backflip: 'backflip', side: 'sideflip', long: 'long', pound: 'pound', wallkick: 'wallkick', dive: 'dive', slidekick: 'slidekick' })[A] || (walk.carry ? 'hold' : 'fall')
    : P.hurt > 0.95 ? 'hurt' : P.slide ? (P.slide === 'kick' ? 'slidekick' : 'slide') : walk.pickT ? 'pickup' : walk.throwT ? 'throw' : walk.carry ? (speed > 0.25 ? 'carry' : 'hold') : P.punchT ? 'punch'
    : P.skid ? 'skid' : P.crouch ? (speed > 0.4 && speed < 2.4 ? 'crawl' : 'crouch') : P.landT < 0.22 && speed < 1.5 ? 'land' : speed > 3.6 ? 'run' : speed > 0.25 ? 'walk' : P.turnT ? 'turn' : 'idle';
  if (clip === 'idle') { // left alone, the hero looks about, yawns, stretches, and in the end sits down
    walk.idleT = (walk.idleT || 0) + dt; const n = Math.floor(walk.idleT / 9), into = walk.idleT - n * 9 - 6;
    if (walk.idleT > 36) clip = 'sit'; else if (into > 0 && into < FIDGETS[n % 3][1]) clip = FIDGETS[n % 3][0];
  } else walk.idleT = 0;
  const again = P.events.includes('punch');
  for (const fig of avatar.userData.figs || []) { const st = fig.st, was = st.clip; play(st, clip, again); if (st.clip !== was) { if (clip === 'pickup') st.t = 0.12; else if (clip === 'throw') st.t = 0.24; else if (!P.ground && !P.ledge && !P.swim && !P.ladder && !walk.carry) st.t = A === 'jump' ? 0.14 : A === 'backflip' ? 0.1 : A === 'fall' ? 0 : 0.06; } if (st.clip !== was || P.ground) fig.v0 = Math.max(2.5, P.vy); fig.clip = null; fig.inp = { speed, vy: P.vy, climb: P.ladder ? P.climbY : null, air: !P.ground && !P.ledge && !P.swim && !P.ladder ? (fig.v0 - P.vy) / (2 * fig.v0) : null }; } // in the air a clip starts past its wind-up: the game has already left the ground
  avatar.rotation.set(0, P.facing, 0, 'YXZ'); avatar.position.copy(p);
  avatar.visible = walk.third && !(P.hurt > 0 && Math.floor(P.hurt * 14) % 2); animate(avatar, walk.moving, walk.phase); stepFigures(avatar, dt);
  const g = P.ground ? null : cast(p.x, p.y + 0.4, p.z, DOWN, 40); avatarShadow.position.set(p.x, (g ? g.point.y : p.y) + 0.05, p.z); avatarShadow.visible = walk.third; // the round shadow stays on the ground: how you judge a landing
  if (walk.third) { // the camera trails behind: it eases after you, swings round behind when you run, and pulls in when a wall is in the way
    const F = walk.focus, kxz = Math.min(1, dt * 10); F.x += (p.x - F.x) * kxz; F.z += (p.z - F.z) * kxz; F.y += (p.y - F.y) * Math.min(1, dt * (P.ground || P.ledge ? 6 : 2.2)); F.y = clampN(F.y, p.y - 1.8, p.y + 1.2);
    if (walk.lookT > 1.2 && P.ground && P.fVel > 1.5) { const d = wrapA(P.facing + Math.PI - walk.yaw); if (Math.abs(d) < 2.3) walk.yaw += d * Math.min(1, dt * 0.9); }
    camera.rotation.set(walk.pitch, walk.yaw, 0, 'YXZ'); camera.updateMatrixWorld(); camera.getWorldDirection(dir);
    const want = 4.4, hy = F.y + EYE + 0.25, h = cast(F.x, hy, F.z, dir.negate(), want + 0.3), d = h ? Math.max(0.6, h.distance - 0.3) : want;
    camera.position.set(F.x + dir.x * d, hy + dir.y * d, F.z + dir.z * d);
  } else { camera.rotation.set(walk.pitch, walk.yaw, 0, 'YXZ'); camera.position.set(p.x, p.y + EYE, p.z); }
}
const cv = renderer.domElement;
cv.addEventListener('click', () => { if (walk.on && !document.pointerLockElement) lock(); });
// mouse look; dragging works too when the browser will not capture the mouse. Touch: left half of the view is a move stick, right half looks around.
const touches = new Map();
cv.addEventListener('pointerdown', (e) => {
  if (e.pointerType === 'touch' && walk.on) { const r = cv.getBoundingClientRect(); touches.set(e.pointerId, { stick: e.clientX - r.left < r.width * 0.45, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY }); e.preventDefault(); } else walk.drag = true;
});
const endTouch = (e) => { const t = touches.get(e.pointerId); if (t?.stick) walk.stick = [0, 0]; touches.delete(e.pointerId); walk.drag = false; };
addEventListener('pointerup', endTouch); addEventListener('pointercancel', endTouch);
addEventListener('pointermove', (e) => {
  if (!walk.on) return;
  const t = touches.get(e.pointerId);
  if (t) {
    if (t.stick) { const dx = (e.clientX - t.x0) / 50, dy = (e.clientY - t.y0) / 50, l = Math.max(1, Math.hypot(dx, dy)); walk.stick = [dx / l, dy / l]; }
    else { walk.lookT = 0; walk.yaw -= (e.clientX - t.x) * 0.006; walk.pitch = Math.max(-1.45, Math.min(1.45, walk.pitch - (e.clientY - t.y) * 0.006)); }
    t.x = e.clientX; t.y = e.clientY; return;
  }
  if (!(document.pointerLockElement === cv || walk.drag)) return;
  walk.lookT = 0; walk.yaw -= e.movementX * 0.0025; walk.pitch = Math.max(-1.45, Math.min(1.45, walk.pitch - e.movementY * 0.0025));
});
for (const [id, code] of [['tJump', 'Space'], ['tCrouch', 'KeyZ'], ['tAct', 'KeyE']]) { $(id).addEventListener('pointerdown', (e) => { walk.keys.add(code); e.preventDefault(); }); for (const ev of ['pointerup', 'pointerleave', 'pointercancel']) $(id).addEventListener(ev, () => walk.keys.delete(code)); }
for (const [id, fn] of [['tView', () => { walk.third = !walk.third; }], ['tStop', () => setWalk(false)]]) $(id).addEventListener('click', fn);
addEventListener('keydown', (e) => {
  if (!walk.on) return;
  if (e.code === 'Escape' && !document.pointerLockElement) return setWalk(false);
  if ((e.code === 'KeyC' || e.code === 'KeyV') && !e.repeat) walk.third = !walk.third; // see yourself / through your own eyes
  walk.keys.add(e.code); if (e.code === 'Space' || e.code.startsWith('Arrow')) e.preventDefault();
});
addEventListener('keyup', (e) => walk.keys.delete(e.code));
addEventListener('blur', () => walk.keys.clear());

// ---- loop
function resize() {
  const el = renderer.domElement.parentElement, w = el.clientWidth, h = el.clientHeight, low = $('lowres').checked;
  renderer.setPixelRatio(low ? 1 : Math.min(devicePixelRatio, 2));
  renderer.setSize(low ? 320 : w, low ? Math.round((320 * h) / w) : h, false);
  VI.value = low ? 1 : 0; renderer.domElement.classList.toggle('soft', low); // the console's video chip blurs the picture on the way out
  camera.aspect = w / h; camera.updateProjectionMatrix();
}
addEventListener('resize', resize);
let last = performance.now();
renderer.setAnimationLoop((now) => {
  if (VI.value && now - last < 31) return; // N64 output runs at 30 frames a second
  const dt = Math.min(0.05, (now - last) / 1000); last = now;
  if ($('animate').checked) TIME.value += dt;
  if (walk.on) stepWalk(dt); else { avatarShadow.visible = false; if ($('spin').checked) group.rotation.y += 0.004; controls.update(); }
  const playing = $('animate').checked ? 1 : 0; if (ASSETS[state.asset].world && (playing || walk.on)) stepActors(dt); stepSparks(dt);
  animate(group, LINK.has('phase') ? 1 : playing * (ASSETS[state.asset].character ? 1 : 0.5), LINK.has('phase') ? +LINK.get('phase') : TIME.value * (ASSETS[state.asset].character ? 7 : 3)); // creatures on show move on the spot; in worlds they sway
  if (!ASSETS[state.asset].world) for (const fig of group.userData.figs || []) { fig.clip = state.clip; fig.loop = true; fig.bind = !playing && !LINK.has('ct'); fig.inp = LINK.has('ct') ? { at: +LINK.get('ct') } : { show: true }; } // a figure on show plays the chosen animation on the spot
  stepFigures(group, playing ? dt : 0);
  camera.updateMatrixWorld(); LIGHT_SUN.value.copy(SUN_WORLD).transformDirection(camera.matrixWorldInverse);
  renderer.render(scene, camera);
});

state.display = { filter: 'n64', wrap: 'repeat', shade: STYLES.sm64.shade };
resize(); setAsset('plane');
// deep link: index.html#asset=hero&yaw=0.5&still opens that object, turned, without spinning
{ const q = new URLSearchParams(location.hash.slice(1)), n = q.get('asset'); if (n && ASSETS[n]) { if (q.has('vary')) state.tweaks[n] = vary(ASSETS[n], +q.get('vary')); for (const kv of (q.get('shape') || '').split(',')) { const [k, val] = kv.split(':'); if (k && val != null) (state.tweaks[n] ||= {})[k] = /color/i.test(k) ? unhex('#' + val) : val !== '' && Number.isFinite(+val) ? +val : val; } $('asset').value = n; setAsset(n); if (q.has('still')) $('spin').checked = false; if (q.has('rest')) $('animate').checked = false; if (q.has('t')) TIME.value = +q.get('t'); if (clipsOnShow()[q.get('clip')]) { state.clip = q.get('clip'); $('clip').value = state.clip; } group.rotation.y = +(q.get('yaw') || 0);
    if (q.has('sheet')) setTimeout(() => sheet(+(q.get('sheet') || 3), +(q.get('yaw') || 0.6)), 300); if (q.has('cam')) { const c = q.get('cam').split(',').map(Number); camera.position.set(c[0], c[1], c[2]); controls.target.set(c[3], c[4], c[5]); controls.update(); } } } // cam=x,y,z,tx,ty,tz places the camera; rest stops the walk
/** Six moments of a clip that between them show all of it. */
function sampleTimes(clip) { const c = clipsOnShow()[clip], g = c.gait, span = c.dur || (g ? Math.abs(g.stride) / (g.v * g.duty) : 1.5); return [0, 1, 2, 3, 4, 5].map((i) => (c.dur ? 0.06 + (i / 5) * 0.9 : i / 6) * span); }
/** Show the figure on screen at one moment of a clip, exactly as the clip gives it. */
function setPose(clip, t) { for (const fig of group.userData.figs || []) { fig.bind = false; fig.st.clip = clip; update(fig.R, fig.st, 0, { at: t }); poseFigure(fig); } }
/** Every animation of the figure on show, one picture each, on a sheet over the page. which: 0 to 5, the moment of each clip to show. */
function sheet(which = 3, yaw = 0.6, cell = 170, cols = 9) {
  const C = clipsOnShow(), names = Object.keys(C), rows = Math.ceil(names.length / cols), cv = document.createElement('canvas'), x = cv.getContext('2d'), src = renderer.domElement, box = new THREE.Box3(), c = new THREE.Vector3(), keep = [camera.position.clone(), controls.target.clone(), camera.aspect];
  cv.width = cols * cell; cv.height = rows * (cell + 16); cv.id = 'sheet'; cv.style.cssText = 'position:fixed;left:0;top:0;z-index:50;max-width:100vw;max-height:100vh;background:#223;cursor:pointer'; cv.onclick = () => cv.remove(); cv.title = 'Click to close';
  const H = [...(group.userData.figs || [])][0]?.R.H || 1.5; group.rotation.y = 0; x.font = '11px sans-serif'; x.textAlign = 'center';
  names.forEach((n, i) => {
    setPose(n, sampleTimes(n)[which]); group.updateMatrixWorld(true); box.makeEmpty(); for (const m of group.children) if (!m.userData.shadow) box.expandByObject(m); box.expandByPoint(c.set(0, 0, 0)); box.getCenter(c);
    const r = Math.max(H * 0.75, box.getSize(new THREE.Vector3()).length() / 2) * 2.5; camera.position.set(c.x + Math.sin(yaw) * r, c.y + r * 0.28, c.z + Math.cos(yaw) * r); camera.lookAt(c); camera.updateMatrixWorld();
    LIGHT_SUN.value.copy(SUN_WORLD).transformDirection(camera.matrixWorldInverse); renderer.render(scene, camera);
    const q = Math.min(src.width, src.height), cx = (i % cols) * cell, cy = Math.floor(i / cols) * (cell + 16); x.drawImage(src, (src.width - q) / 2, (src.height - q) / 2, q, q, cx, cy, cell, cell); x.fillStyle = '#fff'; x.fillText(C[n].label.replace(/ \(.*/, ''), cx + cell / 2, cy + cell + 11);
  });
  camera.position.copy(keep[0]); controls.target.copy(keep[1]); camera.aspect = keep[2]; camera.updateProjectionMatrix(); document.getElementById('sheet')?.remove(); document.body.append(cv); return cv;
}
window.__texgen = { renderer, scene, sheet, state, tex, setAsset, setStyle, refresh, generate, camera, controls, group, walk, setWalk, stepWalk, TIME, BUMP, avatar, ASSETS, game, stepActors, get actors() { return actors; },
  // Quality audit (open the page with #audit): plays a figure's animations and looks at it from all round, above and
  // below, counting the pixels where an inside face shows (painted magenta). Returns the total and the worst views as deep links.
  audit(name, tweaks, clips) {
    if (tweaks) state.tweaks[name] = tweaks; if (state.asset !== name || tweaks) setAsset(name); clips ||= [clipsOnShow().walk ? 'walk' : 'move'];
    const box = new THREE.Box3(); setPose('idle', 0); group.updateMatrixWorld(true); for (const m of group.children) if (!m.userData.shadow) box.expandByObject(m);
    const c = box.getCenter(new THREE.Vector3()), r = box.getSize(new THREE.Vector3()).length() / 2 * 1.25, gl = renderer.getContext(), w = gl.drawingBufferWidth, h = gl.drawingBufferHeight, px = new Uint8Array(w * h * 4), views = [];
    let total = 0, shown = 0;
    for (const clip of clips) for (const t of sampleTimes(clip)) for (let yi = 0; yi < 8; yi++) for (const el of [-0.7, 0.1, 0.9]) {
      const yaw = (yi / 8) * Math.PI * 2; group.rotation.y = 0; setPose(clip, t);
      camera.position.set(c.x + Math.sin(yaw) * Math.cos(el) * r * 2.6, c.y + Math.sin(el) * r * 2.6, c.z + Math.cos(yaw) * Math.cos(el) * r * 2.6); controls.target.copy(c); camera.lookAt(c); camera.updateMatrixWorld();
      LIGHT_SUN.value.copy(SUN_WORLD).transformDirection(camera.matrixWorldInverse); renderer.render(scene, camera); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
      let n = 0; for (let i = 0; i < px.length; i += 4) if (px[i] > 240 && px[i + 1] < 15 && px[i + 2] > 240) n++;
      total += n; if (n) shown++; views.push([n, `asset=${name}&audit&still&clip=${clip}&ct=${t.toFixed(2)}&cam=${camera.position.toArray().map((v) => v.toFixed(2)).join(',')},${c.toArray().map((v) => v.toFixed(2)).join(',')}`]);
    }
    return { name, total, views: shown, worst: views.sort((a, b) => b[0] - a[0]).slice(0, 3).filter((v) => v[0]) };
  },
  // Collision check: plays a figure's animations and reports where one piece passes into another (deeper than they already
  // overlap as modelled), where a thin or open piece cuts through another, and where anything goes under the floor.
  collide(name, tweaks, clips, tol = 0.012) {
    if (tweaks) state.tweaks[name] = tweaks; if (state.asset !== name || tweaks) setAsset(name); clips ||= Object.keys(clipsOnShow());
    const fig = [...(group.userData.figs || [])][0]; if (!fig) return null;
    const meshes = fig.meshes, H = fig.R.H, PA = fig.R.parent, kin = (a, b) => a === b || PA[a] === b || PA[b] === a, D = [1, 0.0131, 0.0277];
    const soup = (m) => { const P = m.geometry.attributes.position, a = new Float32Array(P.count * 3), v = new THREE.Vector3(), lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9]; for (let i = 0; i < P.count; i++) { v.fromBufferAttribute(P, i).applyMatrix4(m.matrixWorld); a[i * 3] = v.x; a[i * 3 + 1] = v.y; a[i * 3 + 2] = v.z; for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], a[i * 3 + k]); hi[k] = Math.max(hi[k], a[i * 3 + k]); } } return { a, lo, hi, open: !!m.userData.double, bone: m.userData.bone }; };
    // segment o + t d (0 <= t <= far) against triangle i of soup B
    const hit = (o, d, far, B, i) => { const a = B.a, e1x = a[i + 3] - a[i], e1y = a[i + 4] - a[i + 1], e1z = a[i + 5] - a[i + 2], e2x = a[i + 6] - a[i], e2y = a[i + 7] - a[i + 1], e2z = a[i + 8] - a[i + 2];
      const px = d[1] * e2z - d[2] * e2y, py = d[2] * e2x - d[0] * e2z, pz = d[0] * e2y - d[1] * e2x, det = e1x * px + e1y * py + e1z * pz; if (Math.abs(det) < 1e-12) return false;
      const tx = o[0] - a[i], ty = o[1] - a[i + 1], tz = o[2] - a[i + 2], u = (tx * px + ty * py + tz * pz) / det; if (u < 0 || u > 1) return false;
      const qx = ty * e1z - tz * e1y, qy = tz * e1x - tx * e1z, qz = tx * e1y - ty * e1x, v = (d[0] * qx + d[1] * qy + d[2] * qz) / det; if (v < 0 || u + v > 1) return false;
      const t = (e2x * qx + e2y * qy + e2z * qz) / det; return t > 1e-7 && t < far; };
    const depthIn = (A, B) => { let worst = 0; if (B.open) return 0; // how far the deepest vertex of A sits inside closed B
      for (let i = 0; i < A.a.length; i += 3) { const o = [A.a[i], A.a[i + 1], A.a[i + 2]]; if (o[0] < B.lo[0] || o[0] > B.hi[0] || o[1] < B.lo[1] || o[1] > B.hi[1] || o[2] < B.lo[2] || o[2] > B.hi[2]) continue;
        let n = 0; for (let j = 0; j < B.a.length; j += 9) if (hit(o, D, 1e9, B, j)) n++; if (!(n & 1)) continue;
        let near = 1e9; for (let j = 0; j < B.a.length; j += 9) { const a = B.a, e1 = [a[j + 3] - a[j], a[j + 4] - a[j + 1], a[j + 5] - a[j + 2]], e2 = [a[j + 6] - a[j], a[j + 7] - a[j + 1], a[j + 8] - a[j + 2]], nx = e1[1] * e2[2] - e1[2] * e2[1], ny = e1[2] * e2[0] - e1[0] * e2[2], nz = e1[0] * e2[1] - e1[1] * e2[0], l = Math.hypot(nx, ny, nz); if (l < 1e-12) continue; near = Math.min(near, Math.abs((o[0] - a[j]) * nx + (o[1] - a[j + 1]) * ny + (o[2] - a[j + 2]) * nz) / l); }
        worst = Math.max(worst, near); } return worst; };
    const cuts = (A, B) => { let n = 0; for (let i = 0; i < A.a.length; i += 9) for (let e = 0; e < 3; e++) { const p = i + e * 3, q = i + ((e + 1) % 3) * 3, o = [A.a[p], A.a[p + 1], A.a[p + 2]], d = [A.a[q] - o[0], A.a[q + 1] - o[1], A.a[q + 2] - o[2]]; for (let j = 0; j < B.a.length; j += 9) if (hit(o, d, 1, B, j)) n++; } return n; }; // edges of A that pass through B
    const measureAll = () => { group.rotation.y = 0; group.updateMatrixWorld(true); const S = meshes.map(soup), out = {}; let floor = 0, low = '';
      for (const s of S) if (s.lo[1] < floor) { floor = s.lo[1]; low = s.bone; }
      for (let i = 0; i < S.length; i++) for (let j = i + 1; j < S.length; j++) { const A = S[i], B = S[j]; if (kin(A.bone, B.bone)) continue; if (A.lo[0] > B.hi[0] || B.lo[0] > A.hi[0] || A.lo[1] > B.hi[1] || B.lo[1] > A.hi[1] || A.lo[2] > B.hi[2] || B.lo[2] > A.hi[2]) continue;
        const d = Math.max(depthIn(A, B), depthIn(B, A)) / H, c = A.open || B.open ? cuts(A, B) + cuts(B, A) : 0; if (d > 0 || c) { const key = [A.bone, B.bone].sort().join(' / '), o = (out[key] ||= [0, 0]); o[0] = Math.max(o[0], d); o[1] += c; } }
      return { out, floor: -floor / H, low }; };
    fig.bind = true; stepFigures(group, 0); fig.bind = false; const base = measureAll().out, report = {};
    for (const clip of clips) { const bad = {}; let under = 0, what = '';
      for (const t of sampleTimes(clip)) { setPose(clip, t); const { out, floor, low } = measureAll(); if (floor > under) { under = floor; what = low; }
        for (const [key, [d, c]] of Object.entries(out)) { const b = base[key] || [0, 0]; if (d > b[0] + tol || c > b[1] + 3) { const o = (bad[key] ||= [0, 0, t]); if (d - b[0] > o[0] || (c - b[1] > o[1] && d - b[0] >= o[0])) o[2] = t; o[0] = Math.max(o[0], +(d - b[0]).toFixed(3)); o[1] = Math.max(o[1], c - b[1]); } } }
      if (under > 0.02) bad.floor = [+under.toFixed(3), 0, what];
      if (Object.keys(bad).length) report[clip] = bad; }
    return report;
  },
  setPose, sampleTimes, CLIPS, figs: () => [...(group.userData.figs || [])],
  measure: () => measure(group.children.flatMap((m) => m.userData.pieces || [m]).filter((m) => !m.userData.shadow && !m.userData.sky).map((m) => ({ geometry: m.geometry, size: [tex[m.userData.slot].result.width, tex[m.userData.slot].result.height], alpha: tex[m.userData.slot].result.meta.alpha }))) };
