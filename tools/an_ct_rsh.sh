cat > /tmp/an_ct.py <<'PYEOF'
import sys, os
BASE='/home/jinyu/'
def load(n):
    d=open(BASE+n+'.pgm','rb').read(); p=d.split(b'\n',3); w,h=map(int,p[1].split()); return w,h,p[3]
def box(d,W,x,y,w,h,th=128):
    mnx=10**9; mxx=-1; mny=10**9; mxy=-1; c=0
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
def diff(a,b):
    return sum(1 for x,y in zip(a,b) if x!=y)
files={}
W=H=0
for n in ['ct1-hidden','ct2-chrome','ct3-hidden','ct5-marked','ct6-toc1','ct7-toc2','ct8-reader-ch','ct9-layout','ct10-hidden','ct11-menu','ct12-menu-closed','ct13-hidden3']:
    W,H,data=load(n); files[n]=data
for n in ['ct1-hidden','ct2-chrome','ct8-reader-ch','ct10-hidden']:
    d=files[n]
    rows=[y for y in range(0,1696) if any(v<128 for v in d[y*W:y*W+W])]
    print(n,'rule94=',d[94*W+600],'topdark=',box(d,W,0,0,1272,96),'bar1550=',d[1550*W+10],d[1550*W+1260],'footdark=',box(d,W,0,1548,1272,148),'darkrows=',(rows[0],rows[-1]) if rows else None)
print('c1 vs c3 diff',diff(files['ct1-hidden'],files['ct3-hidden']))
print('c8 vs c10 diff',diff(files['ct8-reader-ch'],files['ct10-hidden']),'c8 vs c13 diff',diff(files['ct8-reader-ch'],files['ct13-hidden3']))
d=files['ct2-chrome']
print('c2 info',box(d,W,40,1560,480,132),'tools',box(d,W,526,1560,690,132),'margin1500..1548',box(d,W,40,1500,1200,48))
d5=files['ct5-marked']
print('c5 bookmark interior',box(d5,W,1000,20,130,56),'c2 bookmark interior',box(d,W,1000,20,130,56),'c5 info',box(d5,W,40,1560,480,132),'c5 margin',box(d5,W,40,1500,1200,48))
for n in ['ct6-toc1','ct7-toc2']:
    d=files[n]
    print(n,'rule94=',d[94*W+600],'rule1568=',d[1568*W+600],'bg690=',d[690*W+1270])
    rows=[]
    for y in range(108,1548):
        cnt=sum(1 for v in d[y*W+120:y*W+1100] if v<128)
        rows.append(cnt>0)
    clusters=[]; st=None
    for i,on in enumerate(rows):
        if on and st is None: st=i+108
        if not on and st is not None:
            clusters.append((st,i+108-1)); st=None
    if st is not None: clusters.append((st,1547))
    print('  dark text clusters:',len(clusters), clusters[:4], clusters[-3:])
    fill_rows=[y for y in range(108,1548) if d[y*W+50]==238]
    print('  highlight238 rows range:', (min(fill_rows),max(fill_rows)) if fill_rows else None)
    print('  pager label box',box(d,W,40,1580,200,100),'prevbg',d[1600*W+820],d[1630*W+900],'nextbg',d[1600*W+1030],d[1630*W+1120],'prevborder',d[1590*W+900])
print('c11 menu bar1550 vals', {k:list(files['ct11-menu'][1550*W:1550*W+1272]).count(k) for k in (0,153,170,238,255)})
print('c12 menu-closed rule94=',files['ct12-menu-closed'][94*W+600],'bar1550=',files['ct12-menu-closed'][1550*W+10],files['ct12-menu-closed'][1550*W+1260],'tools',box(files['ct12-menu-closed'],W,526,1560,690,132))

PYEOF
python3 /tmp/an_ct.py
