import os, struct, zlib
d0 = r'D:\deepseek\legado-kindle\screenshots\books'
for n in ['real-jr1-shelf','real-jr2-reader','real-jr3-page2','real-jr4-toc']:
    d = open(os.path.join(d0, n + '.pgm'), 'rb').read()
    i = 0; tok = []
    while len(tok) < 4:
        while d[i:i+1].isspace(): i += 1
        if d[i:i+1] == b'#': i = d.index(b'\n', i) + 1; continue
        j = i
        while not d[j:j+1].isspace(): j += 1
        tok.append(d[i:j]); i = j
    i += 1; w, h = int(tok[1]), int(tok[2]); px = d[i:i+w*h]
    def chunk(t, data):
        c = struct.pack('>I', len(data)) + t + data
        return c + struct.pack('>I', zlib.crc32(t + data) & 0xffffffff)
    raw = b''.join(b'\x00' + px[y*w:(y+1)*w] for y in range(h))
    png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 0, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b'')
    out = os.path.join(d0, n + '.png')
    open(out, 'wb').write(png)
    print(n, len(png))
