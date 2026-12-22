def load_pgm(path):
    d=open(path,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h]
def bbox(px,w,x0,y0,x1,y1,thr=128):
    mnx,mxx,mny,mxy=10**9,-1,10**9,-1
    for y in range(y0,y1):
        for x in range(x0,x1):
            if px[y*w+x] < thr:
                mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
    return mnx,mny,mxx,mxy
def report(name, px, w, bx,by,bw,bh, inset, dark_btn=False):
    # measure ink of light pixels if button is dark filled
    x0,y0,x1,y1=bx+inset,by+inset,bx+bw-inset,by+bh-inset
    if dark_btn:
        mnx,mxx,mny,mxy=10**9,-1,10**9,-1
        for y in range(y0,y1):
            for x in range(x0,x1):
                if px[y*w+x] > 128:
                    mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
    else:
        mnx,mny,mxx,mxy=bbox(px,w,x0,y0,x1,y1)
    cx=(bx+bx+bw-1)/2; cy=(by+by+bh-1)/2
    icx=(mnx+mxx)/2; icy=(mny+mxy)/2
    print(f'{name}: ink bbox=({mnx},{mny})-({mxx},{mxy}) center=({icx:.1f},{icy:.1f}) btn center=({cx:.1f},{cy:.1f}) dx={icx-cx:+.1f} dy={icy-cy:+.1f}')
w,h,px=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa1-shelf.pgm')
report('shelf search btn (icon+text)', px,w,1084,24,132,76, 6)
report('hero continue btn (icon+text)', px,w,950,342,240,62, 8, True)
# chips: 全部 pill starts x=56,cw=tw+56; find approximate; skip
w2,h2,px2=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa3-settings.pgm')
report('settings "管理" button', px2,w2,820,830,360,72, 8)
report('settings "切换" button', px2,w2,820,920,360,72, 8)
# icon buttons: measure icon ink inside
report('settings minus btn', px2,w2,820,110,160,72, 8)
report('settings plus btn', px2,w2,1020,110,160,72, 8)
# round corner check: hero card corners in shelf at (56,210,1160,224): pixel at (57,211) should be white (255) if rounded, while border mid top black
print('hero corner pixels:', [px[y*w+x] for (x,y) in [(56,210),(57,211),(58,212),(60,214),(62,216),(56,216)]])
print('row card corner pixels (search btn corner):', [px[y*w+x] for (x,y) in [(1084,24),(1085,25),(1087,27),(1084,28)]])
