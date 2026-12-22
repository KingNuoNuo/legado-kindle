import gzip, base64, os, struct, zlib
b64 = open(r'D:\deepseek\legado-kindle\screenshots\books\real_l_all.b64','r',encoding='ascii').read()
raw = gzip.decompress(base64.b64decode(b64))
size = 2157329
names = ['real-l1-settings','real-l2-settings-bright1','real-l3-menu','real-l4-menu-bright2']
assert len(raw) == size * 4, len(raw)
for i, n in enumerate(names):
    d = raw[i*size:(i+1)*size]
    out = os.path.join(r'D:\deepseek\legado-kindle\screenshots\books', n)
    open(out + '.pgm','wb').write(d)
    j = 0; tok = []
    while len(tok) < 4:
        while d[j:j+1].isspace(): j += 1
        if d[j:j+1] == b'#': j = d.index(b'\n', j) + 1; continue
        k = j
        while not d[k:k+1].isspace(): k += 1
        tok.append(d[j:k]); j = k
    j += 1; w, h = int(tok[1]), int(tok[2]); px = d[j:j+w*h]
    def chunk(t, data):
        c = struct.pack('>I', len(data)) + t + data
        return c + struct.pack('>I', zlib.crc32(t + data) & 0xffffffff)
    rawpng = b''.join(b'\x00' + px[y*w:(y+1)*w] for y in range(h))
    png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 0, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(rawpng, 9)) + chunk(b'IEND', b'')
    open(out + '.png','wb').write(png)
    print(n, len(png))
# quick row ink bands of settings/menu to check layout bounds
def bands(path, y0=90, y1=1690, xlo=40, xhi=1235):
    d = open(path,'rb').read(); j=0; tok=[]
    while len(tok)<4:
        while d[j:j+1].isspace(): j+=1
        if d[j:j+1]==b'#': j=d.index(b'\n',j)+1; continue
        k=j
        while not d[k:k+1].isspace(): k+=1
        tok.append(d[j:k]); j=k
    j+=1; w,h=int(tok[1]),int(tok[2]); px=d[j:j+w*h]
    bs=[]; cur=None
    for y in range(y0,y1):
        row=px[y*w:(y+1)*w]
        xs=[x for x in range(xlo,min(xhi,w)) if row[x] < 250]
        if xs:
            if cur is None: cur=[y,y,min(xs),max(xs)]
            else: cur[1]=y; cur[2]=min(cur[2],min(xs)); cur[3]=max(cur[3],max(xs))
        else:
            if cur is not None and cur[1]-cur[0]>=2: bs.append(cur)
            cur=None
    if cur: bs.append(cur)
    return bs
for n in ['real-l1-settings','real-l3-menu']:
    bs = bands(os.path.join(r'D:\deepseek\legado-kindle\screenshots\books', n + '.pgm'))
    print('==', n, 'bands', len(bs))
    for b in bs[-16:]: print('  ', b)
