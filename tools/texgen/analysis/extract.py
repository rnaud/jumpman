"""Extract every unique texture from the exported GLBs + SM64 PNG dumps, with usage metadata.

usage: extract.py <assets_dir> <out_dir>
Writes out_dir/tex/<game>/<sha>.png and out_dir/index.json
"""
import sys, os, json, struct, hashlib, io, re
import numpy as np
from PIL import Image

assets, out = sys.argv[1], sys.argv[2]
os.makedirs(out, exist_ok=True)
index = {}  # sha -> record

WRAP = {10497: 'repeat', 33648: 'mirror', 33071: 'clamp', None: 'repeat'}
FILT = {9728: 'nearest', 9729: 'linear', 9984: 'nearest', 9985: 'linear', 9986: 'nearest', 9987: 'linear', None: 'default'}


def game_of(rel):
    top = rel.split('/')
    if top[0] == 'levels':
        n = top[1]
        if n.startswith('bk_'): return 'bk'
        if n.startswith('mk64_'): return 'mk64'
        if n.startswith('oot_'): return 'oot'
        return None  # decide later (sm64 vs oot scene)
    return None


SM64_LEVELS = set('bbh bitdw bitfs bits bob bowser_1 bowser_2 bowser_3 castle_courtyard castle_grounds castle_inside ccm cotmc ddd ending hmc intro jrb lll menu pss rr sa sl ssl thi totwc ttc ttm vcutm wdw wf wmotr'.split())


def add(img_bytes, game, src, meta):
    try:
        im = Image.open(io.BytesIO(img_bytes)); im.load()
    except Exception as e:
        return None
    im = im.convert('RGBA')
    sha = hashlib.sha1(im.tobytes() + repr(im.size).encode()).hexdigest()[:16]
    r = index.get(sha)
    if r is None:
        d = os.path.join(out, 'tex', game); os.makedirs(d, exist_ok=True)
        im.save(os.path.join(d, sha + '.png'))
        r = index[sha] = dict(sha=sha, game=game, w=im.size[0], h=im.size[1], srcs=[], uses=[], fmt=None)
    if len(r['srcs']) < 4 and src not in r['srcs']: r['srcs'].append(src)
    if meta: r['uses'].append(meta)
    return r


def read_glb(path):
    with open(path, 'rb') as f:
        data = f.read()
    if data[:4] != b'glTF': return None, None
    off = 12; js = None; bin_ = None
    while off < len(data):
        ln, typ = struct.unpack_from('<I4s', data, off); off += 8
        chunk = data[off:off + ln]; off += ln
        if typ == b'JSON': js = json.loads(chunk)
        elif typ.startswith(b'BIN'): bin_ = chunk
    return js, bin_


CT = {5120: 'b', 5121: 'B', 5122: 'h', 5123: 'H', 5125: 'I', 5126: 'f'}
NC = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}


def accessor(js, bin_, i):
    a = js['accessors'][i]
    if 'bufferView' not in a: return None
    bv = js['bufferViews'][a['bufferView']]
    n = NC[a['type']]; dt = np.dtype('<' + CT[a['componentType']])
    start = bv.get('byteOffset', 0) + a.get('byteOffset', 0)
    stride = bv.get('byteStride') or dt.itemsize * n
    if stride == dt.itemsize * n:
        arr = np.frombuffer(bin_, dt, a['count'] * n, start).reshape(-1, n)
    else:
        arr = np.stack([np.frombuffer(bin_, dt, n, start + k * stride) for k in range(a['count'])])
    arr = arr.astype(np.float64)
    if a.get('normalized'):
        arr /= np.iinfo(dt).max
    return arr


nglb = 0
for root, _, files in os.walk(assets):
    for fn in files:
        p = os.path.join(root, fn); rel = os.path.relpath(p, assets)
        if fn.endswith('.png') and rel.startswith('extracted/'):
            m = re.search(r'\.(rgba16|rgba32|ia16|ia8|ia4|ia1|i8|i4|ci8|ci4)\.png$', fn)
            r = add(open(p, 'rb').read(), 'sm64', rel, None)
            if r and m: r['fmt'] = m.group(1)
        elif fn.endswith('.glb'):
            parts = rel.split('/')
            g = game_of(rel)
            if g is None:
                name = parts[1] if len(parts) > 1 else ''
                if parts[0] == 'levels':
                    g = 'sm64' if name in SM64_LEVELS else 'oot'
                elif parts[0].startswith('oot') or (len(parts)>1 and parts[1].startswith('oot_')): g = 'oot'
                elif 'bk' in rel.lower() or 'banjo' in rel.lower(): g = 'bk'
                elif 'mk64' in rel or 'kart' in rel: g = 'mk64'
                else: g = 'sm64'
            try:
                js, bin_ = read_glb(p)
            except Exception as e:
                continue
            if not js or 'images' not in js: continue
            nglb += 1
            # image index -> record
            recs = {}
            for ii, im in enumerate(js['images']):
                if 'bufferView' in im:
                    bv = js['bufferViews'][im['bufferView']]
                    b = bin_[bv.get('byteOffset', 0): bv.get('byteOffset', 0) + bv['byteLength']]
                    recs[ii] = (b, im.get('name'))
            # per-primitive usage
            usage = {}  # (image, sampler tuple, mat flags) -> uv stats
            for mesh in js.get('meshes', []):
                for prim in mesh['primitives']:
                    mi = prim.get('material')
                    if mi is None: continue
                    mat = js['materials'][mi]
                    pbr = mat.get('pbrMetallicRoughness', {})
                    bt = pbr.get('baseColorTexture')
                    if not bt: continue
                    tex = js['textures'][bt['index']]
                    ii = tex.get('source')
                    if ii not in recs: continue
                    s = js['samplers'][tex['sampler']] if 'sampler' in tex and 'samplers' in js else {}
                    at = prim['attributes']
                    key = (ii, mi)
                    u = usage.setdefault(key, dict(ws=WRAP.get(s.get('wrapS')), wt=WRAP.get(s.get('wrapT')),
                                                   mag=FILT.get(s.get('magFilter')), alpha=mat.get('alphaMode', 'OPAQUE'),
                                                   vcol='COLOR_0' in at, base=pbr.get('baseColorFactor'),
                                                   uspan=0.0, vspan=0.0, tris=0, area=0.0, uvarea=0.0, vc=[]))
                    try:
                        uv = accessor(js, bin_, at['TEXCOORD_0']) if 'TEXCOORD_0' in at else None
                        pos = accessor(js, bin_, at['POSITION'])
                        idx = accessor(js, bin_, prim['indices']).astype(int).ravel() if 'indices' in prim else np.arange(len(pos))
                        if uv is not None and len(idx) >= 3:
                            t = idx[:len(idx) // 3 * 3].reshape(-1, 3)
                            tu = uv[t]  # n,3,2
                            # per-triangle uv span (how many repeats a single polygon covers)
                            span = tu.max(1) - tu.min(1)
                            u['uspan'] = max(u['uspan'], float(np.percentile(span[:, 0], 90)))
                            u['vspan'] = max(u['vspan'], float(np.percentile(span[:, 1], 90)))
                            tp = pos[t]
                            a3 = 0.5 * np.linalg.norm(np.cross(tp[:, 1] - tp[:, 0], tp[:, 2] - tp[:, 0]), axis=1)
                            e1, e2 = tu[:, 1] - tu[:, 0], tu[:, 2] - tu[:, 0]
                            a2 = 0.5 * np.abs(e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0])
                            u['tris'] += len(t); u['area'] += float(a3.sum()); u['uvarea'] += float(a2.sum())
                        if 'COLOR_0' in at:
                            c = accessor(js, bin_, at['COLOR_0'])
                            if c is not None and len(c):
                                u['vc'].append((c[:, :3].mean(0).tolist(), c[:, :3].std(0).mean().item(), len(c)))
                    except Exception as e:
                        pass
            for (ii, mi), u in usage.items():
                b, nm = recs[ii]
                if u['vc']:
                    n = sum(x[2] for x in u['vc'])
                    u['vcmean'] = [round(sum(x[0][k] * x[2] for x in u['vc']) / n, 3) for k in range(3)]
                    u['vcstd'] = round(sum(x[1] * x[2] for x in u['vc']) / n, 3)
                del u['vc']
                for k in ('uspan', 'vspan', 'area', 'uvarea'): u[k] = round(u[k], 3)
                u['model'] = rel
                add(b, g, rel + ('#' + nm if nm else ''), u)
            used = {k[0] for k in usage}
            for ii, (b, nm) in recs.items():
                if ii not in used: add(b, g, rel, None)

json.dump(list(index.values()), open(os.path.join(out, 'index.json'), 'w'))
from collections import Counter
print('glbs with images', nglb, 'unique textures', len(index), Counter(r['game'] for r in index.values()))
