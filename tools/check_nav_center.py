def load_pgm(path):
    d=open(path,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h]
w,h,px=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\shelf8.pgm')
# nav cells x centers 159,477,795,1113; y 1540..1696
for i in range(4):
    x0=i*318; x1=x0+318
    # ink pixels dark < 150 in nav (icon+label), ignore top bar at y1540..1547
    mnx,mxx,mny,mxy=10**9,-1,10**9,-1
    for y in range(1550,1690):
        for x in range(x0,x1):
            if px[y*w+x] < 150:
                mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
    print('cell',i,'ink bbox',(mnx,mny,mxx,mxy),'center',((mnx+mxx)/2,(mny+mxy)/2),'cell center',(x0+159, 1540+78))
    # icon vs label vertical split around y 1620
# active pill bounds white region center
# sample active pill: scan y=1610 for border/white transitions in cell0
row=[px[1610*w+x] for x in range(0,318)]
# print ranges
runs=[]; st=None; prev=None
for x,v in enumerate(row):
    if v!=prev:
        if prev is not None: runs.append((st,x-1,prev))
        st=x; prev=v
runs.append((st,317,prev))
print('y=1610 runs', runs[:20])
