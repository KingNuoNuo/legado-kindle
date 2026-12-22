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
# sample vertical slice at x=60 (inside col0 border) y 400..1550 to locate cover borders/bar
vals=[]
for y in range(400,1545):
    v=px[y*w+60]
    if v<200:
        vals.append((y,v))
# compress
out=[]
for y,v in vals:
    if out and out[-1][1]==v and y-out[-1][0]<=2:
        continue
    out.append((y,v))
print('x=60 nonwhite samples first 30', out[:30])
# verify grid columns borders at y=500
row=[x for x in range(w) if px[500*w+x] < 140]
print('dark cols at y500 first 20', row[:20], 'last', row[-10:])
# check text rows for row0/row1 within each col
def bbox(x0,x1,y0,y1,thr=128):
    mnx,mxx,mny,mxy=10**9,-1,10**9,-1
    for y in range(y0,y1):
        for x in range(x0,x1):
            if px[y*w+x]<thr:
                mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
    return mnx,mxx,mny,mxy
for row in range(2):
    ry=408+row*566
    for ci in range(4):
        x0=56+ci*296; x1=x0+272
        tb=bbox(x0,x1,ry+423,ry+465)
        mb=bbox(x0,x1,ry+470,ry+505)
        print('row',row,'col',ci,'title y',tb[2],tb[3],'meta y',mb[2],mb[3])
