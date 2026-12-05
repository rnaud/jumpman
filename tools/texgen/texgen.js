// Entry point: the generator core plus every registered material.
import './materials2.js';
import './materials3.js';
import './materials4.js';
import { CATEGORIES as C2 } from './materials2.js';
export * from './core.js';
export const CATEGORIES = [...C2, 'Characters'];
