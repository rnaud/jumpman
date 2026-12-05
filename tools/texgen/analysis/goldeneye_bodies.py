#!/usr/bin/env python3
"""GoldenEye bodies, measured: bone lengths and how wide and deep each part is.

  python goldeneye_bodies.py <rom> [work dir]

Reads the body models from a local ROM (see goldeneye.py and goldeneye_models.py for the formats) in the layout they
are stored in: trunk upright, arms straight out to the sides, and the legs laid out sideways along x as well, so a
limb's length runs along x and its thickness is what it spans in y and z. Prints numbers only, as fractions of the
standing height (hip height + trunk + a median head of 243 units). Nothing from the game is stored here.
"""
import sys, os, json, math, statistics
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import goldeneye as G
import goldeneye_models as M

HEAD = 243  # median head height, from goldeneye_heads.py

def span(P, c): return (max(p[c] for p in P) - min(p[c] for p in P)) if P else None

def measure(m):
    J = m['joints']; by = {}
    for tex, vs in m['tris']:
        for v in vs: by.setdefault(v[4], []).append(v[0])
    V = [p for l in by.values() for p in l]
    kids = {}
    for i, j in enumerate(J): kids.setdefault(j[1], []).append(i)
    # the trunk is the root and its one child on the middle line; a leg hangs off the root, an arm off the spine
    root = 0; spine = next(i for i in kids[0] if abs(J[i][2][0]) < 30); neck = next(i for i in kids[spine] if abs(J[i][2][0]) < 30)
    chain = lambda a: [a] + (chain(kids[a][0]) if a in kids else [])
    legs = [chain(i) for i in kids[0] if i != spine]; arms = [chain(i) for i in kids[spine] if i != neck]
    if len(legs) != 2 or len(arms) != 2 or any(len(c) != 3 for c in legs + arms): return None
    d = lambda a, b: math.dist(J[a][2], J[b][2])
    leg = max(legs, key=lambda c: J[c[0]][2][0]); arm = max(arms, key=lambda c: J[c[0]][2][0])  # the pair on +x
    thigh, shin = d(leg[0], leg[1]), d(leg[1], leg[2]); upper, fore = d(arm[0], arm[1]), d(arm[1], arm[2])
    foot = [p for p in V if p[1] < 30 and p[0] > J[leg[2]][2][0] - 40]; hand = [p for p in V if p[1] > 200 and p[0] > J[arm[2]][2][0]]
    if not foot or not hand: return None
    sole = max(p[0] for p in foot) - J[leg[2]][2][0]; handlen = max(p[0] for p in hand) - J[arm[2]][2][0]
    hipY = J[leg[0]][2][1]; H = thigh + shin + sole + (J[neck][2][1] - hipY) + HEAD; floor = hipY - thigh - shin - sole
    f = lambda v: v/H
    out = dict(H=H, hip_joint=f(hipY - floor), shoulder_joint=f(J[arm[0]][2][1] - floor), neck_joint=f(J[neck][2][1] - floor),
               shoulder_joints_apart=f(abs(J[arms[0][0]][2][0] - J[arms[1][0]][2][0])), hip_joints_apart=f(abs(J[legs[0][0]][2][0] - J[legs[1][0]][2][0])),
               thigh=f(thigh), shin=f(shin), ankle_to_sole=f(sole), upper_arm=f(upper), forearm=f(fore), hand=f(handlen),
               foot_length=f(span(foot, 2)), foot_width=f(span(foot, 1)), hand_width=f(span(hand, 2)), hand_thick=f(span(hand, 1)))
    out['fingertip'] = out['shoulder_joint'] - out['upper_arm'] - out['forearm'] - out['hand']  # height of the fingertips with the arm hanging straight
    # trunk: width (x) and depth (z) in slices of height, arms cut off at the shoulder joints
    sx = abs(J[arm[0]][2][0]); trunk = [p for p in V if abs(p[0]) <= sx + 1 and p[1] > hipY - 60]
    def slab(y0, y1): P = [p for p in trunk if y0 <= p[1] - floor < y1]; return (f(span(P, 0)), f(span(P, 2))) if len(P) > 5 else None
    for nm, a, b in [('hips', 0.47, 0.54), ('waist', 0.58, 0.64), ('chest', 0.68, 0.76), ('shoulders', 0.76, 0.84)]:
        s = slab(a*H, b*H)
        if s: out[nm + '_w'], out[nm + '_d'] = s
    # limbs have a ring of points at each end and little between, so: the thickest the part gets anywhere along the bone, and the ring at its far joint
    def part(a, b, low):
        xa, xb = J[a][2][0], J[b][2][0]; side = (lambda p: p[1] < 30) if low else (lambda p: p[1] > 200)
        P = [p for p in V if xa + 20 < p[0] < xb - 20 and side(p)] or [p for p in V if xa - 20 < p[0] < xb + 20 and side(p)]; E = [p for p in V if abs(p[0] - xb) < 45 and side(p)]
        return (f(span(P, 1)), f(span(P, 2))) if len(P) > 3 else None, (f(span(E, 1)), f(span(E, 2))) if len(E) > 3 else None
    for nm, end, a, b, low in [('thigh', 'knee', leg[0], leg[1], True), ('shin', 'ankle', leg[1], leg[2], True), ('upper_arm', 'elbow', arm[0], arm[1], False), ('forearm', 'wrist', arm[1], arm[2], False)]:
        g, e = part(a, b, low)
        if g: out[nm + '_across'], out[nm + '_deep'] = g
        if e: out[end + '_across'], out[end + '_deep'] = e
    return out

def main():
    rom, code, files, T = M.load(sys.argv[1]); rows = {}
    for nm in files:
        if nm[0] != 'C' or not nm.endswith('Z') or nm.startswith('Chead'): continue
        hdr = M.header(code, nm)
        if not hdr or len(hdr['skel']) != 16: continue
        m = M.parse(G.inflate(rom, files[nm])[0], hdr)
        r = measure(m) if m['tris'] else None
        if r: rows[nm] = r
    keys = list(max(rows.values(), key=len)); allk = [k for k in keys if any(r.get(k) is not None for r in rows.values())]
    print(len(rows), 'bodies; median (lowest to highest), as fractions of the standing height')
    for k in allk:
        v = sorted(r[k] for r in rows.values() if r.get(k) is not None)
        print('  %-24s %s  (%s to %s)  n=%d' % (k, round(statistics.median(v), 1 if k == 'H' else 3), round(v[0], 3), round(v[-1], 3), len(v)))
    if len(sys.argv) > 2: os.makedirs(sys.argv[2], exist_ok=True); json.dump(rows, open(os.path.join(sys.argv[2], 'bodies.json'), 'w'))

if __name__ == '__main__': main()
