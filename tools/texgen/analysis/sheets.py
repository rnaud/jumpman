import sys, json, random
from PIL import Image
C=sys.argv[1]
ix=[r for r in json.load(open(C+'/stats.json')) if 'lum' in r['s'] and r['w']<=128 and r['h']<=128]
def tiling(r): return any(u['ws']!='clamp' and u['wt']!='clamp' for u in r['uses']) and r['w']>=32 and r['h']>=32
def sheet(rs,name,cols=14,rows=9,cell=100):
    im=Image.new('RGB',(cols*cell,rows*cell),(40,0,40))
    for i,r in enumerate(rs[:cols*rows]):
        t=Image.open(f"{C}/tex/{r['game']}/{r['sha']}.png").convert('RGBA')
        k=max(1,(cell-4)//max(t.size)); t=t.resize((t.size[0]*k,t.size[1]*k),Image.NEAREST)
        bg=Image.new('RGBA',t.size,(255,0,255,255)); bg.alpha_composite(t)
        im.paste(bg.convert('RGB'),((i%cols)*cell+2,(i//cols)*cell+2))
    im.save(f"{C}/sheets/{name}.png"); print(name,len(rs))
import os; os.makedirs(C+'/sheets',exist_ok=True)
random.seed(7)
for g in ['sm64','mk64','bk','oot']:
    T=[r for r in ix if r['game']==g and tiling(r) and r['s']['alpha']=='none']
    random.shuffle(T); T=T[:252]
    T.sort(key=lambda r:(-1 if r['s']['msat']<0.12 else int(r['s']['hue']//40), r['s']['lum']))
    sheet(T[:126],g+'_tile_a'); sheet(T[126:],g+'_tile_b')
    A=[r for r in ix if r['game']==g and r['s']['alpha']!='none' and r['w']>=16]
    random.shuffle(A); A=A[:126]; A.sort(key=lambda r:(r['s']['alpha'],r['s']['hue'])); sheet(A,g+'_alpha')
    N=[r for r in ix if r['game']==g and not tiling(r) and r['s']['alpha']=='none' and r['w']>=16]
    random.shuffle(N); N=N[:126]; N.sort(key=lambda r:r['s']['hue']); sheet(N,g+'_clamp')
