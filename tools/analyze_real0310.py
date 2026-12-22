import os
from PIL import Image
base = r'D:\deepseek\legado-kindle\screenshots\real0310'
def load(n):
    im = Image.open(os.path.join(base, n+'.pgm'))
    w,h = im.size
    im.save(os.path.join(base, n+'.png'))
    return w,h,im.tobytes()
def box(d,W,x,y,w,h,th=128):
    c=0; mnx=10**9; mxx=-1; mny=10**9; mxy=-1
    for yy in range(y,y+h):
        row=d[yy*W+x:yy*W+x+w]
        for i,v in enumerate(row):
            if v<th:
                c+=1; xx=x+i
                mnx=min(mnx,xx); mxx=max(mxx,xx); mny=min(mny,yy); mxy=max(mxy,yy)
    return c,(mnx,mny,mxx,mxy) if c else None
files={}
for n in ['rb1-bright','rb2-warmplus','rb3-warmminus','rb4-brightminus','rb5-after']:
    files[n]=load(n)
W,H,_=files['rb1-bright']
for n in ['rb1-bright','rb2-warmplus','rb3-warmminus','rb4-brightminus','rb5-after']:
    _,_,d=files[n]
    r1=[x for x in range(270,640) if d[1591*W+x]==0]
    r2=[x for x in range(270,640) if d[1659*W+x]==0]
    print(n,'rule94=',d[94*W+600],'bar1550=',d[1550*W+10],d[1550*W+1260],
          'lbl1=',box(d,W,40,1560,210,62),'lbl2=',box(d,W,40,1628,210,62),
          'bar1=',(min(r1),max(r1),len(r1)) if r1 else None,'bar2=',(min(r2),max(r2),len(r2)) if r2 else None,
          'btn=',d[1570*W+680],d[1570*W+780],d[1638*W+680],d[1638*W+780],'done=',d[1620*W+1050])
