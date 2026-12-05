"""GoldenEye 007 (N64, US) local analysis: textures, models, level geometry and object placement.

    python goldeneye.py <rom .z64/.v64> <work dir> [--sheets]

Reads the user's own ROM and writes everything to <work dir> (decoded textures as contact sheets with --sheets,
which needs Pillow, plus stats JSON). Nothing it writes belongs in this repository: only the numbers quoted in
GOLDENEYE.md do. Offsets are for the US release (game code NGEE); other releases are refused.
Not covered: animations (their bit-packed format is not decoded), exact model hierarchy and levels of detail.
"""
import zlib, sys, json, os, struct
NCH=[4,3,3,3,2,2,1,1,1,1,1,1,1]; A1=[0,1,0,0,0,0,1,0,0,0,0,0,0]
CS=[256,32,256,32,256,16,8,256,16,16,16,16,16]; BPP=[32,16,24,15,16,8,4,8,4,16,16,16,16]
class BR:
    def __init__(s,b,p): s.b=b; s.p=p; s.n=0; s.v=0
    def read(s,n):
        while s.n<n: s.v=(s.v<<8)|s.b[s.p]; s.p+=1; s.n+=8
        s.n-=n; r=(s.v>>s.n)&((1<<n)-1); s.v&=(1<<s.n)-1; return r
def huff(r,count,cs):
    freq=[r.read(8) for _ in range(cs)]+[0]*(2048-cs)
    nodes=[[-1,-1] for _ in range(2048)]
    def scan():
        m1=m2=9999; i1=i2=0
        for i in range(cs):
            f=freq[i]
            if f<m1:
                if m2<m1: m1=f;i1=i
                else: m2=f;i2=i
            elif f<m2: m2=f;i2=i
        return m1,m2,i1,i2
    m1,m2,i1,i2=scan(); root=None
    while not(m1==9999 or m2==9999):
        s=freq[i1]+freq[i2]
        if s==0: s=1
        freq[i1]=freq[i2]=9999
        l1=nodes[i1][0]<0 and nodes[i1][1]<0; l2=nodes[i2][0]<0 and nodes[i2][1]<0
        if l1:
            nodes[i1][0]=i1+10000; root=i1; freq[i1]=s; nodes[i1][1]=i2+10000 if l2 else i2
        elif l2:
            nodes[i2][0]=i2+10000; root=i2; freq[i2]=s; nodes[i2][1]=i1
        else:
            root=0
            while nodes[root][0]>=0 or nodes[root][1]>=0 or freq[root]<9999: root+=1
            freq[root]=s; nodes[root][0]=i1; nodes[root][1]=i2
        m1,m2,i1,i2=scan()
    out=[]
    if root is None: return [0]*count
    for _ in range(count):
        k=root
        while k<10000: k=nodes[k][r.read(1)]
        out.append(k-10000)
    return out
def rle(r,total):
    bt=r.read(3); rl=r.read(3); bs=r.read(4)
    cost=bt+rl+bs+1; fudge=0
    while cost>0: cost-=bs+1; fudge+=1
    out=[]
    while len(out)<total:
        if r.read(1)==0: out.append(r.read(bs))
        else:
            st=len(out)-r.read(bt)-1; run=r.read(rl)+fudge
            if st<0: raise ValueError('rle')
            for i in range(st,st+run): out.append(out[i])
            out.append(r.read(bs))
    return out[:total]
def blur(p,w,h,m,cs):
    for y in range(h):
        for x in range(w):
            i=y*w+x; cur=p[i]+2*cs
            L=p[i-1] if x>0 else 0; A=p[i-w] if y>0 else 0; AL=p[i-w-1] if x>0 and y>0 else 0
            if m==0: q=L
            elif m==1: q=A
            elif m==2: q=AL
            elif m==3: q=L+A-AL
            elif m==4: q=int((A-AL)/2)+L
            elif m==5: q=int((L-AL)/2)+A
            elif m==6: q=int((L+A)/2)
            else: continue
            p[i]=(cur+q)%cs
def e5(v): return (v<<3)|(v>>2)
def px16(v): return (e5(v>>11&31),e5(v>>6&31),e5(v>>1&31),255*(v&1))
def val2rgba(fmt,v):
    if fmt==0: return (v>>24&255,v>>16&255,v>>8&255,v&255)
    if fmt==2: return (v>>16&255,v>>8&255,v&255,255)
    if fmt in(1,9,10): return px16(v)
    if fmt==3: return px16((v<<1)|1)
    if fmt in(4,11,12): return (v>>8,)*3+(v&255,)
    if fmt==5: i=(v>>4)*17; return (i,i,i,(v&15)*17)
    if fmt==6: i=(v>>1&7)*36; return (i,i,i,255*(v&1))
    if fmt==7: return (v,v,v,255)
    if fmt==8: return (v*17,)*3+(255,)
def chan2rgba(fmt,s,n):
    o=[]
    for i in range(n):
        if fmt==0: o.append((s[i],s[n+i],s[2*n+i],s[3*n+i]))
        elif fmt==2: o.append((s[i],s[n+i],s[2*n+i],255))
        elif fmt==1: o.append((e5(s[i]),e5(s[n+i]),e5(s[2*n+i]),255*s[3*n+i]))
        elif fmt==3: o.append((e5(s[i]),e5(s[n+i]),e5(s[2*n+i]),255))
        elif fmt==4: o.append((s[i],)*3+(s[n+i],))
        elif fmt==5: o.append((s[i]*17,)*3+(s[n+i]*17,))
        elif fmt==6: o.append((s[i]*36,)*3+(255*s[3*n+i],))
        elif fmt==7: o.append((s[i],)*3+(255,))
        elif fmt==8: o.append((s[i]*17,)*3+(255,))
        else: raise ValueError('fmt')
    return o
def decode(rom,p):
    b0=rom[p]; u=b0>>7; z=b0>>6&1; lod=b0&63
    nimg=lod if (u and lod) else 1
    r=BR(rom,p+1); imgs=[]
    if z:
        fmt=r.read(8); nc=r.read(8)+1
        if fmt not in(9,10,11,12): raise ValueError('zfmt %d'%fmt)
        pal=[val2rgba(fmt,r.read(16)) for _ in range(nc)]
        for j in range(nimg):
            w=r.read(8); h=r.read(8)
            if w*h>4096 or w*h==0: raise ValueError('zsize')
            q=r.p
            if rom[q]!=0x11 or rom[q+1]!=0x72: raise ValueError('no1172')
            d=zlib.decompressobj(-15); raw=d.decompress(rom[q+2:q+2+20000]); end=q+2+20000-len(d.unused_data)
            if not d.eof: raise ValueError('zeof')
            if fmt in(9,11): idx=list(raw[:w*h])
            else:
                idx=[]; rb=(w+1)//2
                for y in range(h):
                    for x in range(w):
                        c=raw[y*rb+x//2]; idx.append(c>>4 if x%2==0 else c&15)
            imgs.append((w,h,[pal[i] if i<nc else (255,0,255,255) for i in idx]))
            r=BR(rom,end)
        return dict(fmt=fmt,meth='zlib',lod=lod,u=u,ncol=nc,imgs=imgs),[r.p]
    for j in range(nimg):
        fmt=r.read(4); w=r.read(8); h=r.read(8); m=r.read(4)
        if fmt>12 or m>9 or w*h==0 or w*h>0x2000: raise ValueError('hdr %d %d %d %d'%(fmt,w,h,m))
        n=w*h; nc=None
        if m<2:
            if fmt>8: raise ValueError('ci raw')
            if fmt==0: px=[val2rgba(0,(r.read(16)<<16)|r.read(16)) for _ in range(n)]
            elif fmt in(6,8):
                px=[]
                for y in range(h):
                    for x in range(0,w,2):
                        c=r.read(8); px.append(val2rgba(fmt,c>>4))
                        if x+1<w: px.append(val2rgba(fmt,c&15))
            else: px=[val2rgba(fmt,r.read(BPP[fmt])) for _ in range(n)]
        elif m in(5,6,7):
            nc=r.read(11); bpp=BPP[fmt]
            if nc==0: raise ValueError('nc0')
            look=[val2rgba(fmt,r.read(bpp)) for _ in range(nc)]
            if m==5:
                bits=(nc-1).bit_length(); idx=[r.read(bits) for _ in range(n)]
            elif m==6: idx=huff(r,n,nc)
            else: idx=rle(r,n)
            px=[look[i] if i<nc else (255,0,255,255) for i in idx]
        else:
            if fmt>8: raise ValueError('ci chan')
            bm=r.read(3) if m in(8,9) else None
            ch=NCH[fmt]; cs=CS[fmt]
            if m in(2,8): s=huff(r,ch*n,cs)
            elif m==3:
                s=[]
                for c in range(ch): s+=huff(r,n,cs)
            else: s=rle(r,ch*n)
            if bm is not None: blur(s,w,ch*h,bm,cs)
            s=s+[0]*(4*n-len(s))
            if A1[fmt]:
                for i in range(n): s[3*n+i]=r.read(1)
            px=chan2rgba(fmt,s,n)
        imgs.append((w,h,px))
        if r.n==0: r.p+=1
        else: r.n=0; r.v=0
        last=(fmt,m,nc)
    return dict(fmt=imgs and last[0],meth=last[1],lod=lod,u=u,ncol=last[2],imgs=imgs),[r.p-1,r.p]

import hashlib, pickle, collections, colorsys

def load_rom(path):
    b = open(path, 'rb').read()
    if b[:4] == b'\x37\x80\x40\x12':
        z = bytearray(b); z[0::2], z[1::2] = b[1::2], b[0::2]; b = bytes(z)
    if b[0x3b:0x3f] != b'NGEE': raise SystemExit('not the US GoldenEye ROM')
    return b

CODE, DELTA, FILETAB, PROPTAB, TEX0, TEXEND = 0x21990, 0x80020d90, 0x252d0, 0x19498, 0x8f7df0, 0xbe6d08

def inflate(rom, off):
    if rom[off:off+2] != b'\x11\x72': return None, off
    d = zlib.decompressobj(-15); chunk = rom[off+2:off+2+2000000]; data = d.decompress(chunk)
    return data, off + 2 + len(chunk) - len(d.unused_data)

def cstr(code, ptr):
    s = ptr - DELTA; return code[s:code.index(b'\0', s)].decode()

def file_table(code):
    out = []; a = FILETAB
    while True:
        i, p, r = struct.unpack_from('>3I', code, a)
        if p == 0: break
        out.append((cstr(code, p), r)); a += 12
    return out

def prop_names(code):
    out = []; a = PROPTAB
    while True:
        h, n, sc = struct.unpack_from('>III', code, a)
        if n >> 24 != 0x80: break
        out.append(cstr(code, n)); a += 12
    return out

def textures(rom):
    def chain(p, k):
        for _ in range(k):
            if p >= TEXEND: return True
            try: t, c = decode(rom, p)
            except Exception: return False
            p = c[-1]
        return True
    p = TEX0; out = []; bad = []
    while p < TEXEND:
        try:
            t, c = decode(rom, p); out.append((p, c[-1] - p, t)); p = c[-1]
        except Exception as e:
            q = p + 1
            while q < TEXEND and not chain(q, 6): q += 1
            bad.append((p, q - p)); p = q
    return out, bad

DLOPS = {0xe7,0xba,0xbb,0xc0,0xb7,0xb6,0x01,0x04,0xb1,0xbf,0xfc,0xb9,0xfd,0xf5,0xf2,0xf3,0xe6,0xe8,0x03,0x06,0xbc,0xb5,0xfb,0xfa,0xf9,0xf8,0xf0,0xbd,0xbe}
def tri4(w0, w1): return sum(1 for j in range(4) if (w1 >> (j*8)) & 255 or (w0 >> (j*4)) & 15)

def model(d):
    tris = vtx = dls = 0; tex = set(); seen = set()
    for e in range(0, len(d) - 7, 8):
        if d[e:e+8] != b'\xb8\0\0\0\0\0\0\0': continue
        k = e - 8; dls += 1
        while k >= 0 and d[k] in DLOPS and k not in seen:
            seen.add(k); w0, w1 = struct.unpack_from('>II', d, k); op = d[k]
            if op == 0xbf: tris += 1
            elif op == 0xb1: tris += tri4(w0, w1)
            elif op == 0x04: vtx += ((w0 >> 20) & 15) + 1
            elif op == 0xc0: tex.add(w1 & 0xffff)
            k -= 8
    return dict(tris=tris, vtx=vtx, dls=dls, tex=sorted(tex))

SIZES = {1:0x100,2:8,3:0x80,4:0x84,5:0x80,6:0xec,7:0x84,8:0x88,9:0x1c,0xa:0x100,0xb:0x254,0xc:0x80,0xd:0xd8,0xe:0xc,0xf:4,0x10:4,0x11:0x80,0x12:0xc,0x13:0x10,0x14:0xb4,0x15:0x88,0x16:0x10,0x17:0x10,0x18:4,0x19:8,0x1a:8,0x1b:8,0x1c:8,0x1d:8,0x1e:0x10,0x1f:4,0x20:0x10,0x21:0x14,0x22:4,0x23:0x10,0x24:0x80,0x25:0x28,0x26:0x10,0x27:0xb0,0x28:0xb4,0x29:0x80,0x2a:0x80,0x2b:0x80,0x2c:0x14,0x2d:0xe0,0x2e:0x1c,0x2f:0x94}
KIND = {1:'door',3:'prop',4:'key',5:'alarm',6:'camera',7:'ammo clip',8:'weapon',9:'guard',10:'monitor',11:'monitors',12:'monitor rack',13:'autogun',17:'hat',20:'ammo box',21:'armour',36:'gas',39:'vehicle',40:'aircraft',42:'glass',43:'safe',45:'tank',47:'tinted glass'}

def setup(d, names):
    h = struct.unpack_from('>10I', d, 0); p = h[3]
    if not p: return None
    kinds = collections.Counter(); models = collections.Counter()
    while True:
        t = d[p+3]
        if t == 0x30: break
        if t == 0 or t > 0x30: return None
        if t in KIND:
            kinds[KIND[t]] += 1
            if t != 9:
                m = struct.unpack_from('>H', d, p+4)[0]; models[names[m] if m < len(names) else str(m)] += 1
        p += SIZES[t]
    return dict(kinds=dict(kinds), models=dict(models))

def level(rom, off, end):
    tris = rooms = 0; tex = set(); i = off
    while True:
        i = rom.find(b'\x11\x72', i, end)
        if i < 0: break
        try: d, nxt = inflate(rom, i)
        except Exception: i += 2; continue
        i = nxt
        if len(d) % 8 or d[-8:] != b'\xb8\0\0\0\0\0\0\0': continue
        rooms += 1
        for k in range(0, len(d), 8):
            w0, w1 = struct.unpack_from('>II', d, k); op = d[k]
            if op == 0xbf: tris += 1
            elif op == 0xb1: tris += tri4(w0, w1)
            elif op == 0xc0: tex.add(w1 & 0xffff)
    return dict(tris=tris, lists=rooms, tex=sorted(tex))

def med(a):
    a = sorted(a); return a[len(a)//2] if a else 0

def texstat(t):
    w, h, pix = t['imgs'][0]; n = len(pix)
    hs = [colorsys.rgb_to_hsv(c[0]/255, c[1]/255, c[2]/255) for c in pix[::7]]
    lum = [0.3*c[0] + 0.59*c[1] + 0.11*c[2] for c in pix]; m = sum(lum)/n
    return dict(w=w, h=h, fmt=t['fmt'], meth=str(t['meth']), cols=len(set(pix)), sat=sum(x[1] for x in hs)/len(hs),
                val=sum(x[2] for x in hs)/len(hs), sd=(sum((x-m)**2 for x in lum)/n)**.5,
                alpha=sum(1 for c in pix if c[3] < 255)/n,
                grey=all(abs(c[0]-c[1]) < 9 and abs(c[1]-c[2]) < 9 for c in pix[::5]))

def main():
    rom = load_rom(sys.argv[1]); work = sys.argv[2]; os.makedirs(work, exist_ok=True)
    code, _ = inflate(rom, CODE)
    files = file_table(code); names = prop_names(code)
    T, bad = textures(rom); S = [texstat(t) for p, l, t in T]
    for s, (p, l, t) in zip(S, T): s['bytes'] = l
    print('textures', len(T), 'not decoded', len(bad), 'bits per texel', round(8*sum(l for p, l, t in T)/sum(s['w']*s['h'] for s in S), 2))
    print(' sizes', collections.Counter('%dx%d' % (s['w'], s['h']) for s in S).most_common(8))
    print(' formats', collections.Counter(s['fmt'] for s in S).most_common(), ' codecs', collections.Counter(s['meth'] for s in S).most_common())
    M = {}; L = {}; U = {}
    for (nm, off), (_, end) in zip(files, files[1:]):
        if nm[:1] in 'CPG' and nm.endswith('Z'): M[nm] = model(inflate(rom, off)[0])
        elif nm.startswith('bg/'): L[nm] = level(rom, off, end)
        elif nm.startswith('Usetup'):
            r = setup(inflate(rom, off)[0], names)
            if r: U[nm] = r
    def use(ids, label):
        R = [S[i] for i in set(ids) if i < len(S)]; C = [r for r in R if not r['grey']]
        print(' %-6s %4d textures, grey %2d%%, median texels %d, colours %d, saturation %.2f, brightness %.2f, contrast %d' % (label, len(R),
              100*sum(r['grey'] for r in R)/len(R), med([r['w']*r['h'] for r in R]), med([r['cols'] for r in R]), med([r['sat'] for r in C]), med([r['val'] for r in R]), med([r['sd'] for r in R])))
    use([i for v in L.values() for i in v['tex']], 'world')
    for k, lab in (('C', 'people'), ('P', 'props'), ('G', 'guns')):
        use([i for n, v in M.items() if n[0] == k for i in v['tex']], lab)
        tr = sorted(v['tris'] for n, v in M.items() if n[0] == k)
        print('   models', len(tr), 'triangles p10/median/p90/max', tr[len(tr)//10], med(tr), tr[len(tr)*9//10], tr[-1], 'textures median', med([len(v['tex']) for n, v in M.items() if n[0] == k]))
    lv = [v for v in L.values() if v['tris'] > 1000]
    print('levels', len(lv), 'triangles min/median/max', min(v['tris'] for v in lv), med([v['tris'] for v in lv]), max(v['tris'] for v in lv), 'textures median', med([len(v['tex']) for v in lv]))
    tot = collections.Counter(); mods = collections.Counter()
    for nm, r in sorted(U.items()):
        tot.update(r['kinds']); mods.update(r['models']); print(' ', nm, sum(r['kinds'].values()), 'placed,', len(r['models']), 'kinds,', r['kinds'].get('guard', 0), 'guards')
    n = sum(tot.values()); print('placed', n, [(k, v, round(100*v/n)) for k, v in tot.most_common(10)]); print('most placed', mods.most_common(30))
    json.dump(dict(textures=S, models=M, levels=L, setups=U), open(os.path.join(work, 'goldeneye.json'), 'w'))
    if '--sheets' in sys.argv:
        from PIL import Image
        per = 30*18
        for s in range(0, len(T), per):
            im = Image.new('RGBA', (30*66, 18*66), (40, 40, 48, 255))
            for k, (p, l, t) in enumerate(T[s:s+per]):
                w, h, pix = t['imgs'][0]; a = Image.new('RGBA', (w, h)); a.putdata(pix); a = a.transpose(Image.FLIP_TOP_BOTTOM)
                if w > 64 or h > 64: a.thumbnail((64, 64))
                im.paste(a, ((k % 30)*66 + 1, (k//30)*66 + 1))
            im.save(os.path.join(work, 'sheet%d.png' % (s//per)))

if __name__ == '__main__': main()
