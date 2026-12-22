def load_pgm(path):
    d=open(path,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h]
w,h,px=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa3-settings.pgm')
rows_y=[104,194,284,374,464,554,644,734,824,914]
for k,ry in enumerate(rows_y):
    # value ink in x 480..818, y ry+4..ry+80 excluding borders; label ink x 60..480
    def bbox(x0,x1,y0,y1):
        mnx,mxx,mny,mxy=10**9,-1,10**9,-1
        for y in range(y0,y1):
            for x in range(x0,x1):
                if px[y*w+x] < 128:
                    mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
        return mnx,mxx,mny,mxy
    lb=bbox(60,490,ry+8,ry+76)
    vb=bbox(490,818,ry+8,ry+76)
    print(k, 'label x',lb[0],lb[1],'value x',vb[0],vb[1],'max<820?',vb[1]<820)
# header info bbox
print('header info', [bbox for bbox in [None]])
# check fixed text sizes via ink height of known labels: title shelf "书架" 56
w2,h2,px2=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa1-shelf.pgm')
def bbox2(x0,x1,y0,y1):
    mnx,mxx,mny,mxy=10**9,-1,10**9,-1
    for y in range(y0,y1):
        for x in range(x0,x1):
            if px2[y*w2+x] < 128:
                mnx=min(mnx,x); mxx=max(mxx,x); mny=min(mny,y); mxy=max(mxy,y)
    return mnx,mxx,mny,mxy
print('shelf title bbox', bbox2(40,260,0,90))
print('hero small label', bbox2(250,500,220,260))
