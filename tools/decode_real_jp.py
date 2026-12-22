import gzip, base64, re, os
b64 = open(r'D:\deepseek\legado-kindle\screenshots\books\real_jp_all.b64','r',encoding='ascii').read()
raw = gzip.decompress(base64.b64decode(b64))
print('raw', len(raw))
hdr = b'P5\n1272 1696\n255\n'
size = 2157329
names = ['real-jr1-shelf','real-jr2-reader','real-jr3-page2','real-jr4-toc']
# gzip members concatenated inside: uncompressed data is 4 pgms concatenated
off = 0
for n in names:
    chunk = raw[off:off+size]; off += size
    print(n, chunk[:15], len(chunk))
    open(os.path.join(r'D:\deepseek\legado-kindle\screenshots\books', n + '.pgm'),'wb').write(chunk)
