"""GoldenEye 007 (N64, US) models rebuilt from the user's own ROM: joint tree, rest pose, textured triangles.

    python goldeneye_models.py <rom> <work dir> [name ...]     # OBJ + PNG textures per model, and a preview sheet

Writes only to <work dir>, which must stay outside this repository. Needs Pillow. See GOLDENEYE.md.
"""
import sys, os, struct, math, json, collections
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import goldeneye as G

def header(code, name):
    s = code.find(b'\0' + name.encode() + b'\0') + 1
    i = code.find(struct.pack('>I', s + G.DELTA))
    while i >= 0:
        h = struct.unpack_from('>I', code, i - 4)[0]
        if h >> 24 == 0x80:
            o = h - G.DELTA
            nsw, nmtx, rad, nrec, ntex = struct.unpack_from('>hhfhh', code, o + 12)
            if 0 <= nsw < 64 and 0 <= ntex < 200:
                sk = struct.unpack_from('>I', code, o + 4)[0]; joints = []
                if sk >> 24 == 0x80:
                    nj, _, jp = struct.unpack_from('>hhI', code, sk - G.DELTA)
                    if jp >> 24 == 0x80 and 0 < nj < 64: joints = [struct.unpack_from('>HHH', code, jp - G.DELTA + 6*k) for k in range(nj)]
                return dict(nsw=nsw, nmtx=nmtx, radius=rad, ntex=ntex, skel=joints)
        i = code.find(struct.pack('>I', s + G.DELTA), i + 4)
    return None

ANIMLIST, ANIMTAB, ANIMDATA, NANIM = 0x8fdc, 0x28e980, 0x124ac0, 183

def bits(buf, pos, n):
    v = 0
    for k in range(n):
        b = pos + k; v = (v << 1) | ((buf[b >> 3] >> (7 - (b & 7))) & 1)
    return v

def anims(rom, code):
    out = []
    for k, off in enumerate(struct.unpack_from('>%dI' % NANIM, code, ANIMLIST)):
        if off == 1: out.append(None); continue
        a = ANIMTAB + off; addr, frames, width, flags, desc, rootbits, framebits, stream = struct.unpack_from('>IHBBIHHI', rom, a)
        out.append(dict(id=k, addr=ANIMDATA + addr, frames=frames, width=width, flags=flags, desc=ANIMTAB + desc, rootbits=rootbits, framebits=framebits, stream=ANIMTAB + stream))
    return out

def pose(rom, an, f, skel):
    """Joint rotations (radians, x y z) for frame f, indexed like the skeleton, and the root motion values."""
    base = an['addr']*8 + f*an['framebits']; w = an['width']; rots = []
    for typ, ma, mb in skel:
        r = [(bits(rom, base + (ma + c)*w, w) << (16 - w))*math.tau/65536 for c in range(3)] if (ma + 3)*w <= an['framebits'] else [0, 0, 0]
        rots.append(r)
    root = []
    for c in range(4):
        bo, bc, _, vo = struct.unpack_from('>HBBH', rom, an['desc'] + 6*c); v = bits(rom, an['stream']*8 + f*an['rootbits'] + bo, bc) if bc else 0
        if bc and bc < 16 and v >> (bc - 1): v -= 1 << bc
        root.append((v + vo) & 0xffff)
    return rots, root

def mmul(a, b):
    return [[sum(a[i][k]*b[k][j] for k in range(3)) for j in range(3)] + [sum(a[i][k]*b[k][3] for k in range(3)) + a[i][3]] for i in range(3)]

def mrot(o, r):
    cx, sx, cy, sy, cz, sz = math.cos(r[0]), math.sin(r[0]), math.cos(r[1]), math.sin(r[1]), math.cos(r[2]), math.sin(r[2])
    return [[cy*cz, sx*sy*cz - cx*sz, cx*sy*cz + sx*sz, o[0]], [cy*sz, sx*sy*sz + cx*cz, cx*sy*sz - sx*cz, o[1]], [-sy, sx*cy, cx*cy, o[2]]]

def mapply(m, p): return tuple(m[i][0]*p[0] + m[i][1]*p[1] + m[i][2]*p[2] + m[i][3] for i in range(3))
IDENT = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]]

def parse(d, hdr, lod=True, rots=None):
    """Returns dict(joints=[(id, parent, x, y, z)], tris=[(tex, [(pos, uv, rgba) x3], joint)])."""
    root = hdr['nsw']*4 + hdr['ntex']*12
    joints = []; tris = []; mpos = {}
    def dl(start, vbase, cur, jid):
        buf = [None]*16; tex = None; p = start; lit = False; n = 0
        while p + 8 <= len(d) and n < 4000:
            n += 1; w0, w1 = struct.unpack_from('>II', d, p); op = w0 >> 24; p += 8
            if op == 0xb8: break
            if op == 0x01:
                k = (w1 & 0xffffff)//0x40
                if k in mpos: cur, jid = mpos[k]
            elif op == 0xc0: tex = w1 & 0xffff
            elif op == 0xb7 and w1 & 0x20000: lit = True
            elif op == 0xb6 and w1 & 0x20000: lit = False
            elif op == 0x04:
                cnt = ((w0 >> 20) & 15) + 1; v0 = (w0 >> 16) & 15; a = (w1 & 0xffffff) if w1 >> 24 == 5 else vbase + (w1 & 0xffffff)
                for i in range(cnt):
                    if a + 16 > len(d) or v0 + i > 15: break
                    x, y, z, _, s, t, r, g, b, al = struct.unpack_from('>hhhhhhBBBB', d, a); a += 16
                    buf[v0+i] = (mapply(cur, (x, y, z)), (s/32, t/32), (r, g, b, al), lit, jid)
            elif op in (0xb1, 0xbf):
                if op == 0xbf: idx = [((w1 >> 16 & 255)//10, (w1 >> 8 & 255)//10, (w1 & 255)//10)]
                else: idx = [((w1 >> (j*8)) & 15, (w1 >> (j*8+4)) & 15, (w0 >> (j*4)) & 15) for j in range(4)]
                for a, b, c in idx:
                    if a == b == c: continue
                    if a < 16 and b < 16 and c < 16 and buf[a] and buf[b] and buf[c]: tris.append((tex, (buf[a], buf[b], buf[c])))
    def walk(a, pos, jid, depth):
        seen = 0
        while a and a + 24 <= len(d) and seen < 200:
            seen += 1
            op, data, par, nxt, prev, child = struct.unpack_from('>H2xIIIII', d, a); da = data & 0xffffff; op &= 0xff
            cpos, cj = pos, jid; skip = False
            if op == 2 and data:
                x, y, z = struct.unpack_from('>fff', d, da); jn, m0, m1, m2 = struct.unpack_from('>Hhhh', d, da + 12)
                rr = rots[jn] if rots and jn < len(rots) else (0, 0, 0)
                cpos = mmul(pos, mrot((x, y, z), rr)); cj = len(joints)
                half = mmul(pos, mrot((x, y, z), [((v + math.pi) % math.tau - math.pi)/2 for v in rr]))
                if m1 >= 0: mpos[m1] = (half, cj)
                if m2 >= 0: mpos[m2] = (cpos, cj)
                joints.append((jn, jid, (cpos[0][3], cpos[1][3], cpos[2][3]), (x, y, z)))
                if m0 >= 0: mpos[m0] = (cpos, cj)
            elif op == 21 and data:
                x, y, z = struct.unpack_from('>fff', d, da); cpos = mmul(pos, mrot((x, y, z), (0, 0, 0)))
            elif op == 8 and data and lod:
                mn, mx = struct.unpack_from('>ff', d, da); skip = mn > 0
            elif op == 24 and data:
                pri, sec, vt = struct.unpack_from('>III', d, da)
                for l in (pri, sec):
                    if l: dl(l & 0xffffff, vt & 0xffffff, cpos, cj)
            elif op == 4 and data:
                pri, sec, base, vt = struct.unpack_from('>IIII', d, da)
                for l in (pri, sec):
                    if l: dl(l & 0xffffff, vt & 0xffffff, cpos, cj)
            elif op == 22 and data:
                nv, vt, pri = struct.unpack_from('>iII', d, da)
                if pri: dl(pri & 0xffffff, vt & 0xffffff, cpos, cj)
            if child and not skip and depth < 40: walk(child & 0xffffff, cpos, cj, depth + 1)
            a = nxt & 0xffffff
    walk(root, IDENT, -1, 0)
    return dict(joints=joints, tris=tris)

def render(model, T, size=160, yaw=0.6, pitch=0.25):
    from PIL import Image
    im = Image.new('RGBA', (size, size), (58, 60, 70, 255)); px = im.load()
    tris = model['tris']
    if not tris: return im
    cy, sy, cp, sp = math.cos(yaw), math.sin(yaw), math.cos(pitch), math.sin(pitch)
    def tf(p):
        x = p[0]*cy + p[2]*sy; z = -p[0]*sy + p[2]*cy; y = p[1]*cp - z*sp; z = p[1]*sp + z*cp
        return x, y, z
    P = [[tf(v[0]) for v in t[1]] for t in tris]
    xs = [p[0] for t in P for p in t]; ys = [p[1] for t in P for p in t]
    sc = (size - 12)/max(max(xs) - min(xs), max(ys) - min(ys), 1e-6); ox = (max(xs) + min(xs))/2; oy = (max(ys) + min(ys))/2
    zb = [[-1e18]*size for _ in range(size)]; texc = {}
    for (tex, vs), pp in zip(tris, P):
        if tex is not None and tex < len(T) and tex not in texc: texc[tex] = T[tex][2]['imgs'][0]
        S = [((p[0]-ox)*sc + size/2, size/2 - (p[1]-oy)*sc, p[2]) for p in pp]
        (x0, y0, z0), (x1, y1, z1), (x2, y2, z2) = S
        area = (x1-x0)*(y2-y0) - (x2-x0)*(y1-y0)
        if abs(area) < 1e-9: continue
        ux, uy, uz = pp[1][0]-pp[0][0], pp[1][1]-pp[0][1], pp[1][2]-pp[0][2]; vx, vy, vz = pp[2][0]-pp[0][0], pp[2][1]-pp[0][1], pp[2][2]-pp[0][2]
        nx, ny, nz = uy*vz-uz*vy, uz*vx-ux*vz, ux*vy-uy*vx; nl = math.sqrt(nx*nx+ny*ny+nz*nz) or 1
        shade = 0.55 + 0.45*abs(nz/nl*0.8 + ny/nl*0.5 + nx/nl*0.2)
        timg = texc.get(tex)
        for y in range(max(0, int(min(y0, y1, y2))), min(size-1, int(max(y0, y1, y2))) + 1):
            for x in range(max(0, int(min(x0, x1, x2))), min(size-1, int(max(x0, x1, x2))) + 1):
                fx, fy = x + .5, y + .5
                b1 = ((fx-x0)*(y2-y0) - (x2-x0)*(fy-y0))/area; b2 = ((x1-x0)*(fy-y0) - (fx-x0)*(y1-y0))/area; b0 = 1-b1-b2
                if b0 < 0 or b1 < 0 or b2 < 0: continue
                z = b0*z0 + b1*z1 + b2*z2
                if z <= zb[y][x]: continue
                col = [b0*vs[0][2][k] + b1*vs[1][2][k] + b2*vs[2][2][k] for k in range(4)]
                if vs[0][3]: col = [255*shade]*3 + [255]
                if timg:
                    w, h, pix = timg; u = b0*vs[0][1][0] + b1*vs[1][1][0] + b2*vs[2][1][0]; v = b0*vs[0][1][1] + b1*vs[1][1][1] + b2*vs[2][1][1]
                    tr, tg, tb, ta = pix[(int(v) % h)*w + (int(u) % w)]
                    if ta < 128: continue
                    col = [col[0]*tr/255, col[1]*tg/255, col[2]*tb/255]
                zb[y][x] = z; px[x, y] = (int(col[0]), int(col[1]), int(col[2]), 255)
    return im

def export(name, model, T, out):
    from PIL import Image
    os.makedirs(out, exist_ok=True); used = sorted({t for t, _ in model['tris'] if t is not None and t < len(T)})
    for t in used:
        w, h, pix = T[t][2]['imgs'][0]; a = Image.new('RGBA', (w, h)); a.putdata(pix); a.save(os.path.join(out, 'tex%04d.png' % t))
    with open(os.path.join(out, name + '.mtl'), 'w') as f:
        for t in used: f.write('newmtl t%d\nmap_Kd tex%04d.png\n' % (t, t))
    with open(os.path.join(out, name + '.obj'), 'w') as f:
        f.write('mtllib %s.mtl\n' % name); n = 1; last = -1
        for tex, vs in model['tris']:
            sz = T[tex][2]['imgs'][0][:2] if tex is not None and tex < len(T) else (32, 32)
            for p, uv, c, _, _ in vs:
                f.write('v %g %g %g %g %g %g\nvt %g %g\n' % (p[0], p[1], p[2], c[0]/255, c[1]/255, c[2]/255, uv[0]/sz[0], 1 - uv[1]/sz[1]))
            if tex != last and tex is not None: f.write('usemtl t%d\n' % tex); last = tex
            f.write('f %d/%d %d/%d %d/%d\n' % (n, n, n+1, n+1, n+2, n+2)); n += 3

def load(rom_path):
    rom = G.load_rom(rom_path); code, _ = G.inflate(rom, G.CODE); files = G.file_table(code); T, _ = G.textures(rom)
    return rom, code, dict(files), T

def main():
    from PIL import Image, ImageDraw
    rom, code, files, T = load(sys.argv[1]); work = sys.argv[2]; os.makedirs(work, exist_ok=True)
    names = sys.argv[3:] or [n for n in files if n[:1] in 'CPG' and n.endswith('Z')]
    cell = 160; cols = 10; stats = {}; ims = []; A = anims(rom, code)
    for nm in names:
        hdr = header(code, nm)
        if not hdr: print('no header', nm); continue
        d, _ = G.inflate(rom, files[nm]); rots = None
        if len(hdr['skel']) == 16 and nm[0] == 'C': rots = pose(rom, A[0], 0, hdr['skel'])[0]
        m = parse(d, hdr, rots=rots)
        P = [v[0] for t in m['tris'] for v in t[1]]
        if not P: print('empty', nm); continue
        ext = [max(p[k] for p in P) - min(p[k] for p in P) for k in range(3)]
        stats[nm] = dict(tris=len(m['tris']), joints=len(m['joints']), size=ext, textures=len({t for t, _ in m['tris']}),
                         joint_list=m['joints'], untextured=sum(1 for t, _ in m['tris'] if t is None))
        if len(sys.argv) > 3: export(nm, m, T, os.path.join(work, nm))
        ims.append((nm, render(m, T, cell, yaw=0.6, pitch=0.25 if nm[0] != 'C' else 0.05)))
    json.dump(stats, open(os.path.join(work, 'models.json'), 'w'))
    for s in range(0, len(ims), cols*6):
        part = ims[s:s+cols*6]; sheet = Image.new('RGBA', (cols*cell, ((len(part)+cols-1)//cols)*(cell+12)), (30, 30, 36, 255)); dr = ImageDraw.Draw(sheet)
        for k, (nm, im) in enumerate(part):
            sheet.paste(im, ((k % cols)*cell, (k//cols)*(cell+12))); dr.text(((k % cols)*cell+2, (k//cols)*(cell+12)+cell), nm[:24], fill=(200, 200, 200, 255))
        sheet.save(os.path.join(work, 'models%d.png' % (s//(cols*6))))
    print(len(stats), 'models')

if __name__ == '__main__': main()
