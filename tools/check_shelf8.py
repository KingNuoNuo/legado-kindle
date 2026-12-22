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
def art(x0,y0,x1,y1,sx,sy):
    for y in range(y0,y1,sy):
        row=''
        for x in range(x0,x1,sx):
            mn=255
            for yy in range(y,min(y+sy,y1)):
                for xx in range(x,min(x+sx,x1)):
                    mn=min(mn,px[yy*w+xx])
            row += ' ' if mn>200 else ('.' if mn>120 else ('+' if mn>50 else '#'))
        print(row)
print('FULL SHELF downsample')
art(0,0,1272,1696,12,16)
# detect dark pixel columns along y=700 (through row0 covers) to find cover borders
def dark_runs(y, thr=100):
    runs=[]; start=None
    for x in range(w):
        d=px[y*w+x] < thr
        if d and start is None: start=x
        if not d and start is not None: runs.append((start,x-1)); start=None
    if start is not None: runs.append((start,w-1))
    return runs
print('dark runs y=530 (near top borders of row0):', dark_runs(530)[:12])
print('vertical border columns near y=700:', [x for x in range(w) if px[700*w+x] < 80][:40])
# Check text band x extents per column (row0 titles y 895..925)
for ci in range(4):
    x0=56+ci*(272+24); x1=x0+272
    mnx,mxx=10**9,-1
    for y in range(892,924):
        for x in range(max(0,x0-30), min(w,x1+30)):
            if px[y*w+x] < 128:
                mnx=min(mnx,x); mxx=max(mxx,x)
    print('col',ci,'title band ink x', mnx, mxx, 'cover', x0, x0+271)
