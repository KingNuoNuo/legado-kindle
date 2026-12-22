def load(path):
    d=open(path,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h]
w,h,px=load(r'D:\deepseek\legado-kindle\screenshots\real-0.2.7\r027-shelf.pgm')
print('size',w,h)
for i in range(4):
    x0=i*318; x1=x0+318
    mnx,mxx,mny,mxy=10**9,-1,10**9,-1
    for y in range(1550,1690):
        for x in range(x0,x1):
            if px[y*w+x]<150:
                mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
    print('nav',i,'bbox',(mnx,mny,mxx,mxy),'center',((mnx+mxx)/2,(mny+mxy)/2))
# top: ink in 0..120
mnx,mxx,mny,mxy=10**9,-1,10**9,-1
for y in range(0,115):
    for x in range(0,1272):
        if px[y*w+x]<128:
            mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
print('top ink bbox', (mnx,mny,mxx,mxy))
# count colors top 8
import collections
c=collections.Counter(px)
print('top colors', c.most_common(10))
