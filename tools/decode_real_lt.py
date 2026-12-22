import gzip, base64, os, struct, zlib
from collections import Counter
d = r'D:\deepseek\legado-kindle\screenshots\typography'
b64 = open(os.path.join(d,'real_lt_all.b64'),'r',encoding='ascii').read()
raw = gzip.decompress(base64.b64decode(b64))
size = 2157329
names = ['real-lt1-menu','real-lt2-layout','real-lt3-adjusted','real-lt4-reader']
assert len(raw) == size*4, len(raw)
for i,n in enumerate(names):
    pgm = raw[i*size:(i+1)*size]
    open(os.path.join(d,n+'.pgm'),'wb').write(pgm)
    j=0; tok=[]
    while len(tok)<4:
        while pgm[j:j+1].isspace(): j+=1
        if pgm[j:j+1]==b'#': j=pgm.index(b'\n',j)+1; continue
        k=j
        while not pgm[k:k+1].isspace(): k+=1
        tok.append(pgm[j:k]); j=k
    j+=1; w,h=int(tok[1]),int(tok[2]); px=pgm[j:j+w*h]
    def chunk(t, data):
        c=struct.pack('>I',len(data))+t+data
        return c+struct.pack('>I',zlib.crc32(t+data)&0xffffffff)
    rawpng=b''.join(b'\x00'+px[y*w:(y+1)*w] for y in range(h))
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,8,0,0,0,0))+chunk(b'IDAT',zlib.compress(rawpng,9))+chunk(b'IEND',b'')
    open(os.path.join(d,n+'.png'),'wb').write(png)
    print(n,len(png), 'blankBottom:', Counter(px[1640*w:1690*w]).most_common(4))
