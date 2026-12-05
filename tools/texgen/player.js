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
import * as THREE from 'three';

export const K = 0.225, G = 4 * K * 30; // units a frame -> world units a second; gravity in world units a second squared
const DOWN = new THREE.Vector3(0, -1, 0), dir = new THREE.Vector3();
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const toward = (v, target, step) => (v < target ? Math.min(target, v + step) : Math.max(target, v - step));

export function makePlayer() {
  return { fVel: 0, lat: 0, facing: 0, vy: 0, ground: false, action: 'walk', chain: 0, landT: 9, airT: 0, skid: false, wallT: 0, wallAx: 0, kept: 0, ledge: null, climb: 0, noLedge: 0, hurt: 0, pj: false, pz: false, floor: null, events: [], crouch: false };
}

/** Advance one frame. p: feet position (Vector3, changed in place). inp: { mag 0..1, yaw (way to go, world), jump, crouch }.
 *  env: { cast(x, y, z, dir, far) -> hit or undefined, STEP, EYE, RADIUS }. */
export function stepPlayer(P, p, inp, dt, env) {
  const { cast, STEP, EYE, RADIUS } = env, pressed = inp.jump && !P.pj, zPressed = inp.crouch && !P.pz; P.pj = inp.jump; P.pz = inp.crouch;
  P.landT += dt; P.hurt = Math.max(0, P.hurt - dt); P.noLedge = Math.max(0, P.noLedge - dt); P.events.length = 0; P.crouch = false;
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

  if (P.ground) {
    const diff = inp.mag > 0.05 ? wrap(inp.yaw - P.facing) : 0;
    P.crouch = inp.crouch;
    if (P.skid) { P.fVel = toward(P.fVel, 0, 26 * dt); if (P.fVel < 0.6 || Math.abs(diff) < 1.6) { P.skid = false; if (inp.mag > 0.05) P.facing = inp.yaw; } }
    else if (inp.mag > 0.05 && !inp.crouch) {
      if (Math.abs(diff) > 2.1 && P.fVel > 3.6) { P.skid = true; say('skid'); }
      else {
        P.facing += Math.sign(diff) * Math.min(Math.abs(diff), (P.fVel < 1.2 ? 14 : 5.9) * dt); // from rest you face the stick at once; at a run you carve an arc
        const top = 32 * K * inp.mag, u = P.fVel / K;
        P.fVel = P.fVel <= top ? Math.min(top, P.fVel + Math.max(0.15, 1.1 - u / 43) * K * 30 * dt) : toward(P.fVel, top, 1 * K * 30 * dt);
      }
    } else P.fVel = toward(P.fVel, 0, (inp.crouch ? 9 : 16) * dt);
    P.lat = 0;
    if (pressed) {
      const u = P.fVel / K; P.ground = false; P.airT = 0;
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
    if (P.action === 'pound') { if (P.airT < 0.28) P.vy = 0; else P.vy = Math.min(P.vy, -50 * K); P.fVel = 0; P.lat = 0; }
    else {
      const long = P.action === 'long', cut = (P.action === 'jump' || P.action === 'double') && !inp.jump && P.vy > 20 * K;
      P.vy = Math.max(-75 * K, P.vy - G * (long ? 0.5 : cut ? 4 : 1) * dt);
      const d = wrap(inp.yaw - P.facing), back = P.action === 'backflip';
      if (!back) { P.fVel = toward(P.fVel, 0, 0.35 * K * 30 * dt); if (inp.mag > 0.05) P.fVel += 1.5 * inp.mag * Math.cos(d) * K * 30 * dt; P.fVel = Math.max(-16 * K, Math.min((long ? 48 : 32) * K, P.fVel)); }
      P.lat = inp.mag > 0.05 && !back ? 10 * inp.mag * Math.sin(d) * K : 0;
      if (zPressed && P.airT > 0.1 && !long) { P.action = 'pound'; P.airT = 0; P.vy = 0; say('spin'); }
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
    if (P.vy < 0 && !P.noLedge && P.action !== 'pound') { // falling past an edge you are facing: catch it
      dir.set(sx, 0, sz);
      if (cast(p.x, p.y + 0.85, p.z, dir, RADIUS + 0.25) && !cast(p.x, p.y + 1.45, p.z, dir, RADIUS + 0.55)) {
        const ox = sx * (RADIUS + 0.4), oz = sz * (RADIUS + 0.4), top = cast(p.x + ox, p.y + 1.9, p.z + oz, DOWN, 1.25);
        if (top && top.point.y - p.y > 0.7 && top.point.y - p.y < 1.55) { P.ledge = { top: top.point.y, dx: ox, dz: oz }; p.y = top.point.y - 1.12; P.vy = 0; P.fVel = 0; P.lat = 0; P.action = 'ledge'; P.wallT = 0; say('grab'); return; }
      }
    }
  }
  const h = P.vy <= 0 && cast(p.x, p.y + STEP, p.z, DOWN, STEP + (P.ground ? 0.3 : 0.02)); // steps up to STEP high, follows slopes down
  if (h) {
    p.y = h.point.y;
    if (!P.ground) { say(P.action === 'pound' ? 'pound' : 'land'); if (P.action === 'pound' || P.action === 'backflip') P.fVel = 0; if (P.action !== 'jump' && P.action !== 'double') P.chain = 0; P.landT = 0; P.action = 'walk'; }
    P.vy = 0; P.ground = true; P.floor = h;
  } else { if (P.ground) { P.action = 'fall'; P.airT = 0; P.chain = 0; } P.ground = false; P.floor = null; }
}
