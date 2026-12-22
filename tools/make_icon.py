import struct, zlib, os, sys

W, H = 300, 400
px = bytearray([248] * (W * H))

def rect(x0, y0, x1, y1, v):
    for y in range(max(0, y0), min(H, y1)):
        row = y * W
        for x in range(max(0, x0), min(W, x1)):
            px[row + x] = v

# cover frame
rect(14, 18, 286, 382, 25)
rect(24, 28, 276, 372, 250)
# spine
rect(46, 28, 54, 372, 25)
# bookmark ribbon
rect(214, 28, 240, 92, 40)
rect(222, 28, 232, 100, 25)
# title block
rect(76, 78, 200, 104, 25)
rect(76, 120, 176, 140, 80)
# body lines
y = 184
for i in range(6):
    x1 = 244 if i not in (2, 5) else 212
    rect(76, y, x1, y + 11, 60)
    y += 26
# footer bar
rect(76, 344, 170, 356, 110)

def chunk(tag, data):
    return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag + data) & 0xffffffff)

raw = bytearray()
for y in range(H):
    raw.append(0)
    raw.extend(px[y * W:(y + 1) * W])
png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', W, H, 8, 0, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(bytes(raw), 9)) + chunk(b'IEND', b'')

for out in sys.argv[1:]:
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, 'wb') as f:
        f.write(png)
    print('wrote', out, len(png))
