import sys, json, random
from PIL import Image, ImageDraw
C=sys.argv[1]
ix=json.load(open(C+'/stats.json'))
import os; os.makedirs(C+'/inv',exist_ok=True)
random.seed(11); out={}
for g in ['sm64','mk64','bk','oot']:
    all_=[r for r in ix if r['game']==g]
    pool=[r for r in all_ if 'lum' in r['s'] and 16<=max(r['w'],r['h'])<=128 and min(r['w'],r['h'])>=8]
    print(g,'total',len(all_),'tiny(<16)',sum(max(r['w'],r['h'])<16 for r in all_),'huge(>128)',sum(max(r['w'],r['h'])>128 for r in all_),'pool',len(pool))
    random.shuffle(pool); pick=pool[:140]; out[g]=[r['sha'] for r in pick]
    for s in range(2):
        cell=128; im=Image.new('RGB',(10*cell,7*cell),(30,30,30)); d=ImageDraw.Draw(im)
        for i,r in enumerate(pick[s*70:(s+1)*70]):
            t=Image.open(f"{C}/tex/{g}/{r['sha']}.png").convert('RGBA')
            k=max(1,(cell-6)//max(t.size)); t=t.resize((t.size[0]*k,t.size[1]*k),Image.NEAREST)
            bg=Image.new('RGBA',t.size,(255,0,255,255)); bg.alpha_composite(t)
            im.paste(bg.convert('RGB'),((i%10)*cell+3,(i//10)*cell+3))
        im.save(f"{C}/inv/{g}_{s}.png")
json.dump(out,open(C+'/inv/sample.json','w'))
