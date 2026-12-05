#!/usr/bin/env python3
"""Measure how the N64 games build 3D: triangle budgets, triangle size, slopes, texel density, vertex colours.
usage: geometry.py <assets dir> <out.json>   (assets dir holds courses/*.json, levels/**.glb, actors/**.glb)"""
import json, struct, sys, os, glob
import numpy as np
A, OUT = sys.argv[1], sys.argv[2]
PH = 160.0  # player height in course units (Mario's hitbox), used to express sizes in "player heights"
CT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
NC = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}

def load(path):
    b = open(path, 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; j = json.loads(b[20:20 + n]); bin_ = b[28 + n:]
    def acc(i):
        a = j['accessors'][i]; bv = j['bufferViews'][a['bufferView']]; dt = np.dtype(CT[a['componentType']]); nc = NC[a['type']]
        off = bv.get('byteOffset', 0) + a.get('byteOffset', 0); st = bv.get('byteStride', 0)
        if st and st != dt.itemsize * nc:
            arr = np.ndarray((a['count'], nc), dt, bin_, off, (st, dt.itemsize)).copy()
        else: arr = np.frombuffer(bin_, dt, a['count'] * nc, off).reshape(a['count'], nc)
        if a.get('normalized') and dt != np.float32: arr = arr.astype(np.float32) / np.iinfo(dt).max
        return arr
    def imgsize(i):
        im = j['images'][i]
        if 'bufferView' not in im: return None
        bv = j['bufferViews'][im['bufferView']]; o = bv.get('byteOffset', 0); d = bin_[o:o + 32]
        return struct.unpack('>II', d[16:24]) if d[:4] == b'\x89PNG' else None
    def mat(n):
        if 'matrix' in n: return np.array(n['matrix'], float).reshape(4, 4).T
        m = np.eye(4); t = n.get('translation'); r = n.get('rotation'); s = n.get('scale')
        if s: m = np.diag(list(s) + [1.0])
        if r:
            x, y, z, w = r; R = np.eye(4)
            R[:3, :3] = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]
            m = R @ m
        if t: T = np.eye(4); T[:3, 3] = t; m = T @ m
        return m
    prims = []
    def walk(i, M):
        n = j['nodes'][i]; M = M @ mat(n)
        if 'mesh' in n:
            for p in j['meshes'][n['mesh']]['primitives']:
                if p.get('mode', 4) != 4 or 'POSITION' not in p['attributes']: continue
                P = acc(p['attributes']['POSITION']).astype(float); P = P @ M[:3, :3].T + M[:3, 3]
                I = acc(p['indices']).reshape(-1, 3).astype(np.int64) if 'indices' in p else np.arange(len(P)).reshape(-1, 3)
                C = acc(p['attributes']['COLOR_0']).astype(float)[:, :3] if 'COLOR_0' in p['attributes'] else None
                U = acc(p['attributes']['TEXCOORD_0']).astype(float) if 'TEXCOORD_0' in p['attributes'] else None
                m = j['materials'][p['material']] if 'material' in p else {}
                ti = m.get('pbrMetallicRoughness', {}).get('baseColorTexture', {}).get('index')
                size = imgsize(j['textures'][ti]['source']) if ti is not None else None
                prims.append(dict(P=P, I=I, C=C, U=U, size=size, mat=p.get('material', -1), alpha=m.get('alphaMode', 'OPAQUE'), lit='NORMAL' in p['attributes']))
        for c in n.get('children', []): walk(c, M)
    sc = j['scenes'][j.get('scene', 0)] if j.get('scenes') else {'nodes': range(len(j['nodes']))}
    for r in sc['nodes']: walk(r, np.eye(4))
    return prims, len(j.get('animations', []))

def wq(v, w, q):  # weighted quantile
    o = np.argsort(v); c = np.cumsum(w[o]); return float(v[o][np.searchsorted(c, q * c[-1])])

def measure(prims, unit):
    T = dict(tris=0, verts=0)
    areas, edges, ny, lums, sats, dens, reps, hy, alphaA, wallang, lrange, sizes = [], [], [], [], [], [], [], [], 0.0, [], [], {}
    lo, hi = np.full(3, 1e18), np.full(3, -1e18); mats = set(); vc = 0; lit = 0
    for p in prims:
        P, I = p['P'], p['I']
        if not len(I): continue
        a, b, c = P[I[:, 0]], P[I[:, 1]], P[I[:, 2]]; n = np.cross(b - a, c - a); ar = np.linalg.norm(n, axis=1) / 2; ok = ar > 1e-9
        if not ok.any(): continue
        a, b, c, n, ar, I2 = a[ok], b[ok], c[ok], n[ok], ar[ok], I[ok]
        T['tris'] += len(ar); T['verts'] += len(P); mats.add(p['mat']); lo = np.minimum(lo, P.min(0)); hi = np.maximum(hi, P.max(0))
        areas.append(ar); nn = n / (2 * ar[:, None]); ny.append(nn[:, 1]); hy.append((a[:, 1] + b[:, 1] + c[:, 1]) / 3)
        e = np.stack([np.linalg.norm(b - a, axis=1), np.linalg.norm(c - b, axis=1), np.linalg.norm(a - c, axis=1)], 1); edges.append(e.max(1))
        w = np.abs(nn[:, 1]) < 0.3; ang = np.degrees(np.arctan2(nn[:, 2], nn[:, 0])) % 90; wallang.append(np.where(w, np.minimum(ang, 90 - ang), -1))
        if p['alpha'] != 'OPAQUE': alphaA += ar.sum()
        if p['lit']: lit += len(ar)
        if p['C'] is not None:
            C = p['C']; C = C / 255 if C.max() > 1.5 else C; cl = C[I2]  # tri x 3 x rgb
            L = cl.mean(2); lums.append(L.mean(1)); lrange.append(L.max(1) - L.min(1)); mx, mn = cl.max(2).mean(1), cl.min(2).mean(1); sats.append((mx - mn) / np.maximum(mx, 1e-6)); vc += len(ar)
        else: lums.append(np.full(len(ar), np.nan)); lrange.append(np.full(len(ar), np.nan)); sats.append(np.full(len(ar), np.nan))
        if p['U'] is not None and p['size']:
            U = p['U'][I2]; ua = np.abs(np.cross(U[:, 1] - U[:, 0], U[:, 2] - U[:, 0])) / 2
            dens.append(np.sqrt(ua * p['size'][0] * p['size'][1] / ar) * unit)  # texels per player height
            reps.append(np.maximum(np.ptp(U[:, :, 0], axis=1), np.ptp(U[:, :, 1], axis=1)))  # texture repeats across one triangle
            sizes[f"{p['size'][0]}x{p['size'][1]}"] = sizes.get(f"{p['size'][0]}x{p['size'][1]}", 0) + float(ar.sum())
        else: dens.append(np.full(len(ar), np.nan)); reps.append(np.full(len(ar), np.nan))
    if not T['tris']: return None
    cat = lambda x: np.concatenate(x)
    ar, ny, ed, L, S, D, R, H, WA, LR = cat(areas), cat(ny), cat(edges), cat(lums), cat(sats), cat(dens), cat(reps), cat(hy), cat(wallang), cat(lrange)
    tot = ar.sum(); ext = (hi - lo) / unit; f = lambda m: float(ar[m].sum() / tot)
    r = dict(T, mats=len(mats), size=[round(float(v), 2) for v in ext], area=float(tot / unit ** 2), vcol=vc / T['tris'], lit=lit / T['tris'], alpha=float(alphaA / tot),
             flat=f(np.abs(ny) > 0.94), gentle=f((np.abs(ny) <= 0.94) & (np.abs(ny) > 0.7)), steep=f((np.abs(ny) <= 0.7) & (np.abs(ny) > 0.3)), wall=f(np.abs(ny) <= 0.3), vertical=f(np.abs(ny) < 0.05),
             edge_med=float(np.median(ed) / unit), edge_p90=float(np.quantile(ed, .9) / unit), edge_area_med=wq(ed, ar, .5) / unit)
    w = WA >= 0
    if w.any(): r['wall_axis'] = float(ar[w & (WA < 4)].sum() / ar[w].sum()); r['wall_45'] = float(ar[w & (WA > 41)].sum() / ar[w].sum())
    m = ~np.isnan(L)
    if m.any():
        r.update(lum=float(np.average(L[m], weights=ar[m])), lum_p10=wq(L[m], ar[m], .1), lum_p90=wq(L[m], ar[m], .9), sat=float(np.average(S[m], weights=ar[m])), tinted=float(ar[m][S[m] > 0.15].sum() / ar[m].sum()),
                 grad=float(np.average(LR[m], weights=ar[m])), graded=float(ar[m][LR[m] > 0.08].sum() / ar[m].sum()))
        if H[m].std() > 0 and L[m].std() > 0: r['lum_height'] = float(np.corrcoef(H[m], L[m])[0, 1]); r['lum_up'] = float(np.corrcoef(ny[m], L[m])[0, 1])
    m = ~np.isnan(D) & (D > 0)
    if m.any(): r.update(texel=wq(D[m], ar[m], .5), texel_p10=wq(D[m], ar[m], .1), texel_p90=wq(D[m], ar[m], .9), rep=wq(R[m], ar[m], .5), rep_p90=wq(R[m], ar[m], .9), texsizes=dict(sorted(sizes.items(), key=lambda kv: -kv[1])[:4]))
    # plateaus: share of flat area sitting in its 3 most common height bands (band = quarter of a player height)
    fl = np.abs(ny) > 0.94
    if fl.any(): hb = np.round(H[fl] / (unit / 4)); u, inv = np.unique(hb, return_inverse=True); s = np.bincount(inv, ar[fl]); r['plateau3'] = float(np.sort(s)[-3:].sum() / s.sum()); r['levels'] = int((s > 0.03 * s.sum()).sum())
    return r

def game(name):
    return 'bk' if name.startswith('bk_') else 'mk64' if name.startswith('mk64_') else None
out = dict(levels=[], props=[])
oot = set()
for f in sorted(glob.glob(f'{A}/courses/*.json')):
    if f.endswith('.ext.json'): continue
    j = json.load(open(f)); name = os.path.basename(f)[:-5]; mp = j.get('model')
    if not mp or not os.path.exists(f'{A}/{mp}') or os.path.getsize(f'{A}/{mp}') > 20e6: continue
    g = game(name) or ('oot' if 'props' in j or 'roomBounds' in j else 'sm64')
    try:
        if g == 'sm64':  # SM64 models are 1/100 scale and a level is split over several files: take them all
            prims = [q for m in sorted(glob.glob(f'{A}/{os.path.dirname(mp)}/*.glb')) for q in load(m)[0]] if '.' not in name else load(f'{A}/{mp}')[0]
        else: prims, _ = load(f'{A}/{mp}')
    except Exception as e: print('fail', name, e); continue
    r = measure(prims, PH / 100 if g == 'sm64' else PH)
    if not r: continue
    V = np.array(j.get('vertices') or [[0, 0, 0]], float); cs = (V.max(0) - V.min(0)) / PH
    T = np.array([t[:3] for t in (j.get('triangles') or [])], int)
    if len(T) and len(V) > 2:  # the collision mesh is the playable space, in the same units for every game
        r['coll'] = measure([dict(P=V, I=T, C=None, U=None, size=None, mat=0, alpha='OPAQUE', lit=False)], PH)
    r.update(name=name, game=g, objects=len(j.get('objects') or []) + len(j.get('props') or []), coll_tris=len(j.get('triangles') or []), coll_size=[round(float(v), 1) for v in cs])
    out['levels'].append(r); print(name, g, r['tris'], r['size'])
main = {json.load(open(f)).get('model') for f in glob.glob(f'{A}/courses/*.json') if not f.endswith('.ext.json')}
for f in sorted(glob.glob(f'{A}/actors/*/*.glb') + glob.glob(f'{A}/levels/*/*.glb')):
    rel = os.path.relpath(f, A)
    if rel in main or os.path.basename(f) == 'terrain.glb' or os.path.getsize(f) > 4e6: continue
    d = rel.split('/')[1]; g = 'oot' if rel.startswith('levels/oot_') or os.path.exists(f'{A}/levels/{d}/terrain.glb') and not game(d) else game(d) or 'sm64'
    try: prims, anims = load(f)
    except Exception as e: continue
    r = measure(prims, PH / 100 if g == 'sm64' else PH)
    if r: r.update(name=rel, game=g, anims=anims, kind='actor' if rel.startswith('actors/') else 'levelpart'); out['props'].append(r)
json.dump(out, open(OUT, 'w'))
print(len(out['levels']), 'levels', len(out['props']), 'props')
