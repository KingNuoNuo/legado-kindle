
from PIL import Image, ImageFont
UI = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/fonts/AlibabaPuHuiTi-3-55-Regular.ttf"
def w(s, t): return ImageFont.truetype(UI, s).getlength(t)
print("stat1", w(36,"75 小时 22 分"), 560 + w(36,"75 小时 22 分"), "div 792")
print("stat2", w(36,"186.4 万字"), 812 + w(36,"186.4 万字"), "div 1016")
print("stat3", w(36,"412 字/分"), 1032 + w(36,"412 字/分"))
print("month sum", w(20,"13 天 · 13 小时 49 分 · 41.4 万字"), 640 - w(20,"13 天 · 13 小时 49 分 · 41.4 万字"))
im = Image.open(r"D:/deepseek/legado-kindle/design/reading_stats_2026_mockup.png")
cols, rows = 96, 48
sm = im.resize((cols, rows)); px = sm.load(); chars = " .:-=+*#%@"
for y in range(rows):
    print("".join(chars[min(9, int((255 - px[x, y]) / 256 * 10))] for x in range(cols)))
