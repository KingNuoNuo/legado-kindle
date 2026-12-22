import os
from PIL import Image
base = r'D:\deepseek\legado-kindle\screenshots\real039'
def load(n):
    im = Image.open(os.path.join(base, n+'.pgm'))
    w,h = im.size
    im.save(os.path.join(base, n+'.png'))
    return w,h,im.tobytes()
def box(d,W,x,y,w,h,th=128):
    mnx=10**9;mxx=-1;mny=10**9;mxy=-1;c=0
    for yy in range(y,y+h):
        row=d[yy*W+x:yy*W+x+w]
        for i,v in enumerate(row):
            if v<th:
                c+=1; xx=x+i
                if xx<mnx:mnx=xx
                if xx>mxx:mxx=xx
                if yy<mny:mny=yy
                if yy>mxy:mxy=yy
    return c,(mnx,mny,mxx,mxy) if c else None
def diff(a,b): return sum(1 for x,y in zip(a,b) if x!=y)
data={n:load(n) for n in ['rt1-hidden','rt2-chrome','rt3-hidden','rt4-toc','rt5-after-chapter']}
W,H,_=data['rt1-hidden']
for n in ['rt1-hidden','rt2-chrome','rt5-after-chapter']:
    _,_,d=data[n]
    rows=[y for y in range(1696) if any(v<128 for v in d[y*W:y*W+W])]
    print(n,'rule94=',d[94*W+600],'bar1550=',d[1550*W+10],d[1550*W+1260],'darkrows=',(rows[0],rows[-1]) if rows else None)
print('rt1 vs rt3 diff=',diff(data['rt1-hidden'][2],data['rt3-hidden'][2]))
_,_,d2=data['rt2-chrome']
print('rt2 info=',box(d2,W,40,1560,480,132),'tools=',box(d2,W,526,1560,690,132),'margin=',box(d2,W,40,1500,1200,48))
_,_,d4=data['rt4-toc']
clusters=[]; st=None
for y in range(108,1548):
    on=any(v<128 for v in d4[y*W+120:y*W+1100])
    if on and st is None: st=y
    if not on and st is not None: clusters.append((st,y-1)); st=None
if st is not None: clusters.append((st,1547))
fill=[y for y in range(108,1548) if d4[y*W+50]==238]
print('rt4 toc clusters=',len(clusters),'first/last=',(clusters[0],clusters[-1]) if clusters else None,'highlight=',(min(fill),max(fill)) if fill else None,'rule1568=',d4[1568*W+600],'rule94=',d4[94*W+600])
print('rt4 pager=',box(d4,W,40,1580,700,110),'prev border=',d4[1590*W+900],'next border=',d4[1590*W+1120])
