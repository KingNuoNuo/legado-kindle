
from PIL import Image
im = Image.open(r"D:/deepseek/legado-kindle/design/history_2026_mockup.png")
w, h = im.size
cols, rows = 96, 48
small = im.resize((cols, rows))
px = small.load()
chars = " .:-=+*#%@"
for y in range(rows):
    line = ""
    for x in range(cols):
        v = px[x, y]
        line += chars[min(9, int((255 - v) / 256 * 10))]
    print(line)
