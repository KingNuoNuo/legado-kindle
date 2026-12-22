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
# top area: find dark pixel bbox rows in 0..200 bands
def bbox(x0,x1,y0,y1,thr=128):
    mnx,mxx,mny,mxy=10**9,-1,10**9,-1
    for y in range(y0,y1):
        for x in range(x0,x1):
            if px[y*w+x]<thr:
                mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
    return mnx,mxx,mny,mxy
print('top-left area bbox', bbox(0,1000,0,115))
print('search btn bbox', bbox(1060,1240,0,115))
print('hero card bbox', bbox(40,1232,100,360))
print('section header bbox', bbox(40,1232,340,405))
# verify no title text at top-left before chips: look for ink in x40..60 y0..30
print('ink in far top-left 40..63,0..30:', bbox(40,64,0,30))
# covers row borders at y around 408.. and grid bottom bar
for y in [408,409,412,830,880,940,974,1394,1506,1540]:
    # count dark pixels row
    c=sum(1 for x in range(w) if px[y*w+x]<80)
    print('row',y,'dark count',c)
