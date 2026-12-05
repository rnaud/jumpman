import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFExporter } from 'three/addons/exporters/GLTFExporter.js';
import { generate, resolve, MATERIALS, STYLES, FORMATS, OVERLAYS, CATEGORIES, tmemBytes } from './texgen.js';
import { ASSETS as PROPS, bake } from './assets.js';
import { WORLDS, blobShadow } from './worlds.js';
import { MONSTERS } from './monsters.js';
import { CHARACTERS, FEATURES, COLOURS, PALETTES, restyle } from './characters.js';
import { makePlayer, stepPlayer } from './player.js';
import { measure } from './measure.js';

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
const state = { style: 'sm64', asset: 'plane', slot: 0, slots: [], display: {}, tweaks: {} }; // tweaks: shape slider values per character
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
  if (t.shut) { const c = t.shut.texture; c.magFilter = c.minFilter = t.texture.magFilter; setWrap(c, m); c.needsUpdate = true; made.userData.lids = [t.texture, c]; }
  return made;
}

/** Generate a texture and wrap it for the viewer. With normal-map lighting on, the painted light is left out. */
function makeTex(spec, t = { canvas: document.createElement('canvas'), ncanvas: document.createElement('canvas') }) {
  const r = generate({ ...spec, style: state.style, flat: BUMP.value > 0 });
  t.result = r; t.canvas.width = r.width; t.canvas.height = r.height;
  t.canvas.getContext('2d').putImageData(new ImageData(r.data, r.width, r.height), 0, 0);
  if (t.texture) t.texture.dispose();
  t.texture = new THREE.CanvasTexture(t.canvas); t.texture.generateMipmaps = false; t.texture.colorSpace = THREE.NoColorSpace;
  t.ncanvas.width = r.width; t.ncanvas.height = r.height; t.ncanvas.getContext('2d').putImageData(new ImageData(r.normal, r.width, r.height), 0, 0);
  if (t.ntexture) t.ntexture.dispose();
  t.ntexture = new THREE.CanvasTexture(t.ncanvas); t.ntexture.generateMipmaps = false; t.ntexture.colorSpace = THREE.NoColorSpace;
  t.shut = spec.material === 'eye' && !spec.lid ? makeTex({ ...spec, lid: 1 }, t.shut || undefined) : null; // the same eye, closed: swapped in to blink, as the games do
  return t;
}
function regen(i) { tex[i] = makeTex(state.slots[i], tex[i]); }

/** Turn built parts into meshes. Parts may carry pos / ry (own position), billboard, anim (swinging limb), shadow, sky. */
function addMeshes(parts, target, texOf, shade, allLit = false) {
  const bb = new THREE.Box3(); for (const p of parts) if (!p.sky && !p.shadow) { p.geometry.computeBoundingBox(); bb.union(p.geometry.boundingBox); }
  const mats = {};
  for (const p of parts) {
    let mesh; if (p.geometry.userData.double) p.double = true; // open shells and cones say so themselves
    if (p.shadow) mesh = new THREE.Mesh(p.geometry, shadowMaterial);
    else {
      const lit = allLit || p.lit || ASSETS[state.asset].lighting === 'camera', key = p.slot + (p.double ? 'd' : '') + (p.slot2 != null ? '+' + p.slot2 : '') + (p.sky ? 's' : '') + (lit ? 'L' : '');
      if (!p.geometry.attributes.normal) p.geometry.computeVertexNormals();
      const g = p.baked ? p.geometry : bake(p.geometry, shade, bb.min.y, bb.max.y);
      if (p.pivot && !p.pos) { const o = p.joint || p.pivot; g.translate(-o[0], -o[1], -o[2]); p.pos = p.pivot; if (p.joint) p.off = p.joint.map((v, i) => v - p.pivot[i]); } // a prop viewed on its own
      mesh = new THREE.Mesh(g, mats[key] || (mats[key] = makeMaterial(texOf(p.slot), !!p.double, p.slot2 != null ? texOf(p.slot2) : null, p.sky, lit)));
    }
    if (p.pos) mesh.position.set(...p.pos);
    mesh.rotation.order = 'YXZ'; mesh.rotation.y = p.ry || 0;
    if (p.off && !p.shadow) Object.assign(mesh.userData = {}, { off: p.off, base: new THREE.Vector3(...p.pos), bend: p.bend, lag: p.lag, fixed: p.fixed, p0: p.fixed && Float32Array.from(mesh.geometry.attributes.position.array), n0: p.fixed && Float32Array.from(mesh.geometry.attributes.normal.array) });
    mesh.userData = { ...mesh.userData, slot: p.slot, double: !!p.double, shadow: p.shadow, sky: p.sky, billboard: p.billboard, bob: p.bob, anim: p.anim, ent: p.ent, piv: p.piv, ry: p.ry || 0, y0: mesh.position.y, nonsolid: p.nonsolid || p.shadow || p.sky || !!p.pivot };
    if (p.sky) { mesh.renderOrder = -10; mesh.frustumCulled = false; }
    if (p.shadow) mesh.renderOrder = 5;
    target.add(mesh);
  }
}
function clearGroup(g) { for (const m of g.children) { m.geometry.dispose(); if (m.material !== shadowMaterial) m.material.dispose(); } g.clear(); }
/** Per-frame motion: sprites face the camera, limbs swing, pickups bob, the backdrop follows the camera. walkK: 0 to 1 how much of the walk cycle to play. */
/** Turn a tube about its joint, leaving the ring that it shares with the limb above where it is: the skin stretches across the joint, as in the games. */
function fold(m, b) {
  const u = m.userData; if (u.folded === b) return; u.folded = b;
  const P = m.geometry.attributes.position, N = m.geometry.attributes.normal, c = Math.cos(b), s = Math.sin(b);
  for (const [A, src] of [[P, u.p0], [N, u.n0]]) { const d = A.array; for (let i = 0, v = 0; i < d.length; i += 3, v++) { const y = src[i + 1], z = src[i + 2]; if (u.fixed[v]) { d[i + 1] = y; d[i + 2] = z; } else { d[i + 1] = y * c - z * s; d[i + 2] = y * s + z * c; } } A.needsUpdate = true; }
}
function animate(target, walkK, phase) {
  for (const m of target.children) {
    const u = m.userData;
    if (m.material.userData.lids) m.material.uniforms.map.value = m.material.userData.lids[(TIME.value + (m.parent.id % 5) * 0.7) % 3.4 > 3.26 ? 1 : 0];
    if (u.sky) m.position.copy(camera.position);
    if (u.billboard) { m.getWorldPosition(tmp); m.rotation.y = Math.atan2(camera.position.x - tmp.x, camera.position.z - tmp.z) - target.rotation.y; }
    if (u.bob) m.position.y = u.y0 + 0.12 * Math.sin(TIME.value * 3 + m.position.x);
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
$('shapeRandom').onclick = () => { const t = (state.tweaks[state.asset] = {}); for (const [k, , min, max, step, neutral] of ASSETS[state.asset].tweaks) { const r = (Math.random() + Math.random() + Math.random()) / 3, lo = neutral - (neutral - min) * 0.7, hi = neutral + (max - neutral) * 0.6; t[k] = Math.round((lo + (hi - lo) * r) / step) * step; }
  if (ASSETS[state.asset].swaps) { const any = (l) => l[Math.floor(Math.random() * l.length)]; for (const [k, , choices] of FEATURES) { const v = any(choices)[0]; if (v !== '-') t[k] = v; } for (const k in PALETTES) t[k] = any(PALETTES[k]); if (Math.random() < 0.6) { const h = Math.random(), col = (hh, s, v) => [0, 1, 2].map((i) => v * (1 - s + s * Math.min(1, Math.max(0, Math.abs(((hh + i / 3) % 1) * 6 - 3) - 1)))); t.mainColor = col(h, 0.65, 0.8); t.secondColor = col(h + 0.4, 0.5, 0.6); } }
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
  $('explore').style.display = a.world ? '' : 'none';
  if (a.world) { state.style = a.style; const st = STYLES[a.style]; state.display = { filter: st.filter, wrap: st.wrap, shade: st.shade }; $('spin').checked = false; }
  group.rotation.y = 0; renderer.setClearColor(a.sky ?? SKY);
  const [pos, target] = a.view || [[5, 3.6, 6.5], [0, 1.1, 0]]; camera.position.set(...pos); controls.target.set(...target);
  state.slots = (a.swaps ? restyle(a, state.tweaks[name]) : a.slots).map((sp) => ({ seed: state.slots[0]?.seed || 1, ...(typeof sp === 'string' ? { material: sp } : sp) }));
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
  group.children.forEach((mesh, n) => {
    if (mesh.userData.shadow || mesh.userData.sky) return; // viewer-only helpers
    const g = mesh.geometry.clone(), uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setY(i, 1 - uv.getY(i)); // glTF has V pointing down
    const { slot, double } = mesh.userData, key = slot + (double ? 'd' : ''), m = new THREE.Mesh(g, mats[key] || (mats[key] = mk(slot, double))); m.name = `${state.asset}_${n}${mesh.userData.billboard ? '_billboard' : ''}`; m.position.copy(mesh.position); m.rotation.set(0, mesh.userData.ry, 0); out.add(m);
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
/** The player's body: the hero character with its own textures in the current look, plus a blob shadow. */
function buildAvatar() {
  clearGroup(avatar);
  const c = CHARACTERS.hero, t = restyle(c, state.tweaks.hero).map((sp) => makeTex(sp));
  addMeshes(c.build(state.slots[0].seed, 0, state.tweaks.hero), avatar, (i) => t[i], state.display.shade, true);
  clearGroup(avatarShadow); addMeshes([{ shadow: true, geometry: blobShadow(0, 0, 0, 0.42) }], avatarShadow);
}
const ray = new THREE.Raycaster(), DOWN = new THREE.Vector3(0, -1, 0), tmp = new THREE.Vector3(), dir = new THREE.Vector3();
function cast(x, y, z, d, far) { ray.set(tmp.set(x, y, z), d); ray.near = 0; ray.far = far; return ray.intersectObjects(walk.solids, false)[0]; }
function lock() { try { renderer.domElement.requestPointerLock()?.catch?.(() => {}); } catch {} } // refused in some embedded views: dragging still looks around
function spawn() {
  const a = ASSETS[state.asset], [x, z, yaw] = a.spawn || [0, 0, 0], h = cast(x, 60, z, DOWN, 200);
  walk.feet.set(x, h ? h.point.y : 0, z); walk.yaw = yaw; walk.pitch = walk.third ? -0.26 : 0; walk.P = makePlayer(); walk.P.facing = yaw + Math.PI; walk.focus.copy(walk.feet); walk.lookT = 9;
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
const ENV = { cast, STEP, EYE, RADIUS }, TAU = Math.PI * 2, wrapA = (a) => Math.atan2(Math.sin(a), Math.cos(a)), clampN = (v, a, b) => Math.max(a, Math.min(b, v));
// ---- things that live in a world: gems, people, enemies, signs, lifts and doors (declared by worlds.js, run here)
let actors = [], worldHalf = 60, AC = null;
const game = { gems: 0, total: 0, health: 3 };
const SOUNDS = { jump: [320, 620, 0.12, 'square'], double: [380, 760, 0.12, 'square'], triple: [450, 1000, 0.22, 'square'], long: [300, 520, 0.16, 'square'], backflip: [300, 700, 0.2, 'square'], side: [340, 720, 0.18, 'square'], wallkick: [420, 840, 0.1, 'square'],
  gem: [990, 1480, 0.14, 'triangle'], stomp: [300, 90, 0.15, 'square'], hurt: [200, 70, 0.3, 'sawtooth'], pound: [140, 50, 0.2, 'sawtooth'], grab: [500, 400, 0.06, 'triangle'], win: [660, 1320, 0.5, 'triangle'] };
function beep(kind) {
  const sd = SOUNDS[kind]; if (!sd || !walk.on) return;
  try { AC = AC || new AudioContext(); const [f0, f1, d, type] = sd, t = AC.currentTime, o = AC.createOscillator(), g = AC.createGain(); o.type = type; o.frequency.setValueAtTime(f0, t); o.frequency.exponentialRampToValueAtTime(f1, t + d); g.gain.setValueAtTime(0.05, t); g.gain.exponentialRampToValueAtTime(0.001, t + d); o.connect(g).connect(AC.destination); o.start(t); o.stop(t + d); } catch {}
}
function buildActors(parts) {
  actors = (parts.ents || []).map((def, id) => ({ def, id, meshes: [], x: def.x, y: def.y, z: def.z, yaw: def.ry || 0, moving: 0, phase: id * 1.7, t: (id * 0.37) % 3, tx: def.x, tz: def.z, walk: false, gone: false, squash: 1, squashT: 0, open: 0, time: id * 1.3, tall: (ASSETS[def.name]?.tall ?? (def.name === 'critter' ? 0.75 : 1.5)) * (def.s || 1) }));
  for (const m of group.children) if (m.userData.ent != null) { actors[m.userData.ent].meshes.push(m); m.userData.actor = actors[m.userData.ent]; }
  game.total = actors.filter((a) => a.def.kind === 'gem').length; game.gems = 0; game.health = 3; worldHalf = parts.half || 60;
}
function poseActor(a) {
  const c = Math.cos(a.yaw), s = Math.sin(a.yaw);
  for (const m of a.meshes) { const [px, py, pz] = m.userData.piv; m.position.set(a.x + px * c + pz * s, a.y + py * a.squash, a.z - px * s + pz * c); m.userData.y0 = m.position.y; if (m.userData.base) m.userData.base.copy(m.position); if (!m.userData.billboard) m.rotation.y = a.yaw; m.scale.y = a.squash; }
}
const vanish = (a) => { a.gone = true; for (const m of a.meshes) m.visible = false; };
function stepActors(dt) {
  const p = walk.feet, on = walk.on, P = walk.P; let say = '';
  for (const a of actors) {
    if (a.gone) continue;
    const d = a.def, dx = p.x - a.x, dz = p.z - a.z, dist = Math.hypot(dx, dz), dy = p.y - a.y;
    if (d.kind === 'gem') { if (on && dist < 0.85 && dy > -1.4 && dy < 1.2) { vanish(a); game.gems++; beep(game.gems === game.total ? 'win' : 'gem'); } continue; }
    if (d.kind === 'sign') { if (on && dist < 2.4 && Math.abs(dy) < 1.5) say = d.say; continue; }
    if (d.kind === 'lift' || d.kind === 'door') { // solid movers: whoever stands on one is carried along
      let f;
      if (d.kind === 'door') { a.open += clampN((on && dist < 5 ? 1 : 0) - a.open, -1.3 * dt, 1.3 * dt); f = a.open * a.open * (3 - 2 * a.open); } else { a.time += dt; f = 0.5 - 0.5 * Math.cos((TAU * a.time) / d.period); }
      const [A, B] = d.path, nx = A[0] + (B[0] - A[0]) * f, ny = A[1] + (B[1] - A[1]) * f, nz = A[2] + (B[2] - A[2]) * f;
      if (on && P.floor && a.meshes.includes(P.floor.object)) { p.x += nx - a.x; p.y += ny - a.y; p.z += nz - a.z; }
      a.x = nx; a.y = ny; a.z = nz; poseActor(a); for (const m of a.meshes) m.updateMatrixWorld();
      continue;
    }
    if (a.squashT > 0) { a.squashT -= dt; a.squash = Math.max(0.12, a.squashT / 0.35); if (a.squashT <= 0) vanish(a); else poseActor(a); continue; }
    const enemy = d.kind === 'enemy', near = on && dist < (enemy ? 8 : 3.4) && Math.abs(dy) < 2.5; let speed = 0, wantYaw = a.yaw;
    if (!enemy && near) { wantYaw = Math.atan2(dx, dz); if (dist < 2.7 && d.say) say = d.say; } // people stop and turn to you
    else if (enemy && near && Math.hypot(a.x - d.x, a.z - d.z) < d.roam + 6) { wantYaw = Math.atan2(dx, dz); speed = 2.6; } // enemies give chase, on a leash
    else if (d.roam) {
      a.t -= dt; if (a.t <= 0) { a.t = 2 + Math.random() * 3; const r = Math.random() * d.roam, an = Math.random() * TAU; a.tx = d.x + Math.sin(an) * r; a.tz = d.z + Math.cos(an) * r; a.walk = Math.random() < 0.75; }
      const ex = a.tx - a.x, ez = a.tz - a.z; if (a.walk && Math.hypot(ex, ez) > 0.25) { wantYaw = Math.atan2(ex, ez); speed = enemy ? 1.3 : 1.1; }
    }
    if (ASSETS[d.name]?.still) speed = 0; // rooted things turn to face you but stay put
    a.yaw += clampN(wrapA(wantYaw - a.yaw), -4 * dt, 4 * dt);
    if (speed) { // walk only where there is level ground ahead and no lava
      const sx = Math.sin(a.yaw), sz = Math.cos(a.yaw), nx = a.x + sx * speed * dt, nz = a.z + sz * speed * dt, h = cast(nx, a.y + 0.8, nz, DOWN, 1.5);
      if (h && Math.abs(h.point.y - a.y) < 0.45 && state.slots[h.object.userData.slot]?.material !== 'lava' && !cast(a.x, a.y + 0.5, a.z, dir.set(sx, 0, sz), 0.6)) { a.x = nx; a.z = nz; a.y = h.point.y; } else { a.t = 0; speed = 0; }
    }
    a.moving += ((speed ? 1 : 0) - a.moving) * Math.min(1, dt * 8); a.phase += speed * dt * 4;
    if (on && enemy && dist < 0.55 * (d.s || 1) + 0.3 && dy > -0.3 && dy < a.tall + 0.3) {
      if ((P.vy < -0.5 && dy > a.tall * 0.4) || P.action === 'pound') { a.squashT = 0.35; P.vy = walk.keys.has('Space') ? 12 : 8.5; P.ground = false; P.action = 'jump'; P.chain = 1; P.airT = 0; beep('stomp'); } // landed on it
      else if (P.hurt <= 0) { game.health--; P.hurt = 1.3; P.vy = 6; P.ground = false; P.action = 'fall'; P.facing = Math.atan2(-dx, -dz); P.fVel = -5; P.ledge = null; beep('hurt'); if (game.health <= 0) { game.health = 3; spawn(); } }
    }
    poseActor(a);
  }
  if (on) {
    $('stat').textContent = `◆ ${game.gems}/${game.total}   ${'♥'.repeat(game.health)}${'♡'.repeat(3 - game.health)}${game.total && game.gems === game.total ? '   All gems found!' : ''}`;
    $('say').style.display = say ? '' : 'none'; if (say) $('say').textContent = say;
  }
}
function stepWalk(dt) {
  const k = walk.keys, P = walk.P, p = walk.feet;
  const f = (k.has('KeyW') || k.has('ArrowUp') ? 1 : 0) - (k.has('KeyS') || k.has('ArrowDown') ? 1 : 0) - walk.stick[1], s = (k.has('KeyD') ? 1 : 0) - (k.has('KeyA') ? 1 : 0) + walk.stick[0];
  const turn = (k.has('ArrowLeft') ? 1 : 0) - (k.has('ArrowRight') ? 1 : 0); if (turn) { walk.yaw += turn * 2.2 * dt; walk.lookT = 0; }
  walk.lookT += dt;
  const sn = Math.sin(walk.yaw), cs = Math.cos(walk.yaw), mx = -sn * f + cs * s, mz = -cs * f - sn * s; // the stick is read relative to the camera, as in the games
  const inp = { mag: Math.min(1, Math.hypot(mx, mz)), yaw: Math.atan2(mx, mz), jump: k.has('Space'), crouch: k.has('ShiftLeft') || k.has('ShiftRight') || k.has('KeyZ') };
  if (!walk.third && inp.mag > 0.05) P.facing = inp.yaw;
  stepPlayer(P, p, inp, dt, ENV);
  for (const e of P.events) { beep(e); if (e === 'pound') for (const a of actors) if (!a.gone && a.def.kind === 'enemy' && Math.hypot(a.x - p.x, a.z - p.z) < 1.4 && Math.abs(a.y - p.y) < 0.8) { a.squashT = 0.35; beep('stomp'); } }
  if (P.floor && state.slots[P.floor.object.userData.slot]?.material === 'lava') { beep('hurt'); game.health = 3; return spawn(); } // lava sends you back to the start
  if (p.y < -25 || Math.abs(p.x) > worldHalf + 5 || Math.abs(p.z) > worldHalf + 5) return spawn();
  const speed = Math.abs(P.fVel), A = P.action, flip = A === 'backflip' || A === 'side' || A === 'triple' || A === 'pound';
  walk.moving += ((P.ground ? Math.min(1, speed / 2) : 1) - walk.moving) * Math.min(1, dt * 10); if (P.ground) walk.phase += speed * dt * 2.2; else walk.phase = 1.3;
  let lean = P.skid ? -0.35 : P.ground ? Math.min(0.22, speed * 0.03) : 0;
  if (A === 'long') lean = 0.9; else if (A === 'backflip') lean = -Math.min(1, P.airT / 0.7) * TAU; else if (A === 'side' || A === 'triple') lean = Math.min(1, P.airT / 0.7) * TAU; else if (A === 'pound') lean = Math.min(1, P.airT / 0.28) * TAU;
  const c = flip ? 0.6 : 0; // flips turn about the middle of the body, leaning turns about the feet
  avatar.rotation.set(lean, P.facing, 0, 'YXZ'); avatar.scale.y = P.crouch ? 0.7 : 1;
  avatar.position.set(p.x - Math.sin(P.facing) * c * Math.sin(lean), p.y + c * (1 - Math.cos(lean)) + (P.ground ? Math.abs(Math.sin(walk.phase)) * 0.04 * walk.moving : 0), p.z - Math.cos(P.facing) * c * Math.sin(lean));
  avatar.visible = walk.third && !(P.hurt > 0 && Math.floor(P.hurt * 14) % 2); animate(avatar, walk.moving, walk.phase);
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
for (const [id, code] of [['tJump', 'Space'], ['tCrouch', 'KeyZ']]) { $(id).addEventListener('pointerdown', (e) => { walk.keys.add(code); e.preventDefault(); }); for (const ev of ['pointerup', 'pointerleave', 'pointercancel']) $(id).addEventListener(ev, () => walk.keys.delete(code)); }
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
  const playing = $('animate').checked ? 1 : 0; if (ASSETS[state.asset].world && (playing || walk.on)) stepActors(dt);
  animate(group, LINK.has('phase') ? 1 : playing * (ASSETS[state.asset].character ? 1 : 0.5), LINK.has('phase') ? +LINK.get('phase') : TIME.value * (ASSETS[state.asset].character ? 7 : 3)); // characters on show walk on the spot; in worlds they sway
  camera.updateMatrixWorld(); LIGHT_SUN.value.copy(SUN_WORLD).transformDirection(camera.matrixWorldInverse);
  renderer.render(scene, camera);
});

state.display = { filter: 'n64', wrap: 'repeat', shade: STYLES.sm64.shade };
resize(); setAsset('plane');
// deep link: index.html#asset=hero&yaw=0.5&still opens that object, turned, without spinning
{ const q = new URLSearchParams(location.hash.slice(1)), n = q.get('asset'); if (n && ASSETS[n]) { for (const kv of (q.get('shape') || '').split(',')) { const [k, val] = kv.split(':'); if (k && val != null) (state.tweaks[n] ||= {})[k] = /color/i.test(k) ? unhex('#' + val) : val !== '' && Number.isFinite(+val) ? +val : val; } $('asset').value = n; setAsset(n); if (q.has('still')) $('spin').checked = false; if (q.has('rest')) $('animate').checked = false; if (q.has('t')) TIME.value = +q.get('t'); group.rotation.y = +(q.get('yaw') || 0);
    if (q.has('cam')) { const c = q.get('cam').split(',').map(Number); camera.position.set(c[0], c[1], c[2]); controls.target.set(c[3], c[4], c[5]); controls.update(); } } } // cam=x,y,z,tx,ty,tz places the camera; rest stops the walk
window.__texgen = { state, tex, setAsset, setStyle, refresh, generate, camera, controls, group, walk, setWalk, stepWalk, TIME, BUMP, avatar, ASSETS, game, stepActors, get actors() { return actors; },
  // Quality audit (open the page with #audit): walks a figure through its stride and looks at it from all round, above and
  // below, counting the pixels where an inside face shows (painted magenta). Returns the total and the worst views as deep links.
  audit(name, tweaks) {
    if (tweaks) state.tweaks[name] = tweaks; setAsset(name);
    const box = new THREE.Box3(); for (const m of group.children) if (!m.userData.shadow) box.expandByObject(m);
    const c = box.getCenter(new THREE.Vector3()), r = box.getSize(new THREE.Vector3()).length() / 2, gl = renderer.getContext(), w = gl.drawingBufferWidth, h = gl.drawingBufferHeight, px = new Uint8Array(w * h * 4), views = [];
    let total = 0, shown = 0;
    for (let f = 0; f < 6; f++) for (let yi = 0; yi < 8; yi++) for (const el of [-0.7, 0.1, 0.9]) {
      const ph = (f / 6) * Math.PI * 2, yaw = (yi / 8) * Math.PI * 2; TIME.value = ph / 7; group.rotation.y = 0; animate(group, 1, ph);
      camera.position.set(c.x + Math.sin(yaw) * Math.cos(el) * r * 2.6, c.y + Math.sin(el) * r * 2.6, c.z + Math.cos(yaw) * Math.cos(el) * r * 2.6); controls.target.copy(c); camera.lookAt(c); camera.updateMatrixWorld();
      LIGHT_SUN.value.copy(SUN_WORLD).transformDirection(camera.matrixWorldInverse); renderer.render(scene, camera); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
      let n = 0; for (let i = 0; i < px.length; i += 4) if (px[i] > 240 && px[i + 1] < 15 && px[i + 2] > 240) n++;
      total += n; if (n) shown++; views.push([n, `asset=${name}&audit&still&rest&phase=${ph.toFixed(2)}&cam=${camera.position.toArray().map((v) => v.toFixed(2)).join(',')},${c.toArray().map((v) => v.toFixed(2)).join(',')}`]);
    }
    return { name, total, views: shown, worst: views.sort((a, b) => b[0] - a[0]).slice(0, 3).filter((v) => v[0]) };
  },
  measure: () => measure(group.children.filter((m) => !m.userData.shadow && !m.userData.sky).map((m) => ({ geometry: m.geometry, size: [tex[m.userData.slot].result.width, tex[m.userData.slot].result.height], alpha: tex[m.userData.slot].result.meta.alpha }))) };
