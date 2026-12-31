#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""可爱风在读版式 v5 设计稿（1272×1696，1.36 档）
参照 v4 设计稿重排：问候区双胶囊、在读主卡（丝带/书脊封面/进度条豆芽/伴读小猫/胶囊按钮）、
数据三列小卡（左上标题、右上箭头、左图标右数值）、横向三列最近阅读卡、邮票边每日书签卡。
顶部「在读/书库」页签与底部导航栏保留应用原有样式（从现有真机截图截取）。
"""
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageOps
import math, os, sys

VARIANT = sys.argv[1] if len(sys.argv) > 1 else 'night'
W, H = 1272, 1696
S = 2
INK = 17
GRAY = 68
MUTED = 110
LINE = 204
SOFT = 236
FONT_PATH = os.path.join(os.path.dirname(__file__), '..', 'legado-kindle-rs', 'kpm', 'legado-kindle', 'assets', 'ui-font.ttf')
ASSETS = os.path.join(os.path.dirname(__file__), 'cute_home_v5_assets')

img = Image.new('L', (W * S, H * S), 255)
d = ImageDraw.Draw(img)

def P(v): return int(round(v * S))
def F(sz): return ImageFont.truetype(FONT_PATH, int(round(sz * S)))

def text(x, y, s, sz, fill=INK, anchor='lm', bold=False, fit_w=None):
    f = F(sz)
    if fit_w is not None:
        while f.getlength(s) > fit_w * S and sz > 8:
            sz -= 1
            f = F(sz)
    sw = P(0.6) if bold else 0
    d.text((P(x), P(y)), s, font=f, fill=fill, anchor=anchor, stroke_width=sw, stroke_fill=fill)
    return f.getlength(s) / S

def tw(s, sz):
    return F(sz).getlength(s) / S

def rrect(x, y, w, h, r, fill=255, outline=None, width=2.4):
    d.rounded_rectangle([P(x), P(y), P(x + w), P(y + h)], radius=P(r), fill=fill, outline=outline, width=max(1, P(width)))

def line(pts, width=2.4, fill=INK, caps=True):
    sp = [(P(x), P(y)) for x, y in pts]
    w = max(1, P(width))
    d.line(sp, fill=fill, width=w, joint='curve')
    if caps:
        rr = w / 2
        for x, y in (sp[0], sp[-1]):
            d.ellipse([x - rr, y - rr, x + rr, y + rr], fill=fill)

def cubic(p0, p1, p2, p3, n=18):
    out = []
    for i in range(1, n + 1):
        t = i / n; u = 1 - t
        out.append((u*u*u*p0[0] + 3*u*u*t*p1[0] + 3*u*t*t*p2[0] + t*t*t*p3[0],
                    u*u*u*p0[1] + 3*u*u*t*p1[1] + 3*u*t*t*p2[1] + t*t*t*p3[1]))
    return out

def quad(p0, p1, p2, n=12):
    out = []
    for i in range(1, n + 1):
        t = i / n; u = 1 - t
        out.append((u*u*p0[0] + 2*u*t*p1[0] + t*t*p2[0],
                    u*u*p0[1] + 2*u*t*p1[1] + t*t*p2[1]))
    return out

def poly(pts, fill=None, outline=None, width=2.4):
    sp = [(P(x), P(y)) for x, y in pts]
    if fill is not None:
        d.polygon(sp, fill=fill)
    if outline is not None:
        line(list(pts) + [pts[0]], width, outline, caps=False)

def circle(cx, cy, r, fill=255, outline=None, width=2.4):
    d.ellipse([P(cx - r), P(cy - r), P(cx + r), P(cy + r)], fill=fill, outline=outline, width=max(1, P(width)) if outline else 0)

def arc(cx, cy, r, a0, a1, width=2.4, fill=INK):
    d.arc([P(cx - r), P(cy - r), P(cx + r), P(cy + r)], a0, a1, fill=fill, width=max(1, P(width)))

# ---------- 图标 ----------
def icon_book_open(cx, cy, s, fill=255, color=INK):
    h = s * 0.5; w = s * 0.52
    left = [(cx, cy - h * 0.62)]
    left += [(cx - w * t, cy - h * 0.72 - 2 * (1 - t) * 0) for t in [0.2, 0.5, 0.8, 1.0]]
    left = [(cx, cy - h * 0.62), (cx - w * 0.5, cy - h * 0.78), (cx - w, cy - h * 0.62),
            (cx - w, cy + h * 0.62), (cx - w * 0.5, cy + h * 0.52), (cx, cy + h * 0.8)]
    right = [(cx, cy - h * 0.62), (cx + w * 0.5, cy - h * 0.78), (cx + w, cy - h * 0.62),
             (cx + w, cy + h * 0.62), (cx + w * 0.5, cy + h * 0.52), (cx, cy + h * 0.8)]
    poly(left, fill=fill, outline=color, width=2.2)
    poly(right, fill=fill, outline=color, width=2.2)
    line([(cx, cy - h * 0.62), (cx, cy + h * 0.8)], 2.2, color)

def icon_book_stack(cx, cy, s, color=INK):
    w = s * 0.9; h = s * 0.2
    for i, (dy, fillc) in enumerate([(s * 0.22, 236), (0, 255), (-s * 0.22, 232)]):
        rrect(cx - w / 2 + (i % 2) * 4, cy + dy - h / 2, w - (i % 2) * 8, h, h * 0.35, fill=fillc, outline=color, width=2.0)
        line([(cx - w / 2 + 10, cy + dy), (cx + w / 2 - 12, cy + dy)], 1.4, 150)

def icon_sparkle(cx, cy, s, fill=INK):
    r = s * 0.5; k = s * 0.13
    pts = [(cx, cy - r), (cx + k, cy - k), (cx + r, cy), (cx + k, cy + k), (cx, cy + r), (cx - k, cy + k), (cx - r, cy), (cx - k, cy - k)]
    d.polygon([(P(x), P(y)) for x, y in pts], fill=fill)

def icon_arrow(cx, cy, s, color=INK):
    line([(cx - s * 0.42, cy), (cx + s * 0.40, cy)], 2.4, color)
    line([(cx + s * 0.18, cy - s * 0.20), (cx + s * 0.40, cy), (cx + s * 0.18, cy + s * 0.20)], 2.4, color)

def icon_play(cx, cy, s, fill=255):
    pts = [(cx - s * 0.32, cy - s * 0.44), (cx + s * 0.46, cy), (cx - s * 0.32, cy + s * 0.44)]
    d.polygon([(P(x), P(y)) for x, y in pts], fill=fill)

def icon_pencil(cx, cy, s, color=INK):
    pts = [(cx + s * 0.18, cy - s * 0.46), (cx + s * 0.46, cy - s * 0.18), (cx - s * 0.12, cy + s * 0.40),
           (cx - s * 0.46, cy + s * 0.46), (cx - s * 0.40, cy + s * 0.12)]
    poly(pts, fill=255, outline=color, width=2.0)
    line([(cx + s * 0.14, cy - s * 0.40), (cx + s * 0.40, cy - s * 0.14)], 1.8, color)

def icon_bookmark(cx, cy, w, h, fill=232, color=INK, width=2.4):
    pts = [(cx - w / 2, cy - h / 2), (cx + w / 2, cy - h / 2), (cx + w / 2, cy + h / 2),
           (cx, cy + h / 2 - h * 0.20), (cx - w / 2, cy + h / 2)]
    poly(pts, fill=fill, outline=color, width=width)

def icon_refresh(cx, cy, s, color=INK):
    arc(cx, cy, s * 0.32, -40, 230, 2.4, color)
    # 箭头
    a = math.radians(-40)
    ex, ey = cx + s * 0.32 * math.cos(a), cy + s * 0.32 * math.sin(a)
    line([(ex - s * 0.20, ey - s * 0.02), (ex, ey), (ex + s * 0.02, ey - s * 0.22)], 2.4, color)

def icon_heart(cx, cy, s, fill=255, color=INK):
    pts = [(cx, cy + s * 0.42)]
    pts += cubic((cx, cy + s * 0.42), (cx, cy + s * 0.42), (cx - s * 0.48, cy + s * 0.10), (cx - s * 0.48, cy - s * 0.18))
    pts += cubic((cx - s * 0.48, cy - s * 0.18), (cx - s * 0.48, cy - s * 0.42), (cx - s * 0.26, cy - s * 0.52), (cx - s * 0.10, cy - s * 0.42))
    pts += cubic((cx - s * 0.10, cy - s * 0.42), (cx - s * 0.02, cy - s * 0.38), (cx, cy - s * 0.28), (cx, cy - s * 0.28))
    pts += cubic((cx, cy - s * 0.28), (cx, cy - s * 0.28), (cx + s * 0.02, cy - s * 0.38), (cx + s * 0.10, cy - s * 0.42))
    pts += cubic((cx + s * 0.10, cy - s * 0.42), (cx + s * 0.26, cy - s * 0.52), (cx + s * 0.48, cy - s * 0.42), (cx + s * 0.48, cy - s * 0.18))
    pts += cubic((cx + s * 0.48, cy - s * 0.18), (cx + s * 0.48, cy + s * 0.10), (cx, cy + s * 0.42), (cx, cy + s * 0.42))
    poly(pts, fill=fill, outline=color, width=2.2)

def icon_teacup(cx, cy, s, color=INK):
    for x0 in (-s * 0.20, 0, s * 0.20):
        p = [(cx + x0, cy - s * 0.12)]
        p += [((cx + x0 - s * 0.14 * t + s * 0.10 * t * t), (cy - s * 0.12 - s * 0.44 * t)) for t in [0.25, 0.5, 0.75, 1.0]]
        line(p, 2.0, color)
    rrect(cx - s * 0.44, cy - s * 0.08, s * 0.72, s * 0.60, s * 0.18, fill=244, outline=color, width=2.2)
    arc(cx + s * 0.30, cy + s * 0.18, s * 0.18, -80, 80, 2.2, color)
    d.ellipse([P(cx - s * 0.40), P(cy - s * 0.14), P(cx + s * 0.24), P(cy + s * 0.02)], fill=232, outline=color, width=P(2.0))

def icon_sprout(cx, cy, s, color=INK):
    line([(cx, cy + s * 0.44), (cx, cy - s * 0.02)], 2.4, color)
    lf = [(cx, cy + s * 0.12)]
    lf += cubic((cx, cy + s * 0.12), (cx, cy - s * 0.18), (cx - s * 0.38, cy - s * 0.28), (cx - s * 0.48, cy - s * 0.20))
    lf += cubic((cx - s * 0.48, cy - s * 0.20), (cx - s * 0.46, cy + s * 0.10), (cx - s * 0.28, cy + s * 0.26), (cx, cy + s * 0.12))
    poly(lf, fill=232, outline=color, width=2.2)
    rf = [(cx, cy + s * 0.02)]
    rf += cubic((cx, cy + s * 0.02), (cx, cy - s * 0.26), (cx + s * 0.36, cy - s * 0.38), (cx + s * 0.50, cy - s * 0.28))
    rf += cubic((cx + s * 0.50, cy - s * 0.28), (cx + s * 0.48, cy - s * 0.02), (cx + s * 0.28, cy + s * 0.14), (cx, cy + s * 0.02))
    poly(rf, fill=255, outline=color, width=2.2)
    line([(cx - s * 0.24, cy + s * 0.48), (cx + s * 0.24, cy + s * 0.48)], 2.4, color)

# ---------- 顶部原有页签（保持应用原样：截取现有真机界面顶部 100px） ----------
cur = Image.open(os.path.join(ASSETS, 'shelf_current.png')).convert('L')
top_strip = cur.crop((0, 0, W, 100)).resize((W * S, 100 * S), Image.LANCZOS)
img.paste(top_strip, (0, 0))
# 虚线分隔
y = 104
x = 56
while x < 1216:
    line([(x, y), (min(x + 12, 1216), y)], 1.8, 170, caps=False)
    x += 22

# ---------- 问候区 ----------
def paste_img(name, x, y, w, h):
    im = Image.open(os.path.join(ASSETS, name)).convert('L')
    im = im.resize((P(w), P(h)), Image.LANCZOS)
    img.paste(im, (P(x), P(y)))

GREETINGS = {
    'morning': ('bear_morning.png', '早上好呀，新的一天从读几页书开始！'),
    'noon': ('bear_noon.png', '中午好呀，午饭过后，读几页刚刚好！'),
    'afternoon': ('bear_afternoon.png', '下午好呀，阳光正好，一起读会儿书吧！'),
    'night': ('bear_night.png', '晚上好呀，今天也是读书的好天气！'),
}
bear_file, hello = GREETINGS[VARIANT]
paste_img(bear_file, 52, 116, 148, 148)
hw = text(214, 154, hello, 46, INK, 'lm', bold=True)
icon_book_open(214 + hw + 46, 154, 42, 255, INK)

def pill(x, cy, s, sz=28, h=48):
    w = tw(s, sz) + 40
    rrect(x, cy - h / 2, w, h, h / 2, fill=245, outline=120, width=2.2)
    text(x + 20, cy, s, sz, GRAY, 'lm')
    return x + w

nx = pill(214, 234, '12 月 31 日 · 周四')
pill(nx + 14, 234, '已读 10 天')

# ---------- 正在阅读主卡 ----------
hx, hy, hw_, hh = 56, 298, 1160, 460
rrect(hx, hy, hw_, hh, 26, fill=255, outline=INK, width=3.0)
# 书签丝带（右上角，挂在卡片上沿）
icon_bookmark(1156, 318, 38, 66, fill=224, color=INK, width=2.6)
# 标题行
icon_book_open(112, 340, 40, 255, INK)
text(144, 340, '正在阅读中…', 34, INK, 'lm', bold=True)
# 封面
def sample_cover(x, y, w, h, title, author, variant=0):
    rrect(x, y, w, h, 12, fill=248 if variant == 0 else 252, outline=INK, width=2.8)
    spine = max(10, int(w * 0.075))
    rrect(x + 2, y + 2, spine, h - 4, 6, fill=226, outline=INK, width=1.8)
    # 内框
    rrect(x + spine + 10, y + 12, w - spine - 20, h - 24, 6, fill=None if False else 255, outline=130, width=1.6)
    # 角花
    for sx in (x + spine + 12, x + w - 12):
        for sy in (y + 14, y + h - 14):
            icon_sparkle(sx, sy, 10, 150)
    # 书名（最多两行）
    cxm = x + spine + 10 + (w - spine - 20) / 2
    tsz = max(16, int(w * 0.20))
    if tw(title, tsz) > (w - spine - 28):
        tsz = int(tsz * (w - spine - 28) / max(1, tw(title, tsz)))
    text(cxm, y + h * 0.42, title, tsz, INK, 'mm', bold=True)
    asz = max(11, int(w * 0.085))
    text(cxm, y + h * 0.66, author, asz, GRAY, 'mm')
    # 底部装饰线
    line([(x + spine + 18, y + h * 0.78), (x + w - 18, y + h * 0.78)], 1.4, 150)

sample_cover(88, 382, 204, 286, '红楼梦', '曹雪芹', 0)

# 文案
tx = 324
text(tx, 416, '红楼梦', 52, INK, 'lm', bold=True)
text(tx, 476, '作者：曹雪芹', 30, GRAY, 'lm')
text(tx, 534, '已读 43% · 读到第 7 回', 34, INK, 'lm', bold=True)
# 点状进度条 + 豆芽节点
bx0, bx1, by = tx, 972, 580
fill_x = bx0 + (bx1 - bx0) * 0.43
px_ = bx0
while px_ <= bx1:
    on = px_ <= fill_x
    circle(px_, by, 4.2 if on else 3.2, fill=INK if on else 178, outline=None)
    px_ += 17
icon_sprout(fill_x, by - 2, 42, INK)
text(tx, 620, '预计还需 2.5 小时读完', 28, GRAY, 'lm')
# 小猫
CATS = {'morning': 'cat_morning.png', 'noon': 'cat_noon.png', 'afternoon': 'cat_afternoon.png', 'night': 'cat_night.png'}
paste_img(CATS[VARIANT], 996, 402, 196, 196)

# 按钮行
def pill_btn(x, y, w, h, label, dark=False, icon=None, sz=32):
    rrect(x, y, w, h, h / 2, fill=INK if dark else 255, outline=INK, width=2.6)
    col = 255 if dark else INK
    lw = tw(label, sz)
    iw = 0 if icon is None else 34
    gap = 0 if icon is None else 10
    sx = x + (w - (lw + iw + gap)) / 2
    if icon == 'play': icon_play(sx + 12, y + h / 2, 26, col)
    elif icon == 'pencil': icon_pencil(sx + 14, y + h / 2, 26, col)
    elif icon == 'bookmark': icon_bookmark(sx + 12, y + h / 2, 20, 30, fill=236 if dark else 236, color=col, width=2.2)
    elif icon == 'refresh': icon_refresh(sx + 14, y + h / 2, 26, col)
    elif icon == 'heart': icon_heart(sx + 14, y + h / 2, 26, 255, col)
    text(sx + iw + gap, y + h / 2, label, sz, col, 'lm', bold=dark)

pill_btn(88, 678, 306, 68, '继续阅读', True, 'play', 32)
pill_btn(410, 678, 212, 68, '记笔记', False, 'pencil', 32)
pill_btn(638, 678, 184, 68, '书签', False, 'bookmark', 32)

# ---------- 三列数据小卡 ----------
stats = [
    ('今日阅读', '23 分钟', '目标 30 分', 'teacup'),
    ('连续打卡', '5 天连读', '加油保持', 'sprout'),
    ('本周进度', '3.2 小时', '已完成 60%', 'stack'),
]
sy, sh = 784, 150
cw, gap = 376, 16
for i, (label, val, sub, icon) in enumerate(stats):
    x = 56 + i * (cw + gap)
    rrect(x, sy, cw, sh, 20, fill=255, outline=INK, width=2.6)
    text(x + 24, sy + 32, label, 30, INK, 'lm', bold=True)
    icon_arrow(x + cw - 38, sy + 32, 30, GRAY)
    ix, iy = x + 52, sy + 94
    if icon == 'teacup': icon_teacup(ix, iy, 54)
    elif icon == 'sprout': icon_sprout(ix, iy, 54)
    else: icon_book_stack(ix, iy, 54)
    text(x + 96, sy + 82, val, 44, INK, 'lm', bold=True, fit_w=cw - 112)
    text(x + 96, sy + 122, sub, 28, GRAY, 'lm', fit_w=cw - 112)

# ---------- 书桌上的书 · 最近阅读 ----------
sec_cy = 990
icon_book_stack(78, sec_cy, 44, INK)
sw = text(112, sec_cy, '书桌上的书 · 最近阅读', 42, INK, 'lm', bold=True)
icon_sparkle(112 + sw + 22, sec_cy - 6, 22, INK)
icon_sparkle(112 + sw + 44, sec_cy + 8, 14, INK)
text(1216, sec_cy, '查看全部 (17) ›', 32, GRAY, 'rm')

books = [
    ('西游记', '吴承恩', 68, '第32回', 0),
    ('呐喊', '鲁迅', 15, '一件小事', 1),
    ('傲慢与偏见', '简·奥斯汀', 91, '第55章', 2),
]
ry, rh = 1030, 234
for i, (title, author, pct, chap, variant) in enumerate(books):
    x = 56 + i * (cw + gap)
    rrect(x, ry, cw, rh, 20, fill=255, outline=INK, width=2.6)
    sample_cover(x + 16, ry + 18, 122, 180, title, author, variant)
    tx2 = x + 152
    text(tx2, ry + 42, title, 34, INK, 'lm', bold=True, fit_w=cw - 168)
    text(tx2, ry + 84, author, 27, GRAY, 'lm', fit_w=cw - 168)
    text(tx2, ry + 122, f'已读 {pct}%', 29, INK, 'lm', bold=True)
    bw = cw - 168
    rrect(tx2, ry + 150, bw, 10, 5, fill=232, outline=None)
    rrect(tx2, ry + 150, max(12, int(bw * pct / 100)), 10, 5, fill=INK, outline=None)
    text(tx2, ry + 180, chap, 27, GRAY, 'lm', fit_w=cw - 168)

# ---------- 每日书签卡（邮票边） ----------
def scallop_rect(x, y, w, h, bump=26, depth=6):
    pts = []
    def add_edge(x0, y0, x1, y1, nx, ny):
        length = math.hypot(x1 - x0, y1 - y0)
        nb = max(1, int(round(length / bump)))
        for k in range(nb):
            for j in range(8):
                t = j / 8.0
                px = x0 + (x1 - x0) * (k + t) / nb
                py = y0 + (y1 - y0) * (k + t) / nb
                s = math.sin(math.pi * t)
                pts.append((px + nx * depth * s, py + ny * depth * s))
    add_edge(x, y, x + w, y, 0, -1)
    add_edge(x + w, y, x + w, y + h, 1, 0)
    add_edge(x + w, y + h, x, y + h, 0, 1)
    add_edge(x, y + h, x, y, -1, 0)
    line(pts + [pts[0]], 3.0, INK, caps=False)

qy, qh = 1292, 196
# 白色填充 + 波浪边
rrect(56, qy, 1160, qh, 10, fill=255, outline=None)
scallop_rect(60, qy, 1152, qh, 26, 5)
# 填充遮罩：先画白色底再画边框；这里用白色圆角遮住内部波纹（保持简洁）
rrect(58, qy + 2, 1156, qh - 4, 8, fill=255, outline=None)
# 重画外波浪边，并擦掉内侧重画导致的遮罩？改为直接绘制边框在最上层即可
# 先画底纹/内容，再画波浪边
icon_bookmark(1154, qy + 40, 38, 60, fill=224, color=INK, width=2.6)
text(88, qy + 30, '每日书签', 34, INK, 'lm', bold=True)
text(88, qy + 74, '「纸上得来终觉浅，绝知此事要躬行。」', 34, INK, 'lm', bold=True, fit_w=1040)
text(88, qy + 108, '—— 陆游《冬夜读书示子聿》', 26, GRAY, 'lm')
qbtn_y = qy + qh - 14 - 46
pill_btn(870, qbtn_y, 164, 46, '换一句', False, 'refresh', 24)
pill_btn(1048, qbtn_y, 140, 46, '收藏', False, 'heart', 24)

# 最后把波浪边描一遍（覆盖内容边缘）
scallop_rect(60, qy, 1152, qh, 26, 5)

# ---------- 底部导航（保留应用原样，截取现有真机界面底部 156px） ----------
bot_strip = cur.crop((0, 1540, W, 1696)).resize((W * S, 156 * S), Image.LANCZOS)
img.paste(bot_strip, (0, 1540 * S))

# ---------- 缩到 1272×1696 输出 ----------
out = img.resize((W, H), Image.LANCZOS)
out_path = os.path.join(os.path.dirname(__file__), f'cute_home_v5_{VARIANT}.png')
out.save(out_path, optimize=True)
if VARIANT == 'night':
    out.save(os.path.join(os.path.dirname(__file__), 'cute_home_v5.png'), optimize=True)
print('saved', out_path, out.size, os.path.getsize(out_path))
