// Second prop set: the small kit a level needs besides houses and trees. Importing this file registers them in ASSETS.
// Budgets follow GEOMETRY.md: 10 to 250 triangles and 1 to 3 textures per prop.
// Part flags: pivot [x, y, z] = point the part turns about; billboard = always faces the camera (the N64 sprite trick).
import { ASSETS, box, cyl, card, at, mapWorld } from './assets.js';

const PLANK = { material: 'planks', rot: true }, GREEN = { material: 'metal', colorA: [0.2, 0.62, 0.26] };
Object.assign(ASSETS, {
  sign: { label: 'Signpost', slots: [PLANK, 'planks'], build: () => [
    { slot: 0, geometry: at(box(0.14, 1.2, 0.14), 0, 0.6, 0) }, { slot: 1, geometry: at(box(1.1, 0.6, 0.08, 1.1, 0.6), 0, 1.3, 0.08) }] },
  lamp: { label: 'Lamp post', slots: ['metal', 'lantern'], build: () => [
    { slot: 0, geometry: at(cyl(0.06, 0.1, 2.3, 5, 1, 2.3), 0, 1.15, 0) }, { slot: 0, geometry: at(box(0.5, 0.08, 0.5), 0, 2.84, 0) },
    { slot: 1, geometry: at(box(0.4, 0.5, 0.4, 0.4, 0.5), 0, 2.55, 0) }] },
  torch: { label: 'Torch', slots: [PLANK, 'metal', 'flame'], build: () => [
    { slot: 0, geometry: at(cyl(0.06, 0.05, 1.3, 5, 1, 1.3), 0, 0.65, 0) }, { slot: 1, geometry: at(cyl(0.16, 0.08, 0.2, 5, 1, 0.2), 0, 1.38, 0) },
    { slot: 2, double: true, billboard: true, pivot: [0, 1.82, 0], geometry: at(card(0.55, 0.75), 0, 1.82, 0) }] },
  arch: { label: 'Arch', slots: ['blocks', 'trim'], build: () => [
    ...[-1.6, 1.6].map((x) => ({ slot: 0, geometry: mapWorld(at(box(0.9, 3, 0.9), x, 1.5, 0)) })),
    { slot: 0, geometry: mapWorld(at(box(4.1, 0.9, 0.9), 0, 3.45, 0)) }, { slot: 1, geometry: at(box(4.4, 0.3, 1.1, 1.1, 0.3), 0, 4.05, 0) }] },
  doorway: { label: 'Wall with doorway', slots: ['brick', 'trim'], build: () => [
    ...[-1.75, 1.75].map((x) => ({ slot: 0, geometry: mapWorld(at(box(1.9, 3, 0.5), x, 1.5, 0)) })),
    { slot: 0, geometry: mapWorld(at(box(1.6, 0.9, 0.5), 0, 2.55, 0)) }, { slot: 1, geometry: at(box(5.4, 0.25, 0.7, 1.35, 0.25), 0, 3.12, 0) }] },
  windowwall: { label: 'Wall with window', slots: ['brick', 'trim', 'window'], build: () => [
    { slot: 0, geometry: mapWorld(at(box(5.4, 3, 0.5), 0, 1.5, 0)) }, { slot: 1, geometry: at(box(5.4, 0.25, 0.7, 1.35, 0.25), 0, 3.12, 0) },
    ...[1, -1].map((s) => ({ slot: 2, geometry: at(card(1.1, 1.3), 0, 1.7, s * 0.26, s > 0 ? 0 : Math.PI) }))] },
  wallcorner: { label: 'Wall corner', slots: ['brick', 'trim'], build: () => [
    { slot: 0, geometry: mapWorld(at(box(3, 3, 0.5), 1.25, 1.5, 0)) }, { slot: 0, geometry: mapWorld(at(box(0.5, 3, 2.5), 0, 1.5, 1.5)) },
    { slot: 1, geometry: at(box(3.1, 0.25, 0.7, 1.35, 0.25), 1.25, 3.12, 0) }, { slot: 1, geometry: at(box(0.7, 0.25, 2.6, 1.35, 0.25), 0, 3.12, 1.55) }] },
  longbridge: { label: 'Long bridge', slots: [PLANK, 'bark'], build: () => [
    { slot: 0, geometry: at(box(2, 0.16, 9, 1), 0, 1, 0) },
    ...[-1, 1].flatMap((s) => [{ slot: 1, geometry: at(box(0.12, 0.12, 9, 1), s * 0.95, 1.75, 0) }, ...[-4.3, -1.45, 1.45, 4.3].map((z) => ({ slot: 1, geometry: at(box(0.14, 0.9, 0.14), s * 0.95, 1.4, z) }))])] },
  pipe: { label: 'Pipe', slots: [GREEN], build: () => [
    { slot: 0, geometry: at(cyl(0.6, 0.6, 1.5, 8, 3, 1.5), 0, 0.75, 0) }, { slot: 0, geometry: at(cyl(0.74, 0.74, 0.4, 8, 3, 0.4), 0, 1.5, 0) }] },
  chest: { label: 'Chest', slots: ['planks', 'metal'], build: () => [
    { slot: 0, geometry: at(box(1.2, 0.55, 0.8, 0.6), 0, 0.275, 0) }, { slot: 0, geometry: at(box(1.2, 0.3, 0.8, 0.6), 0, 0.72, 0) },
    { slot: 1, geometry: at(box(1.26, 0.07, 0.86), 0, 0.56, 0) }, ...[-0.45, 0.45].map((x) => ({ slot: 1, geometry: at(box(0.1, 0.9, 0.84), x, 0.45, 0) })),
    { slot: 1, geometry: at(box(0.2, 0.24, 0.06), 0, 0.5, 0.42) }] },
  block: { label: 'Floating block', slots: ['tiles', 'trim'], build: () => [
    { slot: 0, geometry: at(box(2, 0.1, 2, 1), 0, 1.45, 0) }, { slot: 1, geometry: at(box(2, 0.5, 2, 1, 0.5), 0, 1.15, 0) }] },
  stall: { label: 'Market stall', slots: [PLANK, 'curtain', 'planks'], build: () => [
    ...[[-1.2, -0.7], [1.2, -0.7], [-1.2, 0.7], [1.2, 0.7]].map(([x, z]) => ({ slot: 0, geometry: at(box(0.12, z < 0 ? 2.5 : 2.1, 0.12), x, z < 0 ? 1.25 : 1.05, z) })),
    { slot: 1, geometry: at(box(2.9, 0.06, 1.9, 0.725, 1.9), 0, 2.32, 0, 0, 0.27) }, { slot: 2, geometry: at(box(2.5, 0.9, 0.7), 0, 0.45, 0.5) }] },
  gravestone: { label: 'Gravestone', slots: ['carved'], build: () => [
    { slot: 0, geometry: at(box(0.8, 1.0, 0.2, 0.8, 1.0), 0, 0.5, 0) }, { slot: 0, geometry: at(cyl(0.4, 0.4, 0.2, 6, 1, 0.2), 0, 1.0, 0, 0, Math.PI / 2) }] },
  bench: { label: 'Bench', slots: ['planks', PLANK], build: () => [
    { slot: 0, geometry: at(box(1.8, 0.1, 0.5), 0, 0.5, 0) }, { slot: 0, geometry: at(box(1.8, 0.45, 0.08), 0, 0.82, -0.24) },
    ...[-0.75, 0.75].map((x) => ({ slot: 1, geometry: at(box(0.12, 0.5, 0.45), x, 0.25, 0) }))] },
  treecard: { label: 'Tree (sprite that faces you)', slots: [{ material: 'treesprite', w: 32, h: 64 }], build: () => [
    { slot: 0, double: true, billboard: true, pivot: [0, 0, 0], geometry: at(card(2.6, 5.2), 0, 2.6, 0) }] },
  pickup: { label: 'Pickup (sprite)', slots: ['gem'], build: () => [
    { slot: 0, double: true, billboard: true, bob: true, pivot: [0, 0.95, 0], geometry: at(card(0.6, 0.6), 0, 0.95, 0) }] },
});
