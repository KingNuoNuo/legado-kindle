
# -*- coding: utf-8 -*-
from PIL import Image, ImageDraw, ImageFont

W, H = 1272, 1696
INK, INK2, MUTED, MUTED_SOFT = 0, 34, 102, 85
BORDER, BORDER_SOFT, SURF, SUNK, SHADOW = 153, 187, 238, 221, 204
BG = 255

UI_PATH = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/fonts/AlibabaPuHuiTi-3-55-Regular.ttf"
TITLE_PATH = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/fonts/LXGWWenKai-Regular.ttf"
SERIF_PATH = r"C:/Windows/Fonts/georgia.ttf"

_fonts = {}
def F(path, size):
    k = (path, size)
    if k not in _fonts:
        _fonts[k] = ImageFont.truetype(path, size)
    return _fonts[k]

img = Image.new("L", (W, H), BG)
d = ImageDraw.Draw(img)
warn = []

def text(x, y, s, path, size, color, anchor="la", limit=None):
    f = F(path, size)
    d.text((x, y), s, font=f, fill=color, anchor=anchor)
    w = d.textlength(s, font=f)
    if limit is not None:
        x0 = x if anchor[0] == "l" else (x - w if anchor[0] == "r" else x - w / 2)
        if x0 + w > limit:
            warn.append(f"OVERFLOW {s!r} x={x0:.0f} end={x0+w:.0f} limit={limit}")
    return w

def tracked(x, y, s, path, size, color, track=3, limit=None, anchor="l"):
    f = F(path, size)
    cx = x
    if anchor == "r":
        total = sum(d.textlength(ch, font=f) for ch in s) + track * max(0, len(s) - 1)
        cx = x - total
    for ch in s:
        d.text((cx, y), ch, font=f, fill=color)
        cx += d.textlength(ch, font=f) + track
    if limit is not None and cx - track > limit:
        warn.append(f"OVERFLOW(tracked) {s!r} end={cx:.0f} limit={limit}")

def hline(x0, x1, y, color, w=1):
    d.rectangle([x0, y, x1, y + w - 1], fill=color)

def vline(x, y0, y1, color, w=1):
    d.rectangle([x, y0, x + w - 1, y1], fill=color)

def dashed(x0, x1, y, color, w=2, dash=10, gap=6):
    x = x0
    while x < x1:
        d.rectangle([x, y, min(x + dash, x1), y + w - 1], fill=color)
        x += dash + gap

# ================= Header =================
d.line([(86, 36), (64, 48), (86, 60)], fill=INK, width=5, joint="curve")
text(120, 18, "阅读统计", UI_PATH, 44, INK)
text(1224, 28, "2026 · 第 51 周", UI_PATH, 24, MUTED_SOFT, anchor="ra")
hline(0, W, 93, BORDER_SOFT, 3)

# ================= Year band =================
tracked(48, 112, "YEAR IN REVIEW", UI_PATH, 18, MUTED, track=5)
text(42, 132, "2026", SERIF_PATH, 126, INK)
for ch, bx in [("‹", 352), ("›", 424)]:
    d.rounded_rectangle([bx, 164, bx + 56, 220], radius=8, outline=BORDER_SOFT, width=2)
    text(bx + 28, 166, ch, SERIF_PATH, 36, INK, anchor="ma")
tracked(352, 230, "切换年份", UI_PATH, 18, MUTED, track=1)

vline(792, 118, 244, BORDER_SOFT, 1)
vline(1016, 118, 244, BORDER_SOFT, 1)
stats = [
    (560, "阅读时长", "75 小时 22 分", "阅读日 67 天"),
    (812, "阅读字数", "186.4 万字", "日均 2.8 万字"),
    (1032, "阅读速度", "412 字/分", "连续阅读 5 天"),
]
for x, label, val, sub in stats:
    tracked(x, 116, label, UI_PATH, 18, MUTED, track=2)
    text(x, 148, val, UI_PATH, 36, INK, limit=1224)
    text(x, 206, sub, UI_PATH, 18, MUTED_SOFT)

hline(0, W, 254, INK2, 3)
hline(0, W, 260, BORDER, 1)

# ================= Monthly chart =================
text(48, 282, "月度节奏", UI_PATH, 26, INK)
tracked(200, 290, "MONTHLY RHYTHM", UI_PATH, 15, MUTED_SOFT, track=3)

# legend (right aligned)
lx = 1224
w_ = text(lx, 288, "月均 6 小时 17 分", UI_PATH, 18, MUTED, anchor="ra")
dashed(lx - w_ - 44, lx - w_ - 10, 300, BORDER, 2, 8, 4)
lx = lx - w_ - 56
w_ = text(lx, 288, "字数", UI_PATH, 18, MUTED, anchor="ra")
d.rectangle([lx - w_ - 28, 290, lx - w_ - 12, 306], fill=SHADOW)
lx = lx - w_ - 40
w_ = text(lx, 288, "时长", UI_PATH, 18, MUTED, anchor="ra")
d.rectangle([lx - w_ - 28, 290, lx - w_ - 12, 306], fill=INK2)

BASE = 512
CH = 150
months_min = [298, 252, 341, 316, 372, 398, 355, 288, 329, 384, 360, 829]
months_word = [11.2, 9.6, 13.1, 12.4, 14.6, 15.8, 14.2, 11.5, 13.3, 15.2, 14.1, 41.4]
max_min, max_word = max(months_min), max(months_word)
avg_y = BASE - int((sum(months_min) / 12.0) / max_min * CH)
dashed(60, 1212, avg_y, BORDER, 2, 10, 6)
for i in range(12):
    x0 = 60 + i * 96
    h1 = max(2, int(months_min[i] / max_min * CH))
    h2 = max(2, int(months_word[i] / max_word * CH))
    d.rectangle([x0 + 26, BASE - h1, x0 + 26 + 15, BASE - 1], fill=INK2)
    d.rectangle([x0 + 48, BASE - h2, x0 + 48 + 15, BASE - 1], fill=SHADOW)
    col = INK if i == 11 else MUTED
    text(x0 + 45, 520, str(i + 1), UI_PATH, 18, col, anchor="ma")
hline(60, 1212, BASE, BORDER, 2)
hline(60 + 11 * 96 + 32, 60 + 11 * 96 + 60, 546, INK, 2)
hline(48, 1224, 566, SUNK, 1)

# ================= Lower: calendar + day detail =================
vline(660, 580, 1420, SHADOW, 1)

# ---- left: calendar ----
text(42, 568, "12", SERIF_PATH, 54, INK)
text(112, 592, "月", UI_PATH, 24, INK)
tracked(152, 606, "DECEMBER", UI_PATH, 15, MUTED_SOFT, track=4)
text(640, 588, "13 天 · 13 小时 49 分 · 41.4 万字", UI_PATH, 20, MUTED, anchor="ra")
for c, wd in enumerate("一二三四五六日"):
    text(48 + c * 84 + 39, 654, wd, UI_PATH, 18, MUTED_SOFT, anchor="ma")

# December 2026: Dec 1 is Tuesday
day_min = {1: 32, 3: 45, 4: 58, 5: 20, 7: 65, 9: 41, 11: 77, 12: 95, 14: 47, 15: 102, 16: 54, 17: 105, 18: 88}
def level_fill(m):
    if m <= 0: return 255
    if m < 20: return 238
    if m < 40: return 221
    if m < 60: return 187
    if m < 90: return 153
    if m < 120: return 102
    return 34

GY, CELL, GAP = 684, 78, 6
for day in range(1, 32):
    idx = day  # Dec 1 Tue => col 1
    col, row = idx % 7, idx // 7
    x = 48 + col * (CELL + GAP)
    y = GY + row * (CELL + GAP)
    m = day_min.get(day, 0)
    fill = level_fill(m)
    if fill == 255:
        d.rounded_rectangle([x, y, x + CELL - 1, y + CELL - 1], radius=8, outline=(SUNK if day <= 18 else 238), width=2)
        tc = MUTED_SOFT if day <= 18 else BORDER_SOFT
    else:
        d.rounded_rectangle([x, y, x + CELL - 1, y + CELL - 1], radius=8, fill=fill)
        tc = 255 if fill <= 102 else INK
    text(x + 10, y + 6, str(day), SERIF_PATH, 24, tc)
    if day == 18:
        d.rounded_rectangle([x - 3, y - 3, x + CELL + 2, y + CELL + 2], radius=10, outline=INK, width=3)

# legend
text(48, 1122, "少", UI_PATH, 16, MUTED)
for i, f in enumerate([255, 238, 221, 187, 153, 102, 34]):
    sx = 86 + i * 24
    if f == 255:
        d.rectangle([sx, 1126, sx + 17, 1143], outline=SUNK, width=2)
    else:
        d.rectangle([sx, 1126, sx + 17, 1143], fill=f)
text(86 + 7 * 24 + 4, 1122, "多", UI_PATH, 16, MUTED)
text(630, 1122, "本月阅读 13 天", UI_PATH, 16, MUTED_SOFT, anchor="ra")

# month highlights
tracked(48, 1178, "MONTH HIGHLIGHTS", UI_PATH, 15, MUTED, track=3)
hl = [("最长一日", "12/17 · 1 小时 45 分"), ("最多字数", "12/17 · 3.4 万字"), ("最常读", "夜航西飞 · 2 小时 01 分")]
for i, (lab, val) in enumerate(hl):
    ry = 1212 + i * 72
    text(48, ry, lab, UI_PATH, 18, MUTED)
    text(210, ry - 4, val, UI_PATH, 24, INK, limit=630)
    hline(48, 630, ry + 58, SUNK, 1)

# ---- right: day detail ----
text(676, 566, "18", SERIF_PATH, 60, INK)
text(752, 590, "12 月 · 周五", UI_PATH, 22, MUTED)
text(1224, 590, "今天", UI_PATH, 18, MUTED, anchor="ra")
hline(676, 1224, 648, SUNK, 1)

tracked(680, 664, "时长", UI_PATH, 16, MUTED, track=2)
text(680, 688, "1 小时 28 分", UI_PATH, 34, INK, limit=940)
vline(944, 664, 760, SUNK, 1)
tracked(968, 664, "字数", UI_PATH, 16, MUTED, track=2)
text(968, 688, "2.9 万字", UI_PATH, 34, INK, limit=1224)
text(680, 742, "3 次阅读 · 3 本书 · 约 330 字/分", UI_PATH, 18, MUTED_SOFT)

tracked(680, 800, "当日书目", UI_PATH, 18, MUTED, track=2)
text(1224, 800, "按阅读时长", UI_PATH, 16, MUTED_SOFT, anchor="ra")
books = [("夜航西飞", "柏瑞尔·马卡姆", 34, "34 分 · 1.2 万字"), ("置身事内", "兰小欢", 29, "29 分 · 0.9 万字"), ("潮汐图", "林棹", 25, "25 分 · 0.8 万字")]
for i, (bk, au, mins, right) in enumerate(books):
    ry = 836 + i * 70
    tw = text(680, ry, bk, TITLE_PATH, 26, INK)
    text(680 + tw + 12, ry + 8, au, UI_PATH, 18, MUTED_SOFT)
    text(1224, ry + 4, right, UI_PATH, 20, INK2, anchor="ra")
    d.rectangle([680, ry + 44, 680 + 544 - 1, ry + 47], fill=SUNK)
    d.rectangle([680, ry + 44, 680 + int(544 * mins / 88.0) - 1, ry + 47], fill=INK2)
    hline(680, 1224, ry + 64, SUNK, 1)

tracked(680, 1060, "时段分布", UI_PATH, 18, MUTED, track=2)
text(1224, 1060, "0–24 时", UI_PATH, 16, MUTED_SOFT, anchor="ra")
hours = {8: 29, 12: 25, 21: 34}
HOUR_BASE = 1200
for h in range(24):
    hx = 680 + h * 22
    m = hours.get(h, 0)
    if m > 0:
        hh = int(m / 40.0 * 80)
        d.rectangle([hx, HOUR_BASE - hh, hx + 17, HOUR_BASE - 1], fill=(INK if h == 21 else INK2))
    else:
        d.rectangle([hx, HOUR_BASE - 3, hx + 17, HOUR_BASE - 1], fill=SUNK)
hline(676, 1224, HOUR_BASE, BORDER, 2)
for h, anchor in [(0, "la"), (6, "ma"), (12, "ma"), (18, "ma"), (24, "ra")]:
    xx = 680 + h * 22 + (0 if h in (0, 24) else 9)
    text(xx, 1210, str(h), UI_PATH, 16, MUTED_SOFT, anchor=anchor)

tracked(680, 1264, "连续阅读", UI_PATH, 18, MUTED, track=2)
text(680, 1290, "5 天", UI_PATH, 34, INK)
streak = [20, 0, 65, 0, 41, 0, 77, 95, 0, 47, 102, 54, 105, 88]
for i, m in enumerate(streak):
    sx = 820 + i * 25
    if m > 0:
        d.rectangle([sx, 1296, sx + 19, 1315], fill=INK2)
    else:
        d.rectangle([sx, 1296, sx + 19, 1315], fill=SUNK)
text(820, 1324, "12/05 – 12/18", UI_PATH, 15, MUTED_SOFT)

# ================= Bottom bar =================
hline(0, W, 1494, BORDER_SOFT, 3)
text(42, 1514, "12/18", SERIF_PATH, 56, INK)
text(48, 1584, "第 51 周 · 周五", UI_PATH, 18, MUTED)

def pill(x, y, w, h, label, size=28):
    d.rounded_rectangle([x, y, x + w - 1, y + h - 1], radius=12, outline=BORDER, width=2)
    text(x + w / 2, y + (h - size) / 2 - 2, label, UI_PATH, size, INK, anchor="ma")

pill(548, 1540, 244, 76, "‹ 上一日")
pill(808, 1540, 244, 76, "下一日 ›")
pill(1068, 1540, 156, 76, "返回")

out = r"D:/deepseek/legado-kindle/design/reading_stats_2026_mockup.png"
img.save(out)
print("saved", out, img.size, img.mode)
for w_ in warn:
    print(w_)
