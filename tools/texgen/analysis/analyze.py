"""Per-texture statistics for the corpus. usage: analyze.py <corpus_dir>"""
import sys, os, json, colorsys
import numpy as np
from PIL import Image

C = sys.argv[1]
ix = json.load(open(C + '/index.json'))
FIVE = set(int(round(v * 255 / 31)) for v in range(32)) | set((v << 3) | (v >> 2) for v in range(32))


def stats(r):
    a = np.asarray(Image.open(f"{C}/tex/{r['game']}/{r['sha']}.png").convert('RGBA')).astype(np.float64)
    h, w = a.shape[:2]
    rgb, al = a[..., :3], a[..., 3]
    s = {}
    opaque = al > 127
    s['alpha'] = 'none' if al.min() >= 250 else ('binary' if np.all((al < 8) | (al > 247)) else 'smooth')
    s['cover'] = float(opaque.mean())
    px = a.reshape(-1, 4).astype(np.uint8)
    cols = np.unique(px[px[:, 3] > 127][:, :3], axis=0) if opaque.any() else np.zeros((0, 3))
    s['ncol'] = int(len(cols))
    s['gray'] = bool(len(cols) and np.all(cols[:, 0] == cols[:, 1]) and np.all(cols[:, 1] == cols[:, 2]))
    s['five'] = bool(all(int(v) in FIVE for v in np.unique(cols)))
    if not opaque.any():
        return s
    o = rgb[opaque] / 255.0
    lum = o @ np.array([0.299, 0.587, 0.114])
    s['lum'] = float(lum.mean()); s['lstd'] = float(lum.std())
    s['lp5'], s['lp95'] = [float(x) for x in np.percentile(lum, [5, 95])]
    mx, mn = o.max(1), o.min(1)
    sat = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0)
    s['sat'] = float(sat.mean())
    mean = o.mean(0)
    hh, ss, vv = colorsys.rgb_to_hsv(*mean)
    s['hue'] = hh * 360; s['msat'] = ss; s['mean'] = [float(x) for x in mean]
    # colour ramp linearity: share of variance on the first principal axis
    if len(o) > 3 and o.var(0).sum() > 1e-8:
        ev = np.linalg.eigvalsh(np.cov(o.T))
        s['pc1'] = float(ev[-1] / ev.sum())
        s['cvar'] = float(ev.sum())
    else:
        s['pc1'] = 1.0; s['cvar'] = 0.0
    # hue std (circular, weighted by sat)
    r_, g_, b_ = o[:, 0], o[:, 1], o[:, 2]
    d = mx - mn + 1e-9
    hue = np.where(mx == r_, (g_ - b_) / d % 6, np.where(mx == g_, (b_ - r_) / d + 2, (r_ - g_) / d + 4)) / 6 * 2 * np.pi
    wgt = sat * mx + 1e-9
    R = np.hypot((np.cos(hue) * wgt).sum(), (np.sin(hue) * wgt).sum()) / wgt.sum()
    s['huespread'] = float(1 - R)
    # spatial stats on luminance image
    L = (rgb / 255.0) @ np.array([0.299, 0.587, 0.114])
    if w >= 8 and h >= 8:
        dx = np.abs(np.diff(L, axis=1)); dy = np.abs(np.diff(L, axis=0))
        s['gx'] = float(dx.mean()); s['gy'] = float(dy.mean())
        seamx = np.abs(L[:, 0] - L[:, -1]).mean(); seamy = np.abs(L[0] - L[-1]).mean()
        s['seamx'] = float(seamx / (dx.mean() + 1e-4)); s['seamy'] = float(seamy / (dy.mean() + 1e-4))
        s['symx'] = float(np.abs(L - L[:, ::-1]).mean() / (L.std() + 1e-4))
        s['symy'] = float(np.abs(L - L[::-1]).mean() / (L.std() + 1e-4))
        F = np.abs(np.fft.fft2(L - L.mean())) ** 2
        fy = np.fft.fftfreq(h)[:, None]; fx = np.fft.fftfreq(w)[None, :]
        fr = np.hypot(fx, fy)
        tot = F.sum() + 1e-12
        s['lowf'] = float(F[fr < 0.0625].sum() / tot)      # features > 16 px
        s['midf'] = float(F[(fr >= 0.0625) & (fr < 0.2)].sum() / tot)  # 5..16 px
        s['highf'] = float(F[fr >= 0.2].sum() / tot)       # < 5 px (grain)
        # anisotropy: energy varying along x vs along y
        ex = (F * (np.abs(fx) > np.abs(fy))).sum(); ey = (F * (np.abs(fy) > np.abs(fx))).sum()
        s['aniso'] = float((ex - ey) / (ex + ey + 1e-12))  # +1: vertical stripes, -1: horizontal stripes
        # periodicity: strongest non-DC peak share
        F2 = F.copy(); F2[0, 0] = 0
        s['peak'] = float(F2.max() / tot)
        ky, kx = np.unravel_index(F2.argmax(), F2.shape)
        s['peakk'] = [int(min(kx, w - kx)), int(min(ky, h - ky))]
        # pixel-level grain: difference to 3x3 box blur
        P = np.pad(L, 1, mode='wrap')
        blur = sum(P[i:i + h, j:j + w] for i in range(3) for j in range(3)) / 9
        s['grain'] = float(np.abs(L - blur).mean())
        # lighting bias: top brighter than bottom? (baked light)
        s['topbias'] = float(L[:h // 2].mean() - L[h // 2:].mean())
        # dark outline share: pixels much darker than local mean
        s['darkline'] = float((L < blur - 0.12).mean())
        s['brightline'] = float((L > blur + 0.12).mean())
    return s


out = []
for i, r in enumerate(ix):
    try:
        r['s'] = stats(r)
    except Exception as e:
        r['s'] = {'err': str(e)}
    out.append(r)
json.dump(out, open(C + '/stats.json', 'w'))
print('done', len(out))
