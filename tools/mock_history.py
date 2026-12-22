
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
        x0 = x if anchor[0] == "l" else (x - w if anchor[0] == "r" else x - w/2)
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

# ---------------- Header ----------------
d.line([(86, 36), (64, 48), (86, 60)], fill=INK, width=5, joint="curve")
text(120, 18, "阅读历史", UI_PATH, 44, INK)
text(1224, 28, "128 次 · 42 小时 18 分", UI_PATH, 24, MUTED_SOFT, anchor="ra")
hline(0, W, 93, BORDER_SOFT, 3)

# ---------------- Year band ----------------
tracked(48, 114, "YEAR IN REVIEW", UI_PATH, 18, MUTED, track=5)
text(42, 134, "2026", SERIF_PATH, 126, INK)

for ch, bx in [("‹", 352), ("›", 424)]:
    d.rounded_rectangle([bx, 166, bx + 56, 222], radius=8, outline=BORDER_SOFT, width=2)
    text(bx + 28, 166 + 2, ch, SERIF_PATH, 36, INK, anchor="ma")
tracked(352, 232, "切换年份", UI_PATH, 18, MUTED, track=1)

vline(792, 120, 244, BORDER_SOFT, 1)
vline(1000, 120, 244, BORDER_SOFT, 1)
cols = [
    (560, "阅读时长", "42 小时 18 分", "日均 38 分钟"),
    (812, "阅读次数", "128 次", "67 个阅读日"),
    (1020, "在读书籍", "23 本", "在线 8 · 本地 15"),
]
for x, label, val, sub in cols:
    tracked(x, 118, label, UI_PATH, 18, MUTED, track=2)
    text(x, 150, val, UI_PATH, 36, INK)
    text(x, 208, sub, UI_PATH, 18, MUTED_SOFT)

hline(0, W, 270, INK2, 3)
hline(0, W, 278, BORDER, 1)

# ---------------- List ----------------
RAIL_R = 252
vline(RAIL_R, 300, 1480, SHADOW, 2)

text(42, 292, "12", SERIF_PATH, 62, INK)
text(132, 318, "月", UI_PATH, 24, INK)
tracked(48, 362, "DECEMBER", UI_PATH, 15, MUTED_SOFT, track=4)
text(1224, 314, "本月 13 次 · 6 小时 36 分 · 4 本书", UI_PATH, 22, MUTED, anchor="ra")
hline(48, 1224, 382, BORDER_SOFT, 2)

days = [
    ("18", "周五 · 今天 · 1h28m", 88, [
        ("21:04–21:38", "夜航西飞", "柏瑞尔·马卡姆", "34 分钟", "EPUB", "第 12 章 · 夜航", "约 1.2 万字"),
        ("12:40–13:05", "潮汐图", "林棹", "25 分钟", "TXT", "第 3 章 · 疍家", "约 0.8 万字"),
        ("08:12–08:41", "置身事内", "兰小欢", "29 分钟", "在线", "第 2 章 · 土地财政", "约 0.9 万字"),
    ]),
    ("17", "周四 · 1h45m", 105, [
        ("22:10–23:02", "夜航西飞", "柏瑞尔·马卡姆", "52 分钟", "EPUB", "第 11 章 · 向西北", "约 1.9 万字"),
        ("13:20–13:47", "窄门", "安德烈·纪德", "27 分钟", "EPUB", "第 5 章 · 阿莉莎", "约 0.7 万字"),
        ("07:50–08:16", "置身事内", "兰小欢", "26 分钟", "在线", "第 1 章 · 地方政府的权力", "约 0.8 万字"),
    ]),
    ("16", "周三 · 54m", 54, [
        ("21:33–22:05", "潮汐图", "林棹", "32 分钟", "TXT", "第 2 章 · 海皮", "约 1.0 万字"),
        ("12:15–12:37", "夜航西飞", "柏瑞尔·马卡姆", "22 分钟", "EPUB", "第 10 章 · 离开", "约 0.8 万字"),
    ]),
    ("15", "周二 · 1h42m", 102, [
        ("22:40–23:22", "窄门", "安德烈·纪德", "42 分钟", "EPUB", "第 4 章 · 春天", "约 1.1 万字"),
        ("18:05–18:30", "置身事内", "兰小欢", "25 分钟", "在线", "序章", "约 0.7 万字"),
        ("08:02–08:37", "夜航西飞", "柏瑞尔·马卡姆", "35 分钟", "EPUB", "第 9 章 · 邮件", "约 1.3 万字"),
    ]),
    ("14", "周日 · 47m", 47, [
        ("20:58–21:26", "潮汐图", "林棹", "28 分钟", "TXT", "第 1 章 · 雀仔", "约 0.9 万字"),
        ("10:12–10:31", "窄门", "安德烈·纪德", "19 分钟", "EPUB", "第 3 章 · 夜", "约 0.6 万字"),
    ]),
]

ROW_H = 80
y = 396
for di, (day, meta, minutes, rows) in enumerate(days):
    y0 = y
    if di == 0:
        d.ellipse([RAIL_R - 3, y0 + 21, RAIL_R + 7, y0 + 31], fill=INK)
    else:
        hline(RAIL_R, RAIL_R + 14, y0 + 26, INK2, 3)
    text(42, y0 - 10, day, SERIF_PATH, 60, INK)
    text(48, y0 + 54, meta, UI_PATH, 18, MUTED, limit=246)
    d.rectangle([48, y0 + 86, 48 + 96, y0 + 90], fill=SUNK)
    d.rectangle([48, y0 + 86, 48 + int(96 * minutes / 180.0), y0 + 90], fill=INK2)
    for i, (tm, book, author, dur, fmt, chap, chars) in enumerate(rows):
        ry = y0 + i * ROW_H
        text(282, ry + 8, tm, UI_PATH, 24, MUTED_SOFT, limit=440)
        tw = text(446, ry + 4, book, TITLE_PATH, 30, INK, limit=1000)
        text(446 + tw + 14, ry + 12, author, UI_PATH, 20, MUTED_SOFT, limit=1080)
        text(1224, ry + 8, dur, UI_PATH, 26, INK2, anchor="ra")
        tracked(282, ry + 48, fmt, UI_PATH, 15, MUTED_SOFT, track=2)
        text(446, ry + 44, chap, UI_PATH, 22, MUTED, limit=1080)
        text(1224, ry + 46, chars, UI_PATH, 20, MUTED_SOFT, anchor="ra")
        if i != len(rows) - 1:
            hline(282, 1224, ry + ROW_H - 1, SUNK, 1)
    y = y0 + len(rows) * ROW_H + 12

# ---------------- Bottom bar ----------------
hline(0, W, 1494, BORDER_SOFT, 3)
text(42, 1518, "02", SERIF_PATH, 68, INK)
text(152, 1556, "/ 09", UI_PATH, 26, MUTED)

def pill(x, y, w, h, label, size=28):
    d.rounded_rectangle([x, y, x + w - 1, y + h - 1], radius=12, outline=BORDER, width=2)
    text(x + w/2, y + (h - size)/2 - 2, label, UI_PATH, size, INK, anchor="ma")

pill(548, 1540, 244, 76, "‹ 上一页")
pill(808, 1540, 244, 76, "下一页 ›")
pill(1068, 1540, 156, 76, "返回")

out = r"D:/deepseek/legado-kindle/design/history_2026_mockup.png"
img.save(out)
print("saved", out, img.size, img.mode)
for w_ in warn:
    print(w_)
