import sys
def analyze(path):
    d=open(path,'rb').read()
    i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); px=d[i:i+w*h]
    rows=[]
    for y in range(100,1580):
        row=px[y*w:(y+1)*w]
        xs=[x for x in range(60,1215) if row[x]<160]
        rows.append((y, xs))
    bands=[]; cur=None
    for y,xs in rows:
        if xs:
            if cur is None: cur=[y,y,min(xs),max(xs),len(xs)]
            else:
                cur[1]=y; cur[2]=min(cur[2],min(xs)); cur[3]=max(cur[3],max(xs)); cur[4]+=len(xs)
        else:
            if cur is not None:
                if cur[1]-cur[0]>=15: bands.append(cur)
                cur=None
    if cur and cur[1]-cur[0]>=15: bands.append(cur)
    print('==',path,'lines',len(bands))
    for b in bands:
        print(' y=%d..%d x=%d..%d ink=%d'%tuple(b))
for p in sys.argv[1:]:
    analyze(p)
