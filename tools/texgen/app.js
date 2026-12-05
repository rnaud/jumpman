import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFExporter } from 'three/addons/exporters/GLTFExporter.js';
import { generate, resolve, MATERIALS, STYLES, FORMATS, OVERLAYS, CATEGORIES, tmemBytes } from './texgen.js';
import { ASSETS as PROPS, bake } from './assets.js';
import { WORLDS } from './worlds.js';

const ASSETS = { ...PROPS, ...WORLDS };

const $ = (id) => document.getElementById(id);
const SLIDERS = [
  ['overlayAmount', 'Overlay amount', 0, 1, 0.05], ['scale', 'Pattern size', 0.5, 4, 0.5], ['vary', 'Variation', 0, 2, 0.05], ['gap', 'Gap width', 0, 3, 0.05],
  ['bevel', 'Bevel light', 0, 2.5, 0.05], ['contrast', 'Contrast', 0, 1, 0.01], ['bright', 'Brightness', 0.4, 1.8, 0.02],
  ['sat', 'Saturation', 0, 2.2, 0.02], ['hue', 'Hue shift', -180, 180, 1], ['hueShift', 'Shadow hue drift', 0, 50, 1],
  ['grain', 'Grain', 0, 0.2, 0.005], ['speckle', 'Speckle', 0, 0.4, 0.01], ['dither', 'Dither', 0, 1, 0.05],
];

// ---- state: one parameter set per texture slot of the current object
const state = { style: 'sm64', asset: 'plane', slot: 0, slots: [], display: {} };
const tex = []; // per slot: { result, canvas, texture }

// ---- three.js scene with an N64-like material: texture x vertex colour, three-point filtering
const renderer = new THREE.WebGLRenderer({ canvas: $('view'), antialias: false, preserveDrawingBuffer: true });
const SKY = 0x6fa8dc;
renderer.setClearColor(SKY);
const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(45, 1, 0.1, 400);
camera.position.set(5, 3.6, 6.5);
const controls = new OrbitControls(camera, renderer.domElement); controls.target.set(0, 1.1, 0); controls.enableDamping = true;
const group = new THREE.Group(); scene.add(group);

const VERT = `attribute vec3 color; varying vec2 vUv; varying vec3 vCol; varying float vDepth;
void main(){ vUv = uv; vCol = color; vec4 mv = modelViewMatrix * vec4(position, 1.0); vDepth = -mv.z; gl_Position = projectionMatrix * mv; }`;
const FRAG = `uniform sampler2D map; uniform vec2 size; uniform int mode; uniform vec3 tint; uniform float cut; uniform vec3 fogColor; uniform vec2 fogRange;
varying vec2 vUv; varying vec3 vCol; varying float vDepth;
vec4 threePoint(vec2 uv){ // the N64's cheap bilinear: blends 3 texels instead of 4, which gives the diamond look
  vec2 o = fract(uv * size - 0.5); o -= step(1.0, o.x + o.y);
  vec4 c0 = texture2D(map, uv - o / size);
  vec4 c1 = texture2D(map, uv - vec2(o.x - sign(o.x), o.y) / size);
  vec4 c2 = texture2D(map, uv - vec2(o.x, o.y - sign(o.y)) / size);
  return c0 + abs(o.x) * (c1 - c0) + abs(o.y) * (c2 - c0);
}
void main(){ vec4 c = mode == 0 ? threePoint(vUv) : texture2D(map, vUv);
  if (c.a < cut) discard;
  float f = clamp((vDepth - fogRange.x) / (fogRange.y - fogRange.x), 0.0, 1.0); // N64-style distance fog
  gl_FragColor = vec4(mix(c.rgb * tint * vCol, fogColor, f), 1.0); }`;

// textures that do not tile (doors, windows, capped edges) are clamped, as the games do
function setWrap(texture, meta) {
  const rep = state.display.wrap === 'mirror' ? THREE.MirroredRepeatWrapping : THREE.RepeatWrapping;
  texture.wrapS = meta.tile ? rep : THREE.ClampToEdgeWrapping; texture.wrapT = meta.tileV ? rep : THREE.ClampToEdgeWrapping;
}
function makeMaterial(i, double) {
  const t = tex[i], d = state.display;
  t.texture.magFilter = t.texture.minFilter = d.filter === 'linear' ? THREE.LinearFilter : THREE.NearestFilter;
  setWrap(t.texture, t.result.meta);
  t.texture.needsUpdate = true;
  return new THREE.ShaderMaterial({
    vertexShader: VERT, fragmentShader: FRAG, side: double ? THREE.DoubleSide : THREE.FrontSide,
    uniforms: { fogColor: { value: new THREE.Color(ASSETS[state.asset].sky ?? SKY) }, fogRange: { value: new THREE.Vector2(...(ASSETS[state.asset].fog || [1e5, 2e5])) }, map: { value: t.texture }, size: { value: new THREE.Vector2(t.result.width, t.result.height) }, mode: { value: d.filter === 'n64' ? 0 : 1 },
      tint: { value: new THREE.Vector3(...t.result.meta.tint) }, cut: { value: t.result.meta.alpha ? 0.5 : -1 } },
  });
}

function regen(i) {
  const r = generate({ ...state.slots[i], style: state.style });
  const t = tex[i] || (tex[i] = { canvas: document.createElement('canvas') });
  t.result = r; t.canvas.width = r.width; t.canvas.height = r.height;
  t.canvas.getContext('2d').putImageData(new ImageData(r.data, r.width, r.height), 0, 0);
  if (t.texture) t.texture.dispose();
  t.texture = new THREE.CanvasTexture(t.canvas); t.texture.generateMipmaps = false; t.texture.colorSpace = THREE.NoColorSpace;
}

function rebuildScene() {
  for (const m of group.children) { m.geometry.dispose(); m.material.dispose(); }
  group.clear();
  const parts = ASSETS[state.asset].build(state.slots[0].seed, state.display.shade);
  const bb = new THREE.Box3(); for (const p of parts) { p.geometry.computeBoundingBox(); bb.union(p.geometry.boundingBox); }
  const mats = {};
  for (const p of parts) {
    const key = p.slot + (p.double ? 'd' : ''), mesh = new THREE.Mesh(p.baked ? p.geometry : bake(p.geometry, state.display.shade, bb.min.y, bb.max.y), mats[key] || (mats[key] = makeMaterial(p.slot, !!p.double)));
    mesh.userData = { slot: p.slot, double: !!p.double }; group.add(mesh);
  }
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
  $('info').textContent = `${r.width}×${r.height} ${m.format.toUpperCase()}${m.colors ? `, ${m.colors} colours` : ''}: ${bytes} bytes of the N64's 4096-byte texture memory${bytes > 4096 ? ' (too big for real hardware)' : ''}.`;
}

function refresh(what = 'slot') {
  if (what === 'all') state.slots.forEach((_, i) => regen(i)); else if (what === 'slot') regen(state.slot);
  rebuildScene(); drawSwatches();
}

// ---- UI
const fill = (sel, entries) => { sel.innerHTML = ''; for (const [v, l] of entries) sel.add(new Option(l, v)); };
fill($('style'), Object.entries(STYLES).map(([k, v]) => [k, v.label]));
for (const [label, set] of [['Objects', PROPS], ['Test worlds', WORLDS]]) { const g = document.createElement('optgroup'); g.label = label; for (const [k, v] of Object.entries(set)) g.append(new Option(v.label, k)); $('asset').append(g); }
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
  if (a.world) { state.style = a.style; const st = STYLES[a.style]; state.display = { filter: st.filter, wrap: st.wrap, shade: st.shade }; $('spin').checked = false; }
  group.rotation.y = 0; renderer.setClearColor(a.sky ?? SKY);
  const [pos, target] = a.view || [[5, 3.6, 6.5], [0, 1.1, 0]]; camera.position.set(...pos); controls.target.set(...target);
  state.slots = a.slots.map((sp) => ({ seed: state.slots[0]?.seed || 1, ...(typeof sp === 'string' ? { material: sp } : sp) }));
  refresh('all'); syncUI();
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

// ---- export
function download(blob, name) { const a = document.createElement('a'); a.href = URL.createObjectURL(blob); a.download = name; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 2000); }
const pngBlob = (canvas) => new Promise((res) => canvas.toBlob(res, 'image/png'));
const texName = (i) => `${state.style}_${state.slots[i].material}_${state.slots[i].seed}`;
$('savePng').onclick = async () => download(await pngBlob(tex[state.slot].canvas), texName(state.slot) + '.png');
$('saveGlb').onclick = () => {
  const out = new THREE.Group();
  const mats = {}, mk = (i, double) => {
    const t = new THREE.CanvasTexture(tex[i].canvas); t.magFilter = THREE.NearestFilter; t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; t.colorSpace = THREE.SRGBColorSpace; t.name = texName(i);
    const m = tex[i].result.meta; setWrap(t, m); t.flipY = false;
    return new THREE.MeshBasicMaterial({ map: t, vertexColors: true, color: new THREE.Color(...m.tint), alphaTest: m.alpha ? 0.5 : 0, side: double ? THREE.DoubleSide : THREE.FrontSide, name: texName(i) });
  };
  group.children.forEach((mesh, n) => {
    const g = mesh.geometry.clone(), uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setY(i, 1 - uv.getY(i)); // glTF has V pointing down
    const { slot, double } = mesh.userData, key = slot + (double ? 'd' : ''), m = new THREE.Mesh(g, mats[key] || (mats[key] = mk(slot, double))); m.name = `${state.asset}_${n}`; out.add(m);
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
    files.push([name, new Uint8Array(await (await pngBlob(cv)).arrayBuffer())]); manifest.push({ file: name, ...r.meta });
  }
  files.push(['manifest.json', new TextEncoder().encode(JSON.stringify(manifest, null, 1))]);
  download(zip(files), `n64-textures_${state.style}_${seed}.zip`);
};

// ---- loop
function resize() {
  const el = renderer.domElement.parentElement, w = el.clientWidth, h = el.clientHeight, low = $('lowres').checked;
  renderer.setPixelRatio(low ? 1 : Math.min(devicePixelRatio, 2));
  renderer.setSize(low ? 320 : w, low ? Math.round((320 * h) / w) : h, false);
  camera.aspect = w / h; camera.updateProjectionMatrix();
}
addEventListener('resize', resize);
renderer.setAnimationLoop(() => { if ($('spin').checked) group.rotation.y += 0.004; controls.update(); renderer.render(scene, camera); });

state.display = { filter: 'n64', wrap: 'repeat', shade: STYLES.sm64.shade };
resize(); setAsset('plane');
window.__texgen = { state, tex, setAsset, setStyle, refresh, generate, camera, controls, group };
