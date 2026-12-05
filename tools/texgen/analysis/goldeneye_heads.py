#!/usr/bin/env python3
"""GoldenEye heads, measured: how a realistic N64 face is built and painted.

  python goldeneye_heads.py <rom> <work dir>

Reads the head models from a local ROM (see goldeneye.py for the formats), draws each one straight from the front
at 64 x 80 with its own textures, and prints numbers only: triangles, size, how the textures are shared between
face, sides and back, how big they are, where the dark bands of brow, eyes, nostrils and mouth sit as fractions of
the head, and the tones of skin, shadow and hair. Reference pictures go to the work directory, which must stay
outside the repository: nothing from the game is stored here.
"""
import sys, os, json, math, statistics
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import goldeneye as G
import goldeneye_models as M

W, H = 64, 80

def tex_at(T, t, u, v):
    w, h, pix = T[t][2]['imgs'][0]
    return pix[(int(math.floor(v)) % h)*w + (int(math.floor(u)) % w)]

def front(model, T):
    """Orthographic view from +z, the head's box filling the picture. Returns (rgb rows or None, which texture per pixel)."""
    P = [v[0] for t in model['tris'] for v in t[1]]
    lo = [min(p[k] for p in P) for k in range(3)]; hi = [max(p[k] for p in P) for k in range(3)]
    sx = (W - 1)/(hi[0] - lo[0]); sy = (H - 1)/(hi[1] - lo[1])
    img = [[None]*W for _ in range(H)]; zb = [[-1e9]*W for _ in range(H)]; who = [[None]*W for _ in range(H)]
    for tex, vs in model['tris']:
        if tex is None or tex >= len(T): continue
        a = [((v[0][0] - lo[0])*sx, (hi[1] - v[0][1])*sy, v[0][2], v[1][0], v[1][1], v[2]) for v in vs]
        d = (a[1][0]-a[0][0])*(a[2][1]-a[0][1]) - (a[2][0]-a[0][0])*(a[1][1]-a[0][1])
        if abs(d) < 1e-9: continue
        for y in range(max(0, int(min(q[1] for q in a))), min(H, int(max(q[1] for q in a)) + 2)):
            for x in range(max(0, int(min(q[0] for q in a))), min(W, int(max(q[0] for q in a)) + 2)):
                w1 = ((x-a[0][0])*(a[2][1]-a[0][1]) - (a[2][0]-a[0][0])*(y-a[0][1]))/d
                w2 = ((a[1][0]-a[0][0])*(y-a[0][1]) - (x-a[0][0])*(a[1][1]-a[0][1]))/d; w0 = 1 - w1 - w2
                if w0 < -0.01 or w1 < -0.01 or w2 < -0.01: continue
                z = w0*a[0][2] + w1*a[1][2] + w2*a[2][2]
                if z <= zb[y][x]: continue
                r, g, b, al = tex_at(T, tex, w0*a[0][3] + w1*a[1][3] + w2*a[2][3], w0*a[0][4] + w1*a[1][4] + w2*a[2][4])
                c = [w0*a[0][5][k] + w1*a[1][5][k] + w2*a[2][5][k] for k in range(3)]
                zb[y][x] = z; img[y][x] = (r*c[0]/255, g*c[1]/255, b*c[2]/255); who[y][x] = tex
    return img, who, [hi[k] - lo[k] for k in range(3)]

def lum(c): return 0.299*c[0] + 0.587*c[1] + 0.114*c[2]

def main():
    rom, code, files, T = M.load(sys.argv[1]); work = sys.argv[2]; os.makedirs(work, exist_ok=True)
    names = [n for n in files if n.startswith('Chead') and n.endswith('Z')]
    rows = []; acc = [[[0.0, 0.0, 0.0, 0] for _ in range(W)] for _ in range(H)]; views = []
    for nm in names:
        hdr = M.header(code, nm)
        if not hdr: continue
        m = M.parse(G.inflate(rom, files[nm])[0], hdr)
        if not m['tris']: continue
        img, who, size = front(m, T)
        used = sorted({t for t, _ in m['tris'] if t is not None and t < len(T)})
        # area of each texture by the way its triangles face
        face = {}
        for tex, vs in m['tris']:
            p = [v[0] for v in vs]; e1 = [p[1][k]-p[0][k] for k in range(3)]; e2 = [p[2][k]-p[0][k] for k in range(3)]
            n = [e1[1]*e2[2]-e1[2]*e2[1], e1[2]*e2[0]-e1[0]*e2[2], e1[0]*e2[1]-e1[1]*e2[0]]; ar = math.sqrt(sum(x*x for x in n))/2
            if ar < 1e-9: continue
            n = [x/(2*ar) for x in n]; side = 'front' if abs(n[2]) > max(abs(n[0]), abs(n[1])) and n[2]*1 != 0 else 'side' if abs(n[0]) > abs(n[1]) else 'top'
            if side == 'front': side = 'front' if n[2] > 0 else 'back'
            face.setdefault(tex, {}).setdefault(side, 0.0); face[tex][side] += ar
        seen = {}
        for y in range(H):
            for x in range(W):
                if who[y][x] is not None: seen[who[y][x]] = seen.get(who[y][x], 0) + 1
        main_tex = max(seen, key=seen.get) if seen else None
        cover = seen.get(main_tex, 0)/max(1, sum(seen.values()))
        sizes = [T[t][2]['imgs'][0][:2] for t in used]; cols = [len(set(T[t][2]['imgs'][0][2])) for t in used]
        rows.append(dict(name=nm, tris=len(m['tris']), size=size, textures=len(used), tex_sizes=sizes, colours=cols, face_tex=main_tex,
                         face_tex_size=T[main_tex][2]['imgs'][0][:2] if main_tex is not None else None, face_cover=cover, n_front_textures=len(seen)))
        # heads drawn with their dark glasses or a mask say nothing about eyes: they are counted above and left out of the face averages
        band = [lum(img[y][x]) for y in range(int(H*0.42), int(H*0.56)) for x in range(W//4, W*3//4) if img[y][x]]
        if sum(1 for v in band if v < 30) > len(band)*0.3 or 'balaclava' in nm or 'bike' in nm: rows[-1]['covered'] = True; continue
        for y in range(H):
            for x in range(W):
                if img[y][x]:
                    a = acc[y][x]; a[0] += img[y][x][0]; a[1] += img[y][x][1]; a[2] += img[y][x][2]; a[3] += 1
        views.append((nm, img))
    n = len(rows)
    nv = len(views)
    mean = [[(a[0]/a[3], a[1]/a[3], a[2]/a[3]) if a[3] >= nv*0.6 else None for a in r] for r in acc]
    # profiles down the middle third (brow, eyes, nose, mouth are dark bands) and across the eye row
    def band(y, x0, x1): v = [lum(mean[y][x]) for x in range(x0, x1) if mean[y][x]]; return sum(v)/len(v) if v else None
    mid = [band(y, W*3//8, W*5//8) for y in range(H)]; eyes = [band(y, W//6, W*5//6) for y in range(H)]
    prof = [(y/(H-1), mid[y], eyes[y]) for y in range(H)]
    skin = [mean[y][x] for y in range(int(H*0.55), int(H*0.7)) for x in list(range(int(W*0.2), int(W*0.32))) + list(range(int(W*0.68), int(W*0.8))) if mean[y][x]]
    top = [mean[y][x] for y in range(int(H*0.04), int(H*0.14)) for x in range(int(W*0.35), int(W*0.65)) if mean[y][x]]
    avg = lambda cs: [round(sum(c[k] for c in cs)/len(cs)) for k in range(3)] if cs else None
    # per head: contrast of the face itself, and the darkest row in the eye and mouth zones
    per = []
    for nm, img in views:
        L = [[lum(c) if c else None for c in r] for r in img]
        rowm = lambda y, x0, x1: (lambda v: sum(v)/len(v) if v else 255)([L[y][x] for x in range(x0, x1) if L[y][x] is not None])
        ey = min(range(int(H*0.3), int(H*0.6)), key=lambda y: rowm(y, W//6, W*5//6)); mo = min(range(int(H*0.68), int(H*0.92)), key=lambda y: rowm(y, W*3//8, W*5//8))
        facepix = [L[y][x] for y in range(int(H*0.3), int(H*0.9)) for x in range(int(W*0.2), int(W*0.8)) if L[y][x] is not None]
        # eye row: where along the row the two darkest runs are (eye centres) as fractions of the width
        row = [rowm(y, 0, 1) for y in [ey]]; xs = [(L[ey][x] if L[ey][x] is not None else 255) for x in range(W)]
        lx = min(range(W//8, W//2 - 2), key=lambda x: xs[x] + xs[x+1]); rx = min(range(W//2 + 2, W*7//8), key=lambda x: xs[x] + xs[x-1])
        per.append(dict(name=nm, eye_row=ey/(H-1), mouth_row=mo/(H-1), eye_l=lx/(W-1), eye_r=rx/(W-1), face_mean=sum(facepix)/len(facepix), face_sd=statistics.pstdev(facepix)))
    med = lambda k, src=per: round(statistics.median(r[k] for r in src), 3)
    across = lambda y0, y1: [round((lambda v: sum(v)/len(v) if v else 0)([lum(mean[y][x]) for y in range(int(H*y0), int(H*y1)) if mean[y][x]]), 1) for x in range(0, W, 4)]
    out = dict(heads=n, bare_faces=nv, across_forehead=across(0.28, 0.38), across_eyes=across(0.45, 0.52), across_cheeks=across(0.58, 0.66), across_mouth=across(0.76, 0.82),
               mean_rgb_rows=[avg([c for c in mean[y][W//3:W*2//3] if c]) for y in range(0, H, 4)], tris=dict(min=min(r['tris'] for r in rows), median=statistics.median(r['tris'] for r in rows), max=max(r['tris'] for r in rows)),
               size_median=[round(statistics.median(r['size'][k] for r in rows), 1) for k in range(3)],
               textures_per_head=dict(min=min(r['textures'] for r in rows), median=statistics.median(r['textures'] for r in rows), max=max(r['textures'] for r in rows)),
               tex_sizes=sorted({tuple(s) for r in rows for s in r['tex_sizes']}), colours_median=statistics.median(c for r in rows for c in r['colours']),
               face_tex_sizes=sorted({tuple(r['face_tex_size']) for r in rows}), face_cover_median=round(statistics.median(r['face_cover'] for r in rows), 3),
               textures_seen_from_front=statistics.median(r['n_front_textures'] for r in rows),
               eye_row=med('eye_row'), mouth_row=med('mouth_row'), eye_left=med('eye_l'), eye_right=med('eye_r'), face_lum_mean=med('face_mean'), face_lum_sd=med('face_sd'),
               skin_rgb=avg(skin), top_rgb=avg(top), profile=[(round(a, 3), b and round(b, 1), c and round(c, 1)) for a, b, c in prof], rows=rows, per=per)
    json.dump(out, open(os.path.join(work, 'heads.json'), 'w'))
    for k in ['heads', 'tris', 'size_median', 'textures_per_head', 'tex_sizes', 'colours_median', 'face_tex_sizes', 'face_cover_median', 'textures_seen_from_front', 'eye_row', 'mouth_row', 'eye_left', 'eye_right', 'face_lum_mean', 'face_lum_sd', 'skin_rgb', 'top_rgb', 'bare_faces', 'across_forehead', 'across_eyes', 'across_cheeks', 'across_mouth', 'mean_rgb_rows']: print(k, out[k])
    print('profile down the face (height fraction from the top, middle third, eye band):')
    for a, b, c in out['profile'][::2]: print('  %.2f  %s  %s' % (a, b, c))
    try:
        from PIL import Image
        sh = Image.new('RGB', ((W + 2)*10, (H + 2)*((len(views) + 10)//10 + 1)), (30, 30, 36))
        for i, (nm, img) in enumerate(views + [('mean', mean)]):
            im = Image.new('RGB', (W, H), (30, 30, 36)); im.putdata([tuple(int(v) for v in c) if c else (30, 30, 36) for r in img for c in r]); sh.paste(im, ((i % 10)*(W + 2), (i//10)*(H + 2)))
        sh.resize((sh.width*2, sh.height*2), Image.NEAREST).save(os.path.join(work, 'heads.png'))
    except ImportError: pass

if __name__ == '__main__': main()
