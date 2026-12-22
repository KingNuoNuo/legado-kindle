cat > /tmp/an_ct2.py <<'PYEOF'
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
def diff(a,b): return sum(1 for x,y in zip(a,b) if x!=y)
data={}
for n in ['ct1-hidden','ct2-chrome','ct3-hidden','ct5-marked','ct6-toc1','ct7-toc2','ct7b-toc3','ct8-reader-ch','ct9-layout','ct10-hidden','ct11-menu','ct12-menu-closed','ct14-bright']:
    data[n]=load(n)
W,H,_=data['ct1-hidden']
for label in ['ct1-hidden','ct2-chrome','ct8-reader-ch','ct10-hidden','ct14-bright']:
    _,_,d=data[label]
    rows=[y for y in range(1696) if any(v<128 for v in d[y*W:y*W+W])]
    print(label,'rule94=',d[94*W+600],'bar1550=',d[1550*W+10],d[1550*W+1260],'topdark=',box(d,W,0,0,1272,96),'darkrows=',(rows[0],rows[-1]) if rows else None)
print('diff c1/c3=',diff(data['ct1-hidden'][2],data['ct3-hidden'][2]))
W,H,d=data['ct2-chrome']
print('c2 info',box(d,W,40,1560,480,132),'tools',box(d,W,526,1560,690,132),'margin',box(d,W,40,1500,1200,48))
d5=data['ct5-marked'][2]
print('c5 bookmark',box(d5,W,1000,20,130,56),'c2 bookmark',box(d,W,1000,20,130,56),'c5 info',box(d5,W,40,1560,480,132),'c5 margin',box(d5,W,40,1500,1200,48))
for label in ['ct6-toc1','ct7-toc2','ct7b-toc3']:
    _,_,d=data[label]
    clusters=[]; st=None
    for y in range(108,1548):
        cnt=sum(1 for v in d[y*W+120:y*W+1100] if v<128)
        on=cnt>0
        if on and st is None: st=y
        if not on and st is not None: clusters.append((st,y-1)); st=None
    if st is not None: clusters.append((st,1547))
    fill_rows=[y for y in range(108,1548) if d[y*W+50]==238]
    print(label,'clusters=',len(clusters),'first/last=',(clusters[:1],clusters[-1:]) if clusters else None,'highlight=',(min(fill_rows),max(fill_rows)) if fill_rows else None,'prev_bg=',d[1600*W+820],'next_bg=',d[1600*W+1030],'pager label=',box(d,W,40,1580,600,110))
print('ct8 vs ct10 diff=',diff(data['ct8-reader-ch'][2],data['ct10-hidden'][2]))
d11=data['ct11-menu'][2]
print('ct11 menu rule94=',d11[94*W+600],'row1550=',{k:list(d11[1550*W:1550*W+1272]).count(k) for k in (0,170,238,255)})
d12=data['ct12-menu-closed'][2]
print('ct12 closed rule94=',d12[94*W+600],'bar1550=',d12[1550*W+10],d12[1550*W+1260],'tools=',box(d12,W,526,1560,690,132))
d14=data['ct14-bright'][2]
print('ct14 bright btn bg=',d14[1600*W+700],d14[1600*W+1100],'toolsdark=',box(d14,W,526,1560,690,132))

PYEOF
python3 /tmp/an_ct2.py
