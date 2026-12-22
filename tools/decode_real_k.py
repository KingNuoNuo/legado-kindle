import gzip, base64, os, struct, zlib
from collections import Counter
b64 = open(r'D:\deepseek\legado-kindle\screenshots\books\real_k_all.b64','r',encoding='ascii').read()
raw = gzip.decompress(base64.b64decode(b64))
size = 2157329
names = ['real-k2-reader','real-k3-page2','real-k4-menu']
assert len(raw) == size * 3, len(raw)
for i, n in enumerate(names):
    chunk = raw[i*size:(i+1)*size]
    p = os.path.join(r'D:\deepseek\legado-kindle\screenshots\books', n + '.pgm')
    open(p, 'wb').write(chunk)
    # png
    d = chunk; j = 0; tok = []
    while len(tok) < 4:
        while d[j:j+1].isspace(): j += 1
        if d[j:j+1] == b'#': j = d.index(b'\n', j) + 1; continue
        k = j
        while not d[k:k+1].isspace(): k += 1
        tok.append(d[j:k]); j = k
    j += 1; w, h = int(tok[1]), int(tok[2]); px = d[j:j+w*h]
    def chunkc(t, data):
        c = struct.pack('>I', len(data)) + t + data
        return c + struct.pack('>I', zlib.crc32(t + data) & 0xffffffff)
    rawpng = b''.join(b'\x00' + px[y*w:(y+1)*w] for y in range(h))
    png = b'\x89PNG\r\n\x1a\n' + chunkc(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 0, 0, 0, 0)) + chunkc(b'IDAT', zlib.compress(rawpng, 9)) + chunkc(b'IEND', b'')
    open(p[:-4] + '.png', 'wb').write(png)
    blank = px[1540*w:1600*w]
    print(n, 'blank band:', Counter(blank).most_common(4), 'whole top:', Counter(px).most_common(6))
