import os
from PIL import Image
base = r'D:\deepseek\legado-kindle\screenshots\real0311'
def load(n):
    im = Image.open(os.path.join(base, n+'.pgm'))
    im.save(os.path.join(base, n+'.png'))
    return im.size[0], im.tobytes()
def box(d,W,x,y,w,h,th=128):
    c=0; mnx=10**9; mxx=-1; mny=10**9; mxy=-1
    for yy in range(y,y+h):
        for i,v in enumerate(d[yy*W+x:yy*W+x+w]):
            if v<th:
                c+=1; xx=x+i
                if xx<mnx:mnx=xx
                if xx>mxx:mxx=xx
                if yy<mny:mny=yy
                if yy>mxy:mxy=yy
    return c,(mnx,mny,mxx,mxy) if c else None
def diff(a,b): return sum(1 for x,y in zip(a,b) if x!=y)
files={}
for n in ['qb1-panel','qb2-brightoff','qb3-brightback','qb4-warm1','qb5-warmoff','qb6-warmback','qb7-after']:
    files[n]=load(n)
W=files['qb1-panel'][0]
for n,(_,d) in files.items():
    r1=[x for x in range(240,570) if d[1591*W+x]==0]
    r2=[x for x in range(240,570) if d[1659*W+x]==0]
    print(n,'lbl1=',box(d,W,40,1560,190,62)[0],'bar1=',(min(r1),max(r1),len(r1)) if r1 else None,
          'quick1=',box(d,W,810,1560,146,62),'lbl2=',box(d,W,40,1628,190,62)[0],'bar2=',(min(r2),max(r2),len(r2)) if r2 else None,
          'quick2=',box(d,W,810,1628,146,62),'done=',d[1620*W+1096])
print('diff qb1/qb3=',diff(files['qb1-panel'][1],files['qb3-brightback'][1]),'qb4/qb6=',diff(files['qb4-warm1'][1],files['qb6-warmback'][1]))
