// Fourth prop set: the furniture of a facility (GOLDENEYE.md). Each one is a box or two with a picture on the
// front, 12 to 60 triangles, and each belongs to a family: the same mesh with a different picture and tint.
// family(name, v) gives the texture overrides for member v, so a room of lockers or crates is not a row of clones.
import { ASSETS, box, cyl, card, at } from './assets.js';

const flat = (c) => ({ material: 'flatcolor', colorA: c }), pic = (material, more = {}) => ({ material, ...more });
const STEEL = flat([0.42, 0.44, 0.48]), DARKSTEEL = flat([0.2, 0.21, 0.24]), BEIGE = flat([0.62, 0.6, 0.54]);
const lay = (g, x, y, z, ry = 0) => at(g, x, y, z, ry, -Math.PI / 2);
const legs = (w, d, h, t = 0.05) => [-1, 1].flatMap((a) => [-1, 1].map((b) => at(box(t, h, t), (a * (w - t)) / 2, h / 2, (b * (d - t)) / 2)));

Object.assign(ASSETS, {
  terminal: { label: 'Console (family)', slots: [STEEL, 'consolepanel', 'screen', pic('plate', { kind: 1 })], build: () => [
    { slot: 0, geometry: at(box(0.95, 0.88, 0.8), 0, 0.44, 0) }, { slot: 0, geometry: at(box(0.95, 0.62, 0.34), 0, 1.19, -0.23) },
    { slot: 1, geometry: at(card(0.9, 0.44), 0, 0.9, 0.17, 0, -1.25) }, { slot: 2, geometry: at(card(0.62, 0.46), 0, 1.2, -0.055) }, { slot: 3, geometry: at(card(0.8, 0.7), 0, 0.42, 0.405) }] },
  monitor: { label: 'Wall screen (family)', slots: [DARKSTEEL, 'screen'], build: () => [{ slot: 0, geometry: at(box(0.95, 0.72, 0.14), 0, 0, 0) }, { slot: 1, geometry: at(card(0.9, 0.67), 0, 0, 0.075) }] },
  tvset: { label: 'Television', slots: [flat([0.24, 0.2, 0.17]), 'tvfront'], build: () => [{ slot: 0, geometry: at(box(0.64, 0.5, 0.5), 0, 0.25, 0) }, { slot: 1, geometry: at(card(0.62, 0.48), 0, 0.25, 0.255) }] },
  locker: { label: 'Locker (family)', slots: [STEEL, 'lockerfront'], build: () => [{ slot: 0, geometry: at(box(0.46, 1.8, 0.46), 0, 0.9, 0) }, { slot: 1, geometry: at(card(0.44, 1.76), 0, 0.9, 0.235) }] },
  cabinet: { label: 'Filing cabinet (family)', slots: [BEIGE, 'drawers'], build: () => [{ slot: 0, geometry: at(box(0.5, 1.3, 0.6), 0, 0.65, 0) }, { slot: 1, geometry: at(card(0.48, 1.26), 0, 0.65, 0.305) }] },
  desk: { label: 'Desk with keyboard', slots: [BEIGE, 'keyboard', DARKSTEEL], build: () => [
    { slot: 0, geometry: at(box(1.5, 0.06, 0.76), 0, 0.8, 0) }, { slot: 2, geometry: at(box(0.05, 0.78, 0.7), -0.7, 0.39, 0) }, { slot: 2, geometry: at(box(0.05, 0.78, 0.7), 0.7, 0.39, 0) }, { slot: 2, geometry: at(box(1.36, 0.4, 0.04), 0, 0.56, -0.3) },
    { slot: 1, geometry: lay(card(0.5, 0.18), 0.2, 0.835, 0.16) }] },
  chair: { label: 'Chair', slots: [flat([0.14, 0.14, 0.16]), STEEL], build: () => [
    { slot: 0, geometry: at(box(0.46, 0.07, 0.46), 0, 0.47, 0) }, { slot: 0, geometry: at(box(0.46, 0.46, 0.06), 0, 0.84, -0.2) }, ...legs(0.44, 0.44, 0.44, 0.04).map((geometry) => ({ slot: 1, geometry }))] },
  mcrate: { label: 'Metal crate (family)', slots: ['metalcrate'], build: () => [{ slot: 0, geometry: at(box(0.9, 0.9, 0.9, 0.9), 0, 0.45, 0) }] },
  cardbox: { label: 'Cardboard box (family)', slots: ['cardboard'], build: () => [{ slot: 0, geometry: at(box(0.7, 0.6, 0.7, 0.7, 0.6), 0, 0.3, 0) }] },
  boxstack: { label: 'Stack of boxes', slots: ['cardboard', pic('cardboard', { seed: 3 })], build: () => [
    { slot: 0, geometry: at(box(0.7, 0.6, 0.7, 0.7, 0.6), -0.4, 0.3, 0, 0.1) }, { slot: 1, geometry: at(box(0.7, 0.6, 0.7, 0.7, 0.6), 0.42, 0.3, 0.05, -0.2) }, { slot: 0, geometry: at(box(0.7, 0.6, 0.7, 0.7, 0.6), 0.02, 0.9, 0.02, 0.5) }] },
  fueldrum: { label: 'Fuel drum (family)', slots: ['drum'], build: () => [{ slot: 0, geometry: at(cyl(0.3, 0.3, 0.95, 10, 2, 1), 0, 0.475, 0) }] },
  shelf: { label: 'Shelves (family)', slots: [flat([0.3, 0.2, 0.12]), 'shelfrow'], build: () => [{ slot: 0, geometry: at(box(1.8, 1.7, 0.42), 0, 0.85, 0) }, { slot: 1, geometry: at(card(1.74, 1.64), 0, 0.85, 0.215) }] },
  sdoor: { label: 'Steel door (family)', slots: ['steeldoor'], build: () => [{ slot: 0, geometry: at(box(1.3, 2.3, 0.1, 1.3, 2.3), 0, 1.15, 0) }] },
  wallsign: { label: 'Wall sign (family)', slots: ['signage'], build: () => [{ slot: 0, double: true, geometry: at(card(0.6, 0.6), 0, 0, 0) }] },
  wallvent: { label: 'Wall vent', slots: [pic('plate', { kind: 1 })], build: () => [{ slot: 0, geometry: at(box(0.8, 0.8, 0.06, 0.8), 0, 0, 0) }] },
  beacon: { label: 'Signal lamp', slots: [DARKSTEEL, 'lamp'], build: () => [{ slot: 0, geometry: at(box(0.24, 0.24, 0.1), 0, 0, 0) }, { slot: 1, geometry: at(card(0.2, 0.2), 0, 0, 0.055) }] },
  barrier: { label: 'Barrier', slots: ['hazard', DARKSTEEL], build: () => [
    { slot: 0, geometry: at(box(1.8, 0.24, 0.08, 0.6, 0.24), 0, 0.82, 0) }, { slot: 1, geometry: at(box(0.08, 0.95, 0.4), -0.8, 0.475, 0) }, { slot: 1, geometry: at(box(0.08, 0.95, 0.4), 0.8, 0.475, 0) }] },
});

const SCREENS = [undefined, [0.95, 0.62, 0.12], [0.3, 0.7, 1]], PAINT = [[0.42, 0.44, 0.48], [0.36, 0.42, 0.36], [0.5, 0.46, 0.38], [0.34, 0.38, 0.48]];
const CRATES = [undefined, [0.36, 0.38, 0.42], [0.48, 0.42, 0.3]], DRUMS = [undefined, [0.5, 0.2, 0.16], [0.24, 0.36, 0.26], [0.45, 0.45, 0.47], [0.55, 0.45, 0.12]];
const tint = (spec, c) => (c ? { ...spec, colorA: c } : spec);
const WOODS = [undefined, [0.5, 0.36, 0.2], [0.68, 0.56, 0.36], [0.36, 0.26, 0.18]], CLAYS = [undefined, [0.82, 0.74, 0.58], [0.3, 0.42, 0.62], [0.42, 0.5, 0.34], [0.5, 0.26, 0.2]], CLOTHS = [undefined, [0.2, 0.3, 0.6], [0.2, 0.45, 0.25], [0.75, 0.6, 0.15], [0.45, 0.2, 0.5]];
const FAMILY = {
  terminal: (v) => ({ 0: flat(PAINT[v % 4]), 1: pic('consolepanel', { seed: 1 + v }), 2: tint(pic('screen', { seed: 1 + v, kind: v % 4 }), SCREENS[v % 3]) }),
  monitor: (v) => ({ 1: tint(pic('screen', { seed: 11 + v, kind: v % 4 }), SCREENS[v % 3]) }),
  locker: (v) => ({ 0: flat(PAINT[v % 4]), 1: tint(pic('lockerfront', { seed: 1 + (v % 6) }), PAINT[v % 4]) }),
  cabinet: (v) => ({ 1: pic('drawers', { seed: 1 + (v % 3) }) }),
  mcrate: (v) => ({ 0: tint(pic('metalcrate', { seed: 1 + (v % 6) }), CRATES[v % 3]) }),
  cardbox: (v) => ({ 0: pic('cardboard', { seed: 1 + (v % 5) }) }),
  fueldrum: (v) => ({ 0: tint(pic('drum', { seed: 1 + (v % 6) }), DRUMS[v % 5]) }),
  shelf: (v) => ({ 1: pic('shelfrow', { seed: 1 + (v % 4) }) }),
  sdoor: (v) => ({ 0: pic('steeldoor', { seed: 1 + (v % 6) }) }),
  wallsign: (v) => ({ 0: tint(pic('signage', { seed: 1 + v, kind: v % 5 }), v % 5 === 1 ? [0.96, 0.96, 0.93] : undefined) }), // the no-entry sign's bar and ring are white, not the warning yellow
  // the older worlds' common props: placed without a picture of their own, each takes a member by where it stands (worlds.js put)
  crate: (v) => ({ 0: tint({ material: 'crate', seed: 1 + (v % 4) }, WOODS[v % 4]) }),
  barrel: (v) => ({ 0: tint({ material: 'planks', rot: true, seed: 1 + (v % 3) }, WOODS[(v + 1) % 4]), 1: tint({ material: 'metal' }, [undefined, [0.3, 0.3, 0.33], [0.7, 0.55, 0.25]][v % 3]) }),
  pot: (v) => ({ 0: tint({ material: 'pottery', seed: 1 + (v % 4) }, CLAYS[v % 5]) }),
  jar: (v) => ({ 0: tint({ material: 'pottery', seed: 5 + (v % 4) }, CLAYS[(v + 2) % 5] || [0.3, 0.42, 0.62]) }),
  banner: (v) => ({ 1: tint({ material: 'carpet', seed: 1 + (v % 4) }, CLOTHS[v % 5]) }),
  flagpole: (v) => ({ 1: tint({ material: 'curtain', seed: 1 + (v % 3) }, CLOTHS[(v + 1) % 5]) }),
  stall: (v) => ({ 1: tint({ material: 'curtain', seed: 1 + (v % 3) }, CLOTHS[(v + 3) % 5]) }),
  sack: (v) => ({ 0: tint({ material: 'weave', seed: 1 + (v % 3) }, [undefined, [0.7, 0.62, 0.45], [0.5, 0.42, 0.3]][v % 3]) }),
  gravestone: (v) => ({ 0: { material: 'carved', seed: 1 + (v % 5), ...(v % 3 === 2 ? { overlay: 'moss', overlayAmount: 0.5 } : {}) } }),
  planter: (v) => ({ 1: { material: 'flowers', seed: 1 + (v % 4) } }),
};
/** Props that take a family member by themselves when a world places them without saying which. */
export const AUTO = new Set(['crate', 'barrel', 'pot', 'jar', 'banner', 'flagpole', 'stall', 'sack', 'gravestone', 'planter']);
/** Texture overrides for member v of a prop family ({} for props that have none). */
export const family = (name, v = 0) => (FAMILY[name] ? FAMILY[name](v) : {});
export const FAMILIES = Object.keys(FAMILY);
