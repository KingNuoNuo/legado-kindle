import sys, zlib, struct

def read_ppm(path):
    with open(path, 'rb') as f:
        data = f.read()
    # P6 header: magic, width, height, maxval separated by whitespace, optional comments
    idx = 0; tokens = []
    while len(tokens) < 4:
        while data[idx:idx+1].isspace(): idx += 1
        if data[idx:idx+1] == b'#':
            idx = data.index(b'\n', idx) + 1; continue
        j = idx
        while not data[j:j+1].isspace(): j += 1
        tokens.append(data[idx:j]); idx = j
    idx += 1  # single whitespace after maxval
    magic, w, h, maxval = tokens[0], int(tokens[1]), int(tokens[2]), int(tokens[3])
    assert magic == b'P6' and maxval == 255, (magic, w, h, maxval)
    pixels = data[idx:idx + w*h*3]
    assert len(pixels) == w*h*3, (len(pixels), w*h*3)
    return w, h, pixels

def write_png(path, w, h, rgb):
    raw = bytearray()
    stride = w*3
    for y in range(h):
        raw.append(0)
        raw.extend(rgb[y*stride:(y+1)*stride])
    def chunk(tag, data):
        return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag+data) & 0xffffffff)
    png = b'\x89PNG\r\n\x1a\n'
    png += chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
    png += chunk(b'IDAT', zlib.compress(bytes(raw), 6))
    png += chunk(b'IEND', b'')
    with open(path, 'wb') as f: f.write(png)

src, dst = sys.argv[1], sys.argv[2]
w,h,rgb = read_ppm(src)
write_png(dst, w, h, rgb)
print('converted', w, h, '->', dst)
