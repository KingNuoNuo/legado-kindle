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
for row in range(2):
    for band,(name,y0,y1) in enumerate([('title',892+row*514,926+row*514),('meta',930+row*514,960+row*514)]):
        for ci in range(4):
            x0=56+ci*296; x1=x0+272
            mnx,mxx,mny,mxy=10**9,-1,10**9,-1
            for y in range(y0,y1):
                for x in range(x0, x1):
                    if px[y*w+x] < 128:
                        mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
            if mxx>=0:
                print(f'row{row} col{ci} {name}: x {mnx}..{mxx} (col {x0}..{x1-1}) y {mny}..{mxy}')
            else:
                print(f'row{row} col{ci} {name}: EMPTY')
