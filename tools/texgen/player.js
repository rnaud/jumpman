// Third-person movement in the manner of Mario 64, written for the test worlds' simple ray collision.
// The rules and numbers come from the movement code this repository used to carry (a port of the original's state
// machine): speeds are kept in the original's units per frame and converted with K, so they can be checked
// against it. 1 unit = 0.0075 world units, 30 frames a second.
//   walking   top speed 32, speed builds by 1.1 - speed/43 a frame, the body turns towards the stick at 11.25 degrees a frame
//   jump      42 + speed/4 upward; a second jump within 5 frames of landing 52 + speed/4; a third at a run 69
//   long jump (crouch + jump at a run) 30 up, speed x1.5 up to 48, half gravity
//   backflip  (crouch + jump standing) 62 up, 16 backwards;  side flip (jump while skidding round) 62 up, 8 forward
//   wall kick 62 up, 24 away from the wall;  gravity 4 a frame, falling no faster than 75, cut short when jump is let go
//   in the air the stick only nudges: 1.5 a frame along the facing, 10 sideways
//   dive      (action at a run or in the air) speed + 15 up to 48, then a belly slide that loses 1 a frame; jump or action gets you up
//   slide kick (crouch + action at a run) 12 up, speed 32, then the same slide feet first;  punch (action standing) a short step forward
//   crawl     (crouch + stick) top speed 8;  swimming 14, afloat with the head out;  ladders 1.6 world units a second
import * as THREE from 'three';

export const K = 0.225, G = 4 * K * 30; // units a frame -> world units a second; gravity in world units a second squared
const DOWN = new THREE.Vector3(0, -1, 0), dir = new THREE.Vector3();
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const toward = (v, target, step) => (v < target ? Math.min(target, v + step) : Math.max(target, v - step));

export function makePlayer() {
  return { fVel: 0, lat: 0, facing: 0, vy: 0, ground: false, action: 'walk', chain: 0, landT: 9, airT: 0, skid: false, wallT: 0, wallAx: 0, kept: 0, ledge: null, climb: 0, noLedge: 0, hurt: 0, pj: false, pz: false, floor: null, events: [], crouch: false, slide: null, punchT: 0, turnT: 0, swim: false, wet: 0, ladder: null, climbY: 0, noGrab: 0, attack: null };
}

/** Advance one frame. p: feet position (Vector3, changed in place). inp: { mag 0..1, yaw (way to go, world), jump, crouch, act, heavy (carrying: plain jumps only, slower) }.
 *  env: { cast(x, y, z, dir, far) -> hit or undefined, STEP, EYE, RADIUS, water(x, z) -> surface height or null, ladders: [{ x, z, y0, y1, nx, nz }] }. */
export function stepPlayer(P, p, inp, dt, env) {
  const { cast, STEP, EYE, RADIUS } = env, pressed = inp.jump && !P.pj, zPressed = inp.crouch && !P.pz, aPressed = !!inp.act && !P.pa; P.pj = inp.jump; P.pz = inp.crouch; P.pa = !!inp.act;
  P.landT += dt; P.hurt = Math.max(0, P.hurt - dt); P.noLedge = Math.max(0, P.noLedge - dt); P.events.length = 0; P.crouch = false; P.punchT = Math.max(0, P.punchT - dt); P.turnT = Math.max(0, P.turnT - dt); P.noGrab = Math.max(0, P.noGrab - dt); P.attack = null;
  const say = (e) => P.events.push(e), fx = () => Math.sin(P.facing), fz = () => Math.cos(P.facing);

  if (P.ledge) { // hanging: forward or jump climbs up, back or crouch lets go
    const l = P.ledge;
    if (P.climb > 0) {
      P.climb -= dt; const t = 1 - Math.max(0, P.climb) / 0.32;
      p.y = l.y0 + (l.top - l.y0) * Math.min(1, t * 1.5); const f = Math.max(0, (t - 0.5) / 0.5); p.x = l.x0 + l.dx * f; p.z = l.z0 + l.dz * f;
      if (P.climb <= 0) { P.ledge = null; P.ground = true; P.action = 'walk'; P.fVel = 0; P.vy = 0; P.landT = 9; }
      return;
    }
    const d = inp.mag > 0.3 ? Math.cos(wrap(inp.yaw - P.facing)) : 0;
    if (pressed || d > 0.5) { P.climb = 0.32; l.y0 = p.y; l.x0 = p.x; l.z0 = p.z; say('climb'); }
    else if (zPressed || d < -0.5) { P.ledge = null; P.action = 'fall'; P.vy = 0; P.noLedge = 0.5; P.ground = false; }
    return;
  }

  if (P.ladder) { // on a ladder: the stick climbs, jump kicks off backwards, the top steps you onto the ledge
    const L = P.ladder, d = inp.mag > 0.3 ? Math.cos(wrap(inp.yaw - P.facing)) : 0, v = d > 0.3 ? 1.6 : d < -0.3 ? -1.9 : 0;
    p.y += v * dt; P.climbY += v * dt; P.vy = 0; P.fVel = 0; P.lat = 0;
    if (pressed) { P.ladder = null; P.facing += Math.PI; P.vy = 42 * K; P.fVel = 12 * K; P.action = 'jump'; P.airT = 0; P.noGrab = 0.4; P.ground = false; say('jump'); }
    else if (L.pole && p.y >= L.y1 - 1.0) { p.y = L.y1 - 1.0; if (v > 0) P.climbY -= v * dt; }
    else if (p.y >= L.y1 - 0.02) { P.ladder = null; p.x = L.x - L.nx * 0.55; p.z = L.z - L.nz * 0.55; p.y = L.y1; P.ground = true; P.action = 'walk'; P.landT = 9; P.noGrab = 0.4; }
    else if (p.y <= L.y0 && v < 0) { P.ladder = null; p.y = L.y0; P.ground = true; P.action = 'walk'; P.landT = 9; P.noGrab = 0.4; }
    return;
  }
  if (!P.noGrab && inp.mag > 0.3 && !P.swim && !inp.heavy) for (const L of env.ladders || []) { // walk or jump into a ladder to take hold of it
    if (L.pole) { const q = Math.hypot(p.x - L.x, p.z - L.z) || 0.01; L.nx = (p.x - L.x) / q; L.nz = (p.z - L.z) / q; } // a pole is taken hold of from whichever side you come
    const ox = p.x - L.x, oz = p.z - L.z, out = ox * L.nx + oz * L.nz, along = Math.abs(ox * L.nz - oz * L.nx);
    if (out > -0.1 && out < (L.pole ? 0.85 : 0.55) && along < 0.4 && p.y > L.y0 - 0.3 && p.y < L.y1 - 0.4 && -(Math.sin(inp.yaw) * L.nx + Math.cos(inp.yaw) * L.nz) > 0.5) {
      P.ladder = L; p.x = L.x + L.nx * 0.3; p.z = L.z + L.nz * 0.3; p.y = Math.max(p.y, L.y0); P.facing = Math.atan2(-L.nx, -L.nz); P.ground = false; P.action = 'ladder'; P.vy = 0; P.fVel = 0; P.slide = null; P.skid = false; P.climbY = 0; say('grab'); return;
    }
  }
  const wy = env.water ? env.water(p.x, p.z) : null, deep = wy != null ? wy - p.y : -1;
  if (P.swim) { const f = wy != null && cast(p.x, p.y + 1.2, p.z, DOWN, 3.2); if (wy == null) P.swim = false; else if (f && wy - f.point.y < 0.95) { P.swim = false; p.y = f.point.y; P.ground = true; P.action = 'walk'; P.vy = 0; P.landT = 9; } } // the bottom comes up under your feet: stand
  if (!P.swim && deep > 1.0 && P.vy <= 0.5) { P.swim = true; P.ground = false; P.action = 'swim'; P.slide = null; P.skid = false; P.chain = 0; P.fVel *= 0.4; say('splash'); }
  if (P.swim) { // afloat: the stick swims, jump leaps out of the water
    const still = Math.abs(P.fVel) < 0.6, want = wy - (still ? 1.02 : 0.5); // upright with the head out when still, flat on the surface when swimming
    P.vy += ((want - p.y) * 30 - P.vy * 9) * dt; P.vy = Math.max(-4, Math.min(4, P.vy));
    if (inp.mag > 0.05) { const diff = wrap(inp.yaw - P.facing); P.facing += Math.sign(diff) * Math.min(Math.abs(diff), 3.2 * dt); P.fVel = toward(P.fVel, 14 * K * inp.mag, 8 * dt); } else P.fVel = toward(P.fVel, 0, 5 * dt);
    P.lat = 0;
    if (pressed && deep < 1.3) { P.swim = false; P.vy = 46 * K; P.action = 'jump'; P.airT = 0; P.chain = 0; say('jump'); }
  } else if (P.ground) {
    const diff = inp.mag > 0.05 ? wrap(inp.yaw - P.facing) : 0;
    P.crouch = inp.crouch && !P.slide && !inp.heavy;
    if (P.slide) { // on your belly after a dive, or feet first after a slide kick: you keep going until it wears off
      P.fVel = toward(P.fVel, 0, (P.slide === 'kick' ? 15 : 9) * dt); if (P.fVel > 2) P.attack = P.slide === 'kick' ? 'kick' : 'dive';
      if (P.fVel < 0.3 && (inp.mag > 0.3 || pressed || aPressed || P.slide === 'kick')) { P.slide = null; P.landT = 0.1; }
      else if (pressed && P.fVel >= 0.3) { P.slide = null; P.ground = false; P.airT = 0; P.action = 'jump'; P.vy = 34 * K; P.chain = 0; say('jump'); } // roll out of it
    }
    else if (P.punchT > 0) { P.fVel = toward(P.fVel, 0, 20 * dt); if (P.punchT > 0.2 && P.punchT < 0.36) P.attack = 'punch'; }
    else if (aPressed && !inp.heavy) {
      const u = P.fVel / K;
      if (inp.crouch && u > 10) { P.slide = 'kick'; P.fVel = Math.max(P.fVel, 32 * K); P.ground = false; P.airT = 0; P.action = 'slidekick'; P.vy = 12 * K; say('skid'); }
      else if (u > 18) { P.ground = false; P.airT = 0; P.action = 'dive'; P.vy = 14 * K; P.fVel = Math.min(48 * K, P.fVel + 15 * K); P.chain = 0; say('spin'); }
      else { P.punchT = 0.42; P.fVel = Math.max(P.fVel, 6 * K); say('punch'); }
    }
    else if (inp.crouch && !inp.heavy && inp.mag > 0.05 && P.fVel <= 9 * K) { // crouching with the stick over: crawl
      P.facing += Math.sign(diff) * Math.min(Math.abs(diff), 4 * dt); P.fVel = toward(P.fVel, 8 * K * inp.mag, 10 * dt);
    }
    else if (P.skid) { P.fVel = toward(P.fVel, 0, 26 * dt); if (P.fVel < 0.6 || Math.abs(diff) < 1.6) { P.skid = false; if (inp.mag > 0.05) P.facing = inp.yaw; } }
    else if (inp.mag > 0.05 && !inp.crouch) {
      if (Math.abs(diff) > 2.1 && P.fVel > 3.6) { P.skid = true; say('skid'); }
      else {
        if (P.fVel < 1.2 && Math.abs(diff) > 1.4 && !P.turnT) P.turnT = 0.26; // turning round on the spot
        P.facing += Math.sign(diff) * Math.min(Math.abs(diff), (P.fVel < 1.2 ? 14 : 5.9) * dt); // from rest you face the stick at once; at a run you carve an arc
        const top = (inp.heavy ? 20 : 32) * K * inp.mag, u = P.fVel / K;
        P.fVel = P.fVel <= top ? Math.min(top, P.fVel + Math.max(0.15, 1.1 - u / 43) * K * 30 * dt) : toward(P.fVel, top, 1 * K * 30 * dt);
      }
    } else P.fVel = toward(P.fVel, 0, (inp.crouch ? 9 : 16) * dt);
    P.lat = 0;
    if (pressed && !P.slide && P.ground) {
      const u = P.fVel / K; P.ground = false; P.airT = 0; P.punchT = 0;
      if (inp.heavy) { P.action = 'jump'; P.vy = 38 * K; P.fVel *= 0.8; P.chain = 0; } else
      if (P.skid) { P.action = 'side'; P.vy = 62 * K; P.fVel = 8 * K; P.facing = inp.mag > 0.05 ? inp.yaw : P.facing + Math.PI; P.skid = false; P.chain = 0; }
      else if (inp.crouch && u > 10) { P.action = 'long'; P.vy = 30 * K; P.fVel = Math.min(48 * K, P.fVel * 1.5); P.chain = 0; }
      else if (inp.crouch) { P.action = 'backflip'; P.vy = 62 * K; P.fVel = -16 * K; P.chain = 0; }
      else if (P.landT < 0.2 && P.chain === 2 && u > 20) { P.action = 'triple'; P.vy = 69 * K; P.chain = 0; }
      else if (P.landT < 0.2 && P.chain === 1) { P.action = 'double'; P.vy = (52 + u * 0.25) * K; P.fVel *= 0.8; P.chain = 2; }
      else { P.action = 'jump'; P.vy = (42 + u * 0.25) * K; P.fVel *= 0.8; P.chain = 1; }
      say(P.action);
    }
  } else {
    P.airT += dt;
    if (P.action === 'dive' || P.action === 'slidekick') { P.vy = Math.max(-75 * K, P.vy - G * dt); P.lat = 0; P.attack = P.action === 'dive' ? 'dive' : 'kick'; }
    else if (P.action === 'pound') { if (P.airT < 0.28) P.vy = 0; else P.vy = Math.min(P.vy, -50 * K); P.fVel = 0; P.lat = 0; }
    else {
      const long = P.action === 'long', cut = (P.action === 'jump' || P.action === 'double') && !inp.jump && P.vy > 20 * K;
      P.vy = Math.max(-75 * K, P.vy - G * (long ? 0.5 : cut ? 4 : 1) * dt);
      const d = wrap(inp.yaw - P.facing), back = P.action === 'backflip';
      if (!back) { P.fVel = toward(P.fVel, 0, 0.35 * K * 30 * dt); if (inp.mag > 0.05) P.fVel += 1.5 * inp.mag * Math.cos(d) * K * 30 * dt; P.fVel = Math.max(-16 * K, Math.min((long ? 48 : 32) * K, P.fVel)); }
      P.lat = inp.mag > 0.05 && !back ? 10 * inp.mag * Math.sin(d) * K : 0;
      if (aPressed && P.airT > 0.05 && !long && !inp.heavy && P.action !== 'backflip') { P.action = 'dive'; P.fVel = Math.min(48 * K, Math.max(P.fVel, 10 * K) + 15 * K); P.vy = Math.max(P.vy * 0.5, 0); P.lat = 0; say('spin'); }
      else if (zPressed && P.airT > 0.1 && !long && !inp.heavy) { P.action = 'pound'; P.airT = 0; P.vy = 0; say('spin'); }
      if (P.wallT > 0) { P.wallT -= dt; if (pressed) { P.facing = P.wallAx ? Math.PI - P.facing : -P.facing; P.vy = 62 * K; P.fVel = 24 * K; P.action = 'wallkick'; P.airT = 0; P.wallT = 0; P.chain = 0; say('wallkick'); } }
    }
  }

  // move one axis at a time, so you slide along walls
  const sx = fx(), sz = fz(), v = [sx * P.fVel + sz * P.lat, sz * P.fVel - sx * P.lat];
  for (let ax = 0; ax < 2; ax++) {
    const d = v[ax] * dt; if (!d) continue;
    dir.set(ax ? 0 : Math.sign(d), 0, ax ? Math.sign(d) : 0);
    if (cast(p.x, p.y + STEP, p.z, dir, RADIUS + Math.abs(d)) || cast(p.x, p.y + EYE - 0.1, p.z, dir, RADIUS + Math.abs(d))) {
      const into = Math.abs(ax ? sz : sx);
      if (!P.ground && P.fVel > 16 * K && into > 0.6 && P.action !== 'pound') { P.wallT = 0.2; P.wallAx = ax; P.fVel = 0; } // hit a wall at speed in the air: a moment to kick off it
      else if (into > 0.85) P.fVel *= P.ground ? 0.6 : 0.3;
      continue;
    }
    if (ax) p.z += d; else p.x += d;
  }
  if (!P.ground) {
    p.y += P.vy * dt;
    if (P.vy > 0 && cast(p.x, p.y + EYE, p.z, dir.set(0, 1, 0), 0.25)) P.vy = 0; // head against a ceiling
    if (P.vy < 0 && !P.noLedge && P.action !== 'pound' && !P.swim) { // falling past an edge you are facing: catch it
      dir.set(sx, 0, sz);
      if (cast(p.x, p.y + 0.85, p.z, dir, RADIUS + 0.25) && !cast(p.x, p.y + 1.45, p.z, dir, RADIUS + 0.55)) {
        const ox = sx * (RADIUS + 0.4), oz = sz * (RADIUS + 0.4), top = cast(p.x + ox, p.y + 1.9, p.z + oz, DOWN, 1.25);
        if (top && top.point.y - p.y > 0.7 && top.point.y - p.y < 1.55) { P.ledge = { top: top.point.y, dx: ox, dz: oz }; p.y = top.point.y - 1.12; P.vy = 0; P.fVel = 0; P.lat = 0; P.action = 'ledge'; P.wallT = 0; say('grab'); return; }
      }
    }
  }
  if (P.swim) { P.floor = null; return; }
  const h = P.vy <= 0 && cast(p.x, p.y + STEP, p.z, DOWN, STEP + (P.ground ? 0.3 : 0.02)); // steps up to STEP high, follows slopes down
  if (h) {
    p.y = h.point.y;
    if (!P.ground) { say(P.action === 'pound' ? 'pound' : 'land'); if (P.action === 'pound' || P.action === 'backflip') P.fVel = 0; if (P.action !== 'jump' && P.action !== 'double') P.chain = 0; P.landT = 0; if (P.action === 'dive') P.slide = 'belly'; P.action = 'walk'; }
    P.vy = 0; P.ground = true; P.floor = h;
  } else { if (P.ground) { P.action = 'fall'; P.airT = 0; P.chain = 0; } P.ground = false; P.floor = null; }
}
