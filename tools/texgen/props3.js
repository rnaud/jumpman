// Third prop set: what makes a level feel lived in (see WORLDS.md). Two groups:
//   things that answer when touched: pots, grass, coins, hearts, chests, prize blocks, buttons, springs, posts, fires, small animals;
//   themed dressing: a village kit, a castle kit, a snow kit and a foundry kit.
// Budgets follow GEOMETRY.md: 2 to 250 triangles and 1 to 3 textures per prop.
// Part flags besides those of props2.js: spin [axis, turns a second] = turns for ever; sway = swings gently; tag = name app.js finds the piece by.
import { ASSETS, box, cyl, card, at } from './assets.js';
import { loft, ball } from './characters.js';

const PLANK = { material: 'planks', rot: true }, WOOD = { material: 'woodgrain', colorA: [0.5, 0.33, 0.16] }, IRON = { material: 'metal', colorA: [0.3, 0.31, 0.36] }, STONE = 'blocks';
const col = (material, colorA, more = {}) => ({ material, colorA, ...more }), flat = (c) => col('flatcolor', c);
const rz = (g, a) => { g.rotateZ(a); return g; }, rx = (g, a) => { g.rotateX(a); return g; };
/** A body of revolution standing on the ground: rings are [height, radius]. */
const turned = (rings, n = 7) => loft(rings.map(([y, r]) => [y, r, r]), n);
const sprite = (slot, w, h, y, more = {}) => ({ slot, double: true, billboard: true, pivot: [0, y, 0], geometry: at(card(w, h), 0, y, 0), ...more });
const flame = (slot, y, s = 1) => sprite(slot, 0.55 * s, 0.75 * s, y + 0.33 * s, { tag: 'flame' });

Object.assign(ASSETS, {
  // ---- things that answer
  pot: { label: 'Pot (smash or throw)', slots: ['pottery'], build: () => [{ slot: 0, geometry: turned([[0, 0.2], [0.08, 0.3], [0.34, 0.36], [0.56, 0.24], [0.64, 0.18], [0.72, 0.24], [0.72, 0.17], [0.6, 0.12]]) }] },
  jar: { label: 'Tall jar', slots: [col('pottery', [0.3, 0.42, 0.62])], build: () => [{ slot: 0, geometry: turned([[0, 0.2], [0.1, 0.3], [0.7, 0.34], [1.0, 0.2], [1.1, 0.24], [1.1, 0.17], [0.95, 0.14]]) }] },
  tuft: { label: 'Tall grass (cut it)', slots: ['grasstuft'], build: () => [0, 1, 2].map((i) => ({ slot: 0, double: true, geometry: at(card(0.9, 0.7), 0, 0.35, 0, (i * Math.PI) / 3) })) },
  coin: { label: 'Coin (sprite)', slots: ['coin'], build: () => [sprite(0, 0.42, 0.42, 0.6, { bob: true })] },
  heart: { label: 'Heart (sprite)', slots: ['heart'], build: () => [sprite(0, 0.5, 0.5, 0.7, { bob: true })] },
  treasure: { label: 'Treasure chest (opens)', slots: ['planks', col('metal', [0.85, 0.68, 0.25])], build: () => [
    { slot: 0, geometry: at(box(1.2, 0.55, 0.8, 0.6), 0, 0.275, 0) }, ...[-0.45, 0.45].map((x) => ({ slot: 1, geometry: at(box(0.1, 0.57, 0.84), x, 0.285, 0) })),
    { slot: 0, tag: 'lid', pivot: [0, 0.55, -0.4], geometry: at(rx(cyl(0.4, 0.4, 1.2, 6, 2, 1.2), 0).rotateZ(Math.PI / 2).scale(1, 0.7, 1), 0, 0.57, 0) },
    { slot: 1, tag: 'lid', pivot: [0, 0.55, -0.4], geometry: at(box(0.2, 0.26, 0.06), 0, 0.56, 0.41) }] },
  prize: { label: 'Prize block (hit it)', slots: [col('trim', [0.95, 0.75, 0.15]), col('metal', [0.42, 0.36, 0.3])], build: () => [
    { slot: 0, tag: 'on', pivot: [0, 0.45, 0], geometry: at(box(0.9, 0.9, 0.9, 0.9), 0, 0.45, 0) },
    { slot: 1, tag: 'off', pivot: [0, 0.45, 0], geometry: at(box(0.88, 0.88, 0.88, 0.9), 0, 0.45, 0) }] },
  button: { label: 'Floor button', slots: [STONE, flat([0.85, 0.15, 0.12])], build: () => [
    { slot: 0, geometry: at(cyl(0.62, 0.7, 0.1, 8, 3, 0.2), 0, 0.05, 0) }, { slot: 1, tag: 'plate', pivot: [0, 0.1, 0], geometry: at(cyl(0.42, 0.48, 0.16, 8, 1, 0.2), 0, 0.18, 0) }] },
  spring: { label: 'Spring pad', slots: [IRON, col('stripes', [0.9, 0.9, 0.95], { colorB: [0.25, 0.25, 0.3] }), flat([0.2, 0.55, 0.9])], build: () => [
    { slot: 0, geometry: at(cyl(0.5, 0.56, 0.1, 8, 3, 0.2), 0, 0.05, 0) }, { slot: 1, tag: 'coil', pivot: [0, 0.1, 0], geometry: at(cyl(0.3, 0.3, 0.3, 6, 2, 3, true), 0, 0.25, 0) },
    { slot: 2, tag: 'pad', pivot: [0, 0.1, 0], geometry: at(cyl(0.5, 0.5, 0.1, 8, 3, 0.2), 0, 0.45, 0) }] },
  post: { label: 'Wooden post (pound it in)', slots: [WOOD, 'stump'], build: () => [{ slot: 0, geometry: at(cyl(0.2, 0.22, 1.0, 6, 2, 1), 0, 0.5, 0) }, { slot: 1, geometry: at(rx(card(0.36, 0.36), -Math.PI / 2), 0, 1.005, 0) }] },
  pole: { label: 'Climbing pole', slots: [WOOD, flat([0.85, 0.2, 0.15])], build: () => [{ slot: 0, geometry: at(cyl(0.09, 0.11, 5, 5, 1, 5), 0, 2.5, 0) }, { slot: 1, geometry: at(ball(0.16, 0.16, 0.16, 5, 3), 0, 5.1, 0) }] },
  campfire: { label: 'Campfire', slots: [WOOD, 'rock', 'flame'], build: () => [
    ...[0, 1, 2].map((i) => ({ slot: 0, geometry: at(rz(cyl(0.07, 0.07, 0.8, 5, 1, 1), Math.PI / 2 - 0.3), 0, 0.14, 0, (i * Math.PI) / 3) })),
    ...[0, 1, 2, 3, 4, 5].map((i) => ({ slot: 1, geometry: at(ball(0.13, 0.1, 0.13, 5, 2), 0.5 * Math.cos(i * 1.047), 0.07, 0.5 * Math.sin(i * 1.047)) })), flame(2, 0.12, 1.2)] },
  brazier: { label: 'Brazier', slots: [IRON, 'flame'], build: () => [
    { slot: 0, geometry: at(cyl(0.06, 0.2, 1.0, 5, 1, 1), 0, 0.5, 0) }, { slot: 0, geometry: turned([[1.0, 0.1], [1.12, 0.36], [1.26, 0.42], [1.26, 0.34], [1.14, 0.12]], 6) }, flame(1, 1.2, 1.1)] },
  flamejet: { label: 'Flame jet', slots: [IRON, 'flame'], build: () => [{ slot: 0, geometry: at(cyl(0.16, 0.24, 0.3, 6, 2, 0.3), 0, 0.15, 0) }, flame(1, 0.25, 2.2)] },
  hen: { label: 'Hen (pick it up)', slots: [flat([0.96, 0.95, 0.9]), flat([0.9, 0.2, 0.15]), flat([0.95, 0.7, 0.15])], build: () => [
    { slot: 0, geometry: at(ball(0.2, 0.19, 0.27, 6, 4), 0, 0.33, 0) }, { slot: 0, geometry: at(ball(0.12, 0.13, 0.12, 5, 3), 0, 0.57, 0.2) },
    { slot: 0, geometry: at(rx(box(0.22, 0.2, 0.05), -0.6), 0, 0.46, -0.27) }, { slot: 1, geometry: at(box(0.04, 0.1, 0.16), 0, 0.72, 0.2) }, { slot: 1, geometry: at(box(0.05, 0.08, 0.04), 0, 0.47, 0.31) },
    { slot: 2, geometry: at(rx(cyl(0, 0.04, 0.12, 4, 1, 1), Math.PI / 2), 0, 0.56, 0.36) }, ...[-0.08, 0.08].map((x) => ({ slot: 2, geometry: at(box(0.03, 0.16, 0.03), x, 0.08, 0) }))] },
  butterfly: { label: 'Butterfly (sprite)', slots: ['butterfly'], build: () => [sprite(0, 0.3, 0.3, 0.15)] },
  bird: { label: 'Small bird (sprite)', slots: ['bird'], build: () => [sprite(0, 0.42, 0.42, 0.2)] },
  fish: { label: 'Fish (sprite)', slots: ['fish'], build: () => [sprite(0, 0.5, 0.5, 0.25)] },
  firefly: { label: 'Firefly (sprite)', slots: [col('gem', [0.85, 1, 0.4], { colorB: [1, 1, 0.8] })], build: () => [sprite(0, 0.14, 0.14, 0.07)] },
  portcullis: { label: 'Iron gate (a button opens it)', slots: ['bars', IRON], build: () => [{ slot: 0, double: true, geometry: at(card(3.2, 3, 4, 3), 0, 1.5, 0) }, { slot: 1, geometry: at(box(3.3, 0.16, 0.16), 0, 3, 0) }, { slot: 1, geometry: at(box(3.3, 0.12, 0.12), 0, 0.06, 0) }] },

  // ---- village kit
  haybale: { label: 'Hay bale', slots: ['hay'], build: () => [{ slot: 0, geometry: at(box(1.1, 0.6, 0.7, 1.1, 0.6), 0, 0.3, 0) }] },
  haystack: { label: 'Haystack', slots: ['hay'], build: () => [{ slot: 0, geometry: turned([[0, 1.0], [0.5, 1.05], [1.3, 0.6], [1.7, 0.12]], 7) }] },
  cart: { label: 'Hand cart', slots: ['planks', WOOD, 'hay'], build: () => [
    { slot: 0, geometry: at(box(1.2, 0.1, 1.9), 0, 0.62, 0) }, ...[-0.58, 0.58].map((x) => ({ slot: 0, geometry: at(box(0.06, 0.4, 1.9), x, 0.86, 0) })), { slot: 0, geometry: at(box(1.2, 0.4, 0.06), 0, 0.86, -0.93) },
    ...[-0.72, 0.72].map((x) => ({ slot: 1, geometry: at(rz(cyl(0.5, 0.5, 0.1, 8, 3, 0.2), Math.PI / 2), x, 0.5, -0.2) })),
    ...[-0.5, 0.5].map((x) => ({ slot: 1, geometry: at(rx(box(0.07, 0.07, 1.3), 0.32), x, 0.42, 1.45) })), { slot: 2, geometry: at(box(1.05, 0.3, 1.7, 1.1, 0.6), 0, 0.8, 0) }] },
  woodpile: { label: 'Wood pile', slots: [WOOD, 'stump'], build: () => [[-0.3, 0.15], [0, 0.15], [0.3, 0.15], [-0.15, 0.41], [0.15, 0.41], [0, 0.67]].flatMap(([x, y]) => [
    { slot: 0, geometry: at(rx(cyl(0.15, 0.15, 1.1, 5, 1, 1.1, true), Math.PI / 2), x, y, 0) }, ...[-1, 1].map((s) => ({ slot: 1, geometry: at(card(0.27, 0.27), x, y, s * 0.551, s > 0 ? 0 : Math.PI) }))]) },
  stump: { label: 'Tree stump', slots: ['bark', 'stump'], build: () => [{ slot: 0, geometry: at(cyl(0.42, 0.55, 0.5, 7, 2, 0.5, true), 0, 0.25, 0) }, { slot: 1, geometry: at(rx(card(0.8, 0.8), -Math.PI / 2), 0, 0.5, 0) }] },
  log: { label: 'Fallen log', slots: ['bark', 'stump'], build: () => [{ slot: 0, geometry: at(rz(cyl(0.34, 0.38, 2.6, 7, 2, 2.6, true), Math.PI / 2), 0, 0.36, 0) }, ...[-1, 1].map((s) => ({ slot: 1, geometry: at(card(0.64, 0.64), s * 1.301, 0.36, 0, (s * Math.PI) / 2) }))] },
  mushroom: { label: 'Giant mushroom', slots: [flat([0.93, 0.9, 0.8]), col('spots', [0.85, 0.15, 0.12], { colorB: [1, 1, 0.95] })], build: () => [
    { slot: 0, geometry: at(cyl(0.2, 0.28, 0.9, 6, 1, 1), 0, 0.45, 0) }, { slot: 1, geometry: turned([[0.75, 0.9], [0.95, 0.85], [1.25, 0.5], [1.38, 0.1]], 8) }, { slot: 0, geometry: at(cyl(0.9, 0.3, 0.02, 8, 1, 1), 0, 0.76, 0) }] },
  scarecrow: { label: 'Scarecrow', slots: [WOOD, 'hay', col('cloth', [0.3, 0.42, 0.62]), col('weave', [0.55, 0.35, 0.2])], build: () => [
    { slot: 0, geometry: at(box(0.09, 2.0, 0.09), 0, 1.0, 0) }, { slot: 0, geometry: at(box(1.7, 0.08, 0.08), 0, 1.5, 0) }, { slot: 2, geometry: at(box(0.6, 0.75, 0.3, 0.6), 0, 1.25, 0) },
    ...[-0.62, 0.62].map((x) => ({ slot: 2, geometry: at(box(0.6, 0.2, 0.2, 0.6), x, 1.5, 0) })), ...[-0.95, 0.95].map((x) => ({ slot: 1, geometry: at(box(0.16, 0.22, 0.16, 0.5), x, 1.46, 0) })),
    { slot: 1, geometry: at(ball(0.25, 0.27, 0.25, 6, 3), 0, 1.88, 0) }, { slot: 3, geometry: turned([[2.02, 0.5], [2.06, 0.26], [2.36, 0.04]], 7) }] },
  windmill: { label: 'Windmill (sails turn)', slots: ['plaster', 'shingles', WOOD, 'curtain', 'door'], build: () => [
    { slot: 0, geometry: at(cyl(1.5, 2.2, 6, 8, 6, 3, true), 0, 3, 0) }, { slot: 1, geometry: at(cyl(0, 1.8, 1.8, 8, 4, 1), 0, 6.9, 0) }, { slot: 4, geometry: at(card(1.1, 1.9), 0, 0.95, 2.14) },
    { slot: 2, geometry: at(rx(cyl(0.14, 0.14, 1.0, 5, 1, 1), Math.PI / 2), 0, 5.3, 1.9) },
    ...[0, 1, 2, 3].flatMap((i) => [{ slot: 2, spin: ['z', 0.07], pivot: [0, 5.3, 2.35], geometry: at(rz(at(box(0.1, 3.6, 0.08), 0, 1.8, 0), (i * Math.PI) / 2), 0, 5.3, 2.35) },
      { slot: 3, double: true, spin: ['z', 0.07], pivot: [0, 5.3, 2.35], geometry: at(rz(at(card(0.8, 2.8, 1, 2), 0.46, 2.1, 0), (i * Math.PI) / 2), 0, 5.3, 2.38) }])] },
  flagpole: { label: 'Flag on a pole', slots: [WOOD, col('curtain', [0.8, 0.2, 0.2])], build: () => [{ slot: 0, geometry: at(cyl(0.05, 0.07, 4.2, 5, 1, 4), 0, 2.1, 0) }, { slot: 1, double: true, sway: 0.5, pivot: [0, 3.6, 0], geometry: at(card(1.3, 0.8, 1, 1), 0.68, 3.6, 0) }] },
  planter: { label: 'Flower box', slots: ['planks', 'flowers'], build: () => [{ slot: 0, geometry: at(box(1.5, 0.4, 0.5), 0, 0.2, 0) }, { slot: 1, geometry: at(box(1.4, 0.12, 0.4, 1.4, 0.4), 0, 0.44, 0) }] },
  washing: { label: 'Washing line', slots: [WOOD, col('cloth', [0.92, 0.9, 0.85]), col('cloth', [0.75, 0.3, 0.3])], build: () => [
    ...[-1.8, 1.8].map((x) => ({ slot: 0, geometry: at(box(0.08, 2.1, 0.08), x, 1.05, 0) })), { slot: 0, geometry: at(box(3.6, 0.025, 0.025), 0, 2.0, 0) },
    ...[[-1.1, 0.7, 0.8, 1], [-0.1, 0.9, 0.6, 2], [1.0, 0.6, 0.9, 1]].map(([x, w, h, s]) => ({ slot: s, double: true, sway: 0.12, pivot: [x, 2.0, 0], geometry: at(card(w, h), x, 2.0 - h / 2, 0) }))] },
  dock: { label: 'Dock', slots: [PLANK, 'bark'], build: () => [{ slot: 0, geometry: at(box(1.8, 0.14, 5, 1), 0, 0.5, 0) }, ...[-0.8, 0.8].flatMap((x) => [-2.2, 0, 2.2].map((z) => ({ slot: 1, geometry: at(cyl(0.1, 0.1, 1.8, 5, 1, 2), x, -0.1, z) })))] },
  boat: { label: 'Rowing boat', slots: [PLANK, 'planks'], build: () => [
    { slot: 0, geometry: at(box(0.9, 0.08, 2.2), 0, 0.1, 0) }, ...[-1, 1].map((s) => ({ slot: 0, geometry: at(rz(box(0.06, 0.5, 2.3), -s * 0.3), s * 0.52, 0.32, 0) })),
    { slot: 0, geometry: at(rx(box(0.95, 0.5, 0.06), 0.4), 0, 0.32, -1.2) }, { slot: 0, geometry: at(rx(box(0.95, 0.5, 0.06), -0.4), 0, 0.32, 1.2) }, { slot: 1, geometry: at(box(0.95, 0.05, 0.3), 0, 0.36, 0.1) }] },
  lilypad: { label: 'Lily pad', slots: [flat([0.25, 0.6, 0.25]), flat([0.95, 0.75, 0.85])], build: () => [{ slot: 0, geometry: at(cyl(0.45, 0.45, 0.02, 7, 1, 1), 0, 0.01, 0) }, { slot: 1, geometry: at(cyl(0, 0.12, 0.14, 5, 1, 1), 0.12, 0.09, 0.1) }] },
  reeds: { label: 'Reeds (cutout cards)', slots: [col('grasstuft', [0.45, 0.55, 0.2])], build: () => [0, 1].map((i) => ({ slot: 0, double: true, geometry: at(card(1.0, 1.6, 1, 1), 0, 0.8, 0, (i * Math.PI) / 2 + 0.3) })) },
  gate: { label: 'Field gate', slots: ['planks', PLANK], build: () => [
    ...[-1.2, 1.2].map((x) => ({ slot: 1, geometry: at(box(0.16, 1.4, 0.16), x, 0.7, 0) })), ...[0.35, 0.75, 1.1].map((y) => ({ slot: 0, geometry: at(box(2.3, 0.12, 0.06), 0, y, 0) })), { slot: 0, geometry: at(rz(box(2.5, 0.1, 0.05), 0.33), 0, 0.72, 0.04) }] },
  sack: { label: 'Sacks', slots: ['weave'], build: () => [[0, 0, 0], [0.5, 0, 0.1], [0.22, 0.34, 0.05]].map(([x, y, z], i) => ({ slot: 0, geometry: at(ball(0.3, 0.22, 0.24, 6, 3), x, y + 0.2, z, i) })) },
  anvil: { label: 'Anvil on a block', slots: [IRON, 'stump', 'bark'], build: () => [
    { slot: 2, geometry: at(cyl(0.34, 0.38, 0.5, 6, 2, 0.5, true), 0, 0.25, 0) }, { slot: 1, geometry: at(rx(card(0.66, 0.66), -Math.PI / 2), 0, 0.5, 0) },
    { slot: 0, geometry: at(box(0.3, 0.14, 0.24), 0, 0.57, 0) }, { slot: 0, geometry: at(box(0.18, 0.12, 0.16), 0, 0.7, 0) }, { slot: 0, geometry: at(box(0.62, 0.14, 0.24), 0.04, 0.83, 0) }, { slot: 0, geometry: at(rz(cyl(0, 0.07, 0.3, 4, 1, 1), Math.PI / 2), -0.42, 0.84, 0) }] },
  fruitcrate: { label: 'Crate of fruit', slots: ['crate', flat([0.9, 0.3, 0.15]), flat([0.95, 0.75, 0.2])], build: () => [
    { slot: 0, geometry: at(box(0.8, 0.4, 0.6, 0.8), 0, 0.2, 0) }, ...[[-0.22, -0.12, 1], [0.05, -0.1, 2], [0.26, -0.14, 1], [-0.12, 0.13, 2], [0.16, 0.12, 1]].map(([x, z, s]) => ({ slot: s, geometry: at(ball(0.12, 0.11, 0.12, 5, 2), x, 0.44, z) }))] },

  // ---- castle kit
  banner: { label: 'Hanging banner', slots: [IRON, col('carpet', [0.6, 0.15, 0.2])], build: () => [{ slot: 0, geometry: at(box(1.1, 0.06, 0.06), 0, 3.2, 0.1) }, { slot: 1, double: true, sway: 0.08, pivot: [0, 3.2, 0.1], geometry: at(card(0.9, 2.2, 1, 2), 0, 2.1, 0.1) }] },
  statue: { label: 'Statue on a plinth', slots: ['marble', 'carved'], build: () => [
    { slot: 1, geometry: at(box(1.0, 0.8, 1.0, 1, 0.8), 0, 0.4, 0) }, { slot: 0, geometry: at(box(0.5, 0.75, 0.32), 0, 1.75, 0) }, ...[-0.14, 0.14].map((x) => ({ slot: 0, geometry: at(box(0.2, 0.6, 0.24), x, 1.1, 0) })),
    { slot: 0, geometry: at(ball(0.19, 0.22, 0.19, 6, 3), 0, 2.33, 0) }, ...[-0.36, 0.36].map((x) => ({ slot: 0, geometry: at(box(0.16, 0.7, 0.2), x, 1.72, 0.03) })), { slot: 0, geometry: at(box(0.07, 1.5, 0.07), 0.36, 1.55, 0.2) }] },
  brokenpillar: { label: 'Broken pillar', slots: ['marble', STONE], build: () => [
    { slot: 1, geometry: at(box(1.1, 0.3, 1.1), 0, 0.15, 0) }, { slot: 0, geometry: at(cyl(0.36, 0.4, 1.3, 7, 2, 1.3, true), 0, 0.95, 0) }, { slot: 0, geometry: at(rx(cyl(0.3, 0.38, 0.02, 7, 1, 1), 0.25), 0, 1.62, 0) },
    { slot: 0, geometry: at(rz(cyl(0.36, 0.36, 1.1, 7, 2, 1.1), Math.PI / 2 - 0.1), 1.3, 0.38, 0.5, 0.6) }] },
  rubble: { label: 'Rubble', slots: [STONE], build: (seed) => [[0, 0, 0.5], [0.6, 0.3, 0.35], [-0.5, 0.4, 0.3], [0.2, -0.5, 0.28], [-0.2, 0.1, 0.22]].map(([x, z, s], i) => ({ slot: 0, geometry: at(rz(box(s * 1.4, s, s * 1.1), 0.2 * (i % 3) - 0.2), x, s * 0.42 + (i === 4 ? 0.4 : 0), z, i * 1.3 + seed) })) },
  cage: { label: 'Iron cage', slots: [IRON, 'bars'], build: () => [
    { slot: 0, geometry: at(cyl(0.6, 0.6, 0.08, 6, 2, 0.2), 0, 0.04, 0) }, { slot: 0, geometry: at(cyl(0.2, 0.6, 0.3, 6, 2, 0.3), 0, 1.75, 0) }, { slot: 1, double: true, geometry: at(cyl(0.58, 0.58, 1.55, 6, 6, 1.5, true), 0, 0.83, 0) }] },
  coffin: { label: 'Coffin', slots: [col('planks', [0.3, 0.22, 0.16]), col('metal', [0.75, 0.62, 0.3])], build: () => [
    { slot: 0, geometry: at(box(0.8, 0.5, 2.0), 0, 0.25, 0) }, { slot: 0, geometry: at(rz(box(0.84, 0.08, 2.04), 0.12), 0.05, 0.58, 0, 0.12) }, { slot: 1, geometry: at(box(0.1, 0.02, 0.5), 0.05, 0.64, 0.2, 0.12) }, { slot: 1, geometry: at(box(0.34, 0.02, 0.1), 0.02, 0.64, 0.3, 0.12) }] },
  bonepile: { label: 'Pile of bones', slots: [flat([0.9, 0.88, 0.78])], build: () => [
    { slot: 0, geometry: at(ball(0.17, 0.18, 0.2, 6, 3), 0.1, 0.3, 0) }, { slot: 0, geometry: at(box(0.18, 0.1, 0.14), 0.1, 0.16, 0.12) },
    ...[[0, 0.3, 0.2], [0.35, -0.2, 1.2], [-0.3, -0.1, 2.3], [-0.1, 0.25, 0.9]].flatMap(([x, z, r]) => [{ slot: 0, geometry: at(rz(cyl(0.035, 0.035, 0.6, 4, 1, 1), Math.PI / 2), x, 0.06, z, r) }, ...[-1, 1].map((s) => ({ slot: 0, geometry: at(at(ball(0.06, 0.06, 0.06, 4, 2), s * 0.3, 0, 0), x, 0.06, z, r) }))])] },
  deadtree: { label: 'Dead tree', slots: [col('bark', [0.3, 0.27, 0.25])], build: () => [
    { slot: 0, geometry: at(cyl(0.16, 0.34, 2.6, 6, 2, 2.6), 0, 1.3, 0) }, { slot: 0, geometry: at(rz(cyl(0.04, 0.13, 1.8, 5, 1, 2), -0.8), 0.72, 2.9, 0) }, { slot: 0, geometry: at(rz(cyl(0.04, 0.12, 1.5, 5, 1, 2), 0.7), -0.55, 2.7, 0, 1.2) },
    { slot: 0, geometry: at(rz(cyl(0.02, 0.07, 1.0, 4, 1, 1), 0.3), -0.2, 3.3, 0.1, 2.6) }, { slot: 0, geometry: at(rz(cyl(0.02, 0.06, 0.9, 4, 1, 1), -1.3), 0.5, 1.9, 0.05, 3.5) }] },
  ironfence: { label: 'Spiked iron fence', slots: ['bars', STONE], build: () => [{ slot: 0, double: true, geometry: at(card(3, 1.4, 4, 1), 0, 0.9, 0) }, ...[-1.5, 1.5].map((x) => ({ slot: 1, geometry: at(box(0.3, 1.7, 0.3), x, 0.85, 0) })), { slot: 1, geometry: at(box(2.7, 0.2, 0.24), 0, 0.1, 0) }] },
  cobweb: { label: 'Cobweb (corner card)', slots: ['cobweb'], build: () => [{ slot: 0, double: true, geometry: at(card(1.6, 1.6), 0.8, 0.8, 0) }] },
  candelabra: { label: 'Candle stand', slots: [col('metal', [0.75, 0.6, 0.25]), flat([0.95, 0.92, 0.8]), 'flame'], build: () => [
    { slot: 0, geometry: at(cyl(0.04, 0.05, 1.5, 5, 1, 1), 0, 0.75, 0) }, { slot: 0, geometry: at(cyl(0.05, 0.26, 0.1, 6, 1, 0.2), 0, 0.05, 0) }, { slot: 0, geometry: at(box(0.8, 0.04, 0.04), 0, 1.45, 0) },
    ...[-0.38, 0, 0.38].flatMap((x) => [{ slot: 1, geometry: at(cyl(0.04, 0.04, 0.24, 4, 1, 1), x, 1.6 + (x ? 0 : 0.08), 0) }, sprite(2, 0.16, 0.24, 1.84 + (x ? 0 : 0.08), { pivot: [x, 1.84 + (x ? 0 : 0.08), 0], geometry: at(card(0.16, 0.24), x, 1.84 + (x ? 0 : 0.08), 0) })])] },
  tomb: { label: 'Stone tomb', slots: ['carved', 'marble'], build: () => [{ slot: 0, geometry: at(box(1.2, 0.7, 2.3, 1.2, 0.7), 0, 0.35, 0) }, { slot: 1, geometry: at(box(1.36, 0.16, 2.46), 0, 0.78, 0) }, { slot: 1, geometry: at(box(0.14, 0.9, 0.1), 0, 1.3, -1.1) }, { slot: 1, geometry: at(box(0.6, 0.14, 0.1), 0, 1.45, -1.1) }] },
  weaponrack: { label: 'Weapon rack', slots: [WOOD, IRON], build: () => [
    ...[-0.7, 0.7].map((x) => ({ slot: 0, geometry: at(box(0.08, 1.3, 0.3), x, 0.65, 0) })), ...[0.4, 1.15].map((y) => ({ slot: 0, geometry: at(box(1.5, 0.07, 0.07), 0, y, 0) })),
    ...[-0.4, 0, 0.4].flatMap((x, i) => [{ slot: 0, geometry: at(rx(cyl(0.025, 0.025, 1.8, 4, 1, 1), -0.14), x, 0.95, 0.12) }, { slot: 1, geometry: at(rx(i === 1 ? box(0.3, 0.26, 0.03) : cyl(0, 0.05, 0.3, 4, 1, 1), -0.14), x, 1.94, 0.25) }])] },

  // ---- snow kit
  snowman: { label: 'Snowman', slots: ['snow', flat([0.12, 0.12, 0.14]), flat([0.95, 0.5, 0.1]), WOOD], build: () => [
    { slot: 0, geometry: at(ball(0.5, 0.45, 0.5, 7, 4), 0, 0.42, 0) }, { slot: 0, geometry: at(ball(0.36, 0.33, 0.36, 7, 4), 0, 1.05, 0) }, { slot: 0, geometry: at(ball(0.26, 0.25, 0.26, 6, 3), 0, 1.55, 0) },
    { slot: 2, geometry: at(rx(cyl(0, 0.05, 0.3, 4, 1, 1), Math.PI / 2), 0, 1.55, 0.36) }, ...[-0.09, 0.09].map((x) => ({ slot: 1, geometry: at(box(0.05, 0.05, 0.03), x, 1.64, 0.24) })),
    { slot: 1, geometry: at(cyl(0.2, 0.2, 0.26, 6, 1, 1), 0, 1.9, 0) }, { slot: 1, geometry: at(cyl(0.32, 0.32, 0.03, 6, 1, 1), 0, 1.78, 0) }, ...[-1, 1].map((s) => ({ slot: 3, geometry: at(rz(cyl(0.02, 0.03, 0.7, 4, 1, 1), s * 1.1), s * 0.62, 1.2, 0) }))] },
  igloo: { label: 'Igloo', slots: [col('blocks', [0.82, 0.9, 0.97]), flat([0.08, 0.1, 0.16])], build: () => [
    { slot: 0, geometry: turned([[0, 1.9], [0.7, 1.75], [1.3, 1.25], [1.7, 0.55], [1.82, 0.05]], 8) }, { slot: 0, geometry: at(rx(cyl(0.75, 0.75, 1.1, 7, 4, 1, true), Math.PI / 2).scale(1, 1.15, 1), 0, 0.3, 2.0) }, { slot: 1, geometry: at(card(1.0, 1.0), 0, 0.5, 2.56) }] },
  icicles: { label: 'Ice spikes', slots: ['ice'], build: (seed) => [[0, 0, 1.5], [0.45, 0.2, 0.9], [-0.4, 0.25, 1.1], [0.1, -0.45, 0.7], [-0.3, -0.3, 0.5]].map(([x, z, h], i) => ({ slot: 0, geometry: at(rz(cyl(0, 0.2 + h * 0.08, h, 5, 1, h), (i % 3 - 1) * 0.14), x, h / 2, z, i + seed) })) },
  sled: { label: 'Sled', slots: ['planks', col('metal', [0.7, 0.2, 0.18])], build: () => [{ slot: 0, geometry: at(box(0.6, 0.06, 1.4), 0, 0.3, 0) }, ...[-0.27, 0.27].flatMap((x) => [{ slot: 1, geometry: at(box(0.05, 0.05, 1.6), x, 0.03, 0) }, { slot: 1, geometry: at(rx(box(0.05, 0.05, 0.4), -0.8), x, 0.15, 0.9) }, ...[-0.4, 0.4].map((z) => ({ slot: 1, geometry: at(box(0.04, 0.26, 0.04), x, 0.16, z) }))])] },
  tent: { label: 'Tent', slots: [col('weave', [0.7, 0.55, 0.35]), WOOD, flat([0.1, 0.08, 0.08])], build: () => [
    ...[-1, 1].map((s) => ({ slot: 0, double: true, geometry: at(rz(at(box(0.04, 2.0, 2.6, 1), 0, 1.0, 0), s * 0.62), s * 1.16, 0, 0) })),
    { slot: 1, geometry: at(box(0.08, 1.75, 0.08), 0, 0.87, 1.3) }, { slot: 2, geometry: at(card(1.2, 1.3), 0, 0.66, 1.25) }] },
  snowdrift: { label: 'Snow drift', slots: ['snow'], build: () => [{ slot: 0, geometry: at(ball(1.4, 0.5, 0.9, 7, 3), 0, 0.05, 0) }] },

  // ---- foundry kit
  gear: { label: 'Gear wheel (turns)', slots: [IRON, col('metal', [0.6, 0.45, 0.2])], build: () => [
    { slot: 0, geometry: at(box(0.3, 1.6, 0.3), 0, 0.8, -0.3) }, { slot: 1, spin: ['z', 0.12], pivot: [0, 1.6, 0], geometry: at(rx(cyl(1.0, 1.0, 0.2, 10, 6, 0.2), Math.PI / 2), 0, 1.6, 0) },
    ...[0, 1, 2, 3, 4, 5, 6, 7].map((i) => ({ slot: 0, spin: ['z', 0.12], pivot: [0, 1.6, 0], geometry: at(rz(at(box(0.3, 0.3, 0.22), 0, 1.1, 0), (i * Math.PI) / 4), 0, 1.6, 0) }))] },
  tank: { label: 'Tank', slots: ['corrugated', IRON, 'hazard'], build: () => [
    { slot: 0, geometry: at(cyl(1.1, 1.1, 2.4, 8, 6, 2.4, true), 0, 1.6, 0) }, { slot: 1, geometry: turned([[2.8, 1.1], [3.1, 0.7], [3.2, 0.05]], 8) }, { slot: 2, geometry: at(cyl(1.13, 1.13, 0.3, 8, 6, 0.3, true), 0, 1.0, 0) },
    ...[0, 1, 2].map((i) => ({ slot: 1, geometry: at(box(0.14, 0.5, 0.14), 0.9 * Math.cos(i * 2.094), 0.25, 0.9 * Math.sin(i * 2.094)) })), { slot: 1, geometry: at(cyl(1.1, 1.1, 0.02, 8, 1, 1), 0, 0.42, 0) }] },
  chimney: { label: 'Chimney (smokes)', slots: ['brick', IRON], build: () => [{ slot: 0, geometry: at(cyl(0.55, 0.8, 5, 7, 4, 5, true), 0, 2.5, 0) }, { slot: 1, geometry: at(cyl(0.62, 0.62, 0.3, 7, 4, 0.3), 0, 5.0, 0) }] },
  girder: { label: 'Girder frame', slots: [col('metal', [0.6, 0.3, 0.2]), 'lattice'], build: () => [
    ...[-1.5, 1.5].map((x) => ({ slot: 0, geometry: at(box(0.2, 3.2, 0.2), x, 1.6, 0) })), { slot: 0, geometry: at(box(3.4, 0.24, 0.24), 0, 3.2, 0) }, { slot: 1, double: true, geometry: at(card(2.8, 0.9, 3, 1), 0, 2.65, 0) }] },
  valve: { label: 'Pipe with a valve wheel', slots: [col('metal', [0.35, 0.45, 0.4]), flat([0.8, 0.15, 0.12])], build: () => [
    { slot: 0, geometry: at(cyl(0.2, 0.2, 1.2, 6, 2, 1.2), 0, 0.6, 0) }, { slot: 0, geometry: at(rz(cyl(0.2, 0.2, 1.4, 6, 2, 1.4), Math.PI / 2), 0.7, 1.2, 0) }, { slot: 0, geometry: at(ball(0.26, 0.26, 0.26, 6, 3), 0, 1.2, 0) },
    { slot: 0, geometry: at(rx(cyl(0.04, 0.04, 0.3, 4, 1, 1), Math.PI / 2), 0, 1.2, 0.36) }, { slot: 1, spin: ['z', 0.05], pivot: [0, 1.2, 0.52], geometry: at(rx(cyl(0.3, 0.3, 0.05, 8, 1, 1, true), Math.PI / 2), 0, 1.2, 0.52) },
    ...[0, 1].map((i) => ({ slot: 1, spin: ['z', 0.05], pivot: [0, 1.2, 0.52], geometry: at(rz(box(0.58, 0.05, 0.04), (i * Math.PI) / 2), 0, 1.2, 0.52) }))] },
  crane: { label: 'Hook on a chain', slots: [IRON, col('stripes', [0.5, 0.5, 0.55], { colorB: [0.2, 0.2, 0.24] }), 'hazard'], build: () => [
    { slot: 0, geometry: at(box(0.3, 4.6, 0.3), -1.6, 2.3, 0) }, { slot: 0, geometry: at(box(2.4, 0.24, 0.24), -0.5, 4.5, 0) }, { slot: 0, geometry: at(rz(box(1.3, 0.12, 0.12), 0.8), -1.2, 4.0, 0) },
    { slot: 1, sway: 0.1, pivot: [0.5, 4.4, 0], geometry: at(cyl(0.04, 0.04, 1.8, 4, 1, 9), 0.5, 3.5, 0) }, { slot: 2, sway: 0.1, pivot: [0.5, 4.4, 0], geometry: at(box(0.4, 0.3, 0.3, 0.4), 0.5, 2.5, 0) },
    { slot: 0, sway: 0.1, pivot: [0.5, 4.4, 0], geometry: at(rz(cyl(0.03, 0.06, 0.4, 4, 1, 1), 0.5), 0.58, 2.2, 0) }] },
  console: { label: 'Control desk', slots: ['panel', IRON, 'nightwindows'], build: () => [{ slot: 1, geometry: at(box(1.4, 0.8, 0.6), 0, 0.4, 0) }, { slot: 0, geometry: at(rx(box(1.4, 0.08, 0.7, 0.7), 0.5), 0, 0.95, 0.05) }, { slot: 2, geometry: at(box(1.2, 0.6, 0.08, 1.2, 0.6), 0, 1.5, -0.26) }] },
  drum: { label: 'Oil drum', slots: [col('corrugated', [0.75, 0.3, 0.15]), IRON], build: () => [{ slot: 0, geometry: at(cyl(0.38, 0.38, 1.0, 7, 3, 1, true), 0, 0.5, 0) }, { slot: 1, geometry: at(cyl(0.4, 0.4, 0.04, 7, 1, 1), 0, 1.0, 0) }] },
  vent: { label: 'Steam vent', slots: ['grate', IRON], build: () => [{ slot: 1, geometry: at(box(0.9, 0.12, 0.9), 0, 0.06, 0) }, { slot: 0, geometry: at(rx(card(0.7, 0.7, 2, 2), -Math.PI / 2), 0, 0.125, 0) }] },
});
