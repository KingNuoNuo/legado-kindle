import sys
base = r"D:\deepseek\legado-kindle\screenshots\real\"
def read_pgm(path):
    d = open(path, "rb").read()
    i = 0; tok = []
    while len(tok) < 4:
        while d[i:i+1].isspace(): i += 1
        if d[i:i+1] == b"#":
            i = d.index(b"\n", i) + 1; continue
        j = i
        while not d[j:j+1].isspace(): j += 1
        tok.append(d[i:j]); i = j
    i += 1
    w, h = int(tok[1]), int(tok[2])
    return w, h, d[i:i+w*h]
chars = " .:-=+*#%@"
def ascii_art(w, h, px, cols=64):
    rows = int(cols * h / w * 0.5)
    for ry in range(rows):
        line = ""
        for rx in range(cols):
            x0 = rx * w // cols; x1 = max(x0 + 1, (rx + 1) * w // cols)
            y0 = ry * h // rows; y1 = max(y0 + 1, (ry + 1) * h // rows)
            s = 0; n = 0
            for y in range(y0, y1, max(1, (y1 - y0) // 5)):
                for x in range(x0, x1, max(1, (x1 - x0) // 5)):
                    s += px[y * w + x]; n += 1
            v = s / max(n, 1)
            line += chars[min(len(chars) - 1, int((255 - v) / 256 * len(chars)))]
        print(line)
for n in ["shot-shelf", "shot-settings", "shot-exit-dialog"]:
    w, h, px = read_pgm(base + n + ".pgm")
    mean = sum(px) / len(px)
    dark = sum(1 for v in px if v < 128) / len(px)
    print(n, w, h, "mean=%.1f dark_ratio=%.3f" % (mean, dark))
w, h, px = read_pgm(base + "shot-shelf.pgm")
print("== shelf ascii ==")
ascii_art(w, h, px, 64)
