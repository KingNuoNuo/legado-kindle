# -*- coding: utf-8 -*-
"""书架「在读」页顶部布局方案对比稿（现状 + 方案 A/B/C）。

运行：python design/shelf_top_schemes.py
输出：
  design/shelf_scheme_0_current.png  (1272x1696)
  design/shelf_scheme_a.png
  design/shelf_scheme_b.png
  design/shelf_scheme_c.png
  design/shelf_top_schemes.png       (2x2 对比总览)
字体：界面 HarmonyOS Sans SC，书名 霞鹜文楷。
"""
import os
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
W, H = 1272, 1696
INK = 0
MUTED = 96
MUTED_SOFT = 122
BORDER = 153
BORDER_SOFT = 187
SUNK = 221
SURF = 238

UI_PATH = r'D:/deepseek/legado-kindle/.mcode-work/fonts-harmony/HarmonyOS_SansSC_Regular.ttf'
if not os.path.isfile(UI_PATH):
    UI_PATH = r'C:/Windows/Fonts/NotoSansSC-VF.ttf'
KAI_PATH = os.path.join(ROOT, '.mcode-work', 'LXGW.ttf')
if not os.path.isfile(KAI_PATH):
    KAI_PATH = r'C:/Windows/Fonts/simsun.ttc'

_f = {}
def F(kind, size):
    path = UI_PATH if kind == 'ui' else KAI_PATH
    key = (path, size)
    if key not in _f:
        _f[key] = ImageFont.truetype(path, size)
    return _f[key]


def txt(d, x, cy, s, kind, size, color, anchor='lm'):
    f = F(kind, size)
    d.text((x, cy), s, font=f, fill=color, anchor=anchor)
    return d.textlength(s, font=f)


def rr(d, x, y, w, h, r, fill=None, outline=None, width=0):
    d.rounded_rectangle([x, y, x + w - 1, y + h - 1], radius=r, fill=fill, outline=outline, width=width)


BOOKS = [
    ('夜航西飞', '柏瑞尔·马卡姆', '43%', 43),
    ('百年孤独', '加西亚·马尔克斯', '18%', 18),
    ('人类简史', '尤瓦尔·赫拉利', '72%', 72),
    ('沉默的大多数', '王小波', '9%', 9),
    ('瓦尔登湖', '梭罗', '56%', 56),
    ('月亮与六便士', '毛姆', '31%', 31),
    ('三体', '刘慈欣', '84%', 84),
    ('小王子', '圣埃克苏佩里', '100%', 100),
]


def placeholder_cover(d, x, y, w, h, title, tile=None):
    rr(d, x, y, w, h, 4, fill=SURF, outline=BORDER_SOFT, width=2)
    ch = title[0]
    f = F('kai', int(min(w, h) * 0.42))
    d.text((x + w * 0.28, y + h * 0.40), ch, font=f, fill=SUNK, anchor='mm')
    if tile:
        f2 = F('ui', 20 if w >= 120 else 16)
        tw = d.textlength(tile, font=f2)
        tw = max(tw + 20, 50 if w >= 220 else 40)
        th = 32 if w >= 220 else (26 if w >= 100 else 20)
        margin = 10 if w >= 220 else 7
        bx, by = x + w - margin - tw, y + h - margin - th
        rr(d, bx, by, int(tw), th, 7, fill=255, outline=BORDER, width=2)
        d.text((bx + tw / 2, by + th / 2), tile, font=f2, fill=0, anchor='mm')


def draw_chips(d):
    cx = 56
    for label, on in [('在读', True), ('书库', False)]:
        tw = d.textlength(label, font=F('ui', 28))
        cw = int(tw + 56)
        if on:
            rr(d, cx, 30, cw, 64, 32, fill=0)
            txt(d, cx + cw / 2, 62, label, 'ui', 28, 255, 'mm')
        else:
            rr(d, cx, 30, cw, 64, 32, fill=SURF, outline=170, width=3)
            txt(d, cx + cw / 2, 62, label, 'ui', 28, 68, 'mm')
        cx += cw + 14


def draw_menu(d):
    x0, x1 = 1172, 1216
    for yy in (48, 62, 76):
        d.rectangle([x0, yy - 2, x1, yy + 1], fill=0)


def draw_hero(d, hy, hh):
    hx, hw = 56, 1160
    rr(d, hx, hy, hw, hh, 16, fill=SURF, outline=170, width=3)
    cover_top = hy + 16
    cover_h = hh - 32
    cover_w = int(round(cover_h * 118 / 166))
    title, author, pct_s, pct = BOOKS[0]
    rr(d, hx + 10, cover_top - 6, cover_w + 12, cover_h + 12, 12, fill=255)
    placeholder_cover(d, hx + 16, cover_top, cover_w, cover_h, title, 'EPUB')
    tx = hx + 10 + (cover_w + 12) + 20
    pbx, pb_h = hx + hw - 26 - 240, 62
    base_y = hy + hh - 26
    pby = base_y - pb_h
    text_w = (pbx - 26 - tx)
    # 按钮
    rr(d, pbx, pby, 240, pb_h, 31, fill=0)
    txt(d, pbx + 120, pby + 31, '▶  继续阅读', 'ui', 28, 255, 'mm')
    # 标题两行（文楷 32）
    lines = [title[:4], title[4:]] if len(title) > 4 else [title]
    ty = cover_top
    for line in lines:
        if line:
            txt(d, tx, ty + 20, line, 'kai', 32, 0, 'lm')
        ty += 40
    meta = f'{author} · 读至 第 12 章'
    foot = f'已读 {pct_s} · 共 27 章'
    foot_y = base_y - 16
    foot_sz = 26
    gap = 6
    bar_h = 8
    bar_y = foot_y - foot_sz // 2 - gap - bar_h
    meta_y = bar_y - gap - meta.__len__() * 0 - 18
    txt(d, tx, meta_y, meta, 'ui', 26, MUTED_SOFT, 'lm')
    d.rectangle([tx, bar_y, tx + text_w - 1, bar_y + bar_h - 1], fill=SUNK)
    d.rectangle([tx, bar_y, tx + int(text_w * pct / 100) - 1, bar_y + bar_h - 1], fill=INK)
    txt(d, tx, foot_y, foot, 'ui', 26, MUTED_SOFT, 'lm')
    return tx


def draw_card(d, x, y, idx):
    title, author, pct_s, pct = BOOKS[idx]
    cw, ch = 272, 548
    rr(d, x, y, cw, ch, 18, fill=SURF, outline=170, width=3)
    rr(d, x + 10, y + 10, 252, 407, 14, fill=255)
    placeholder_cover(d, x + 14, y + 14, 244, 399, title, 'EPUB')
    # 两行书名 28
    l1, l2 = (title[:5], title[5:]) if len(title) > 5 else (title, '')
    txt(d, x + 16, y + 443, l1, 'ui', 28, 0, 'lm')
    if l2:
        txt(d, x + 16, y + 481, l2, 'ui', 28, 0, 'lm')
    row_cy = y + 520
    txt(d, x + 16, row_cy, author, 'ui', 26, MUTED, 'lm')
    txt(d, x + cw - 16, row_cy, pct_s, 'ui', 26, 0, 'rm')
    d.rectangle([x + 16, y + 535, x + 16 + 239, y + 538], fill=SUNK)
    if pct:
        d.rectangle([x + 16, y + 535, x + 16 + int(240 * pct / 100), y + 538], fill=0)


def draw_grid(d, top, count=7):
    for i in range(count):
        col, row = i % 4, i // 4
        x = 56 + col * (272 + 24)
        y = top + row * 560
        draw_card(d, x, y, i + 1 if i + 1 < len(BOOKS) else 1)


def draw_nav(d):
    d.rectangle([0, 1540, W - 1, 1542], fill=170)
    d.rectangle([0, 1543, W - 1, H - 1], fill=SURF)
    labels = ['书架', '发现', '搜索', '我的']
    w = W // 4
    for i, lab in enumerate(labels):
        cx = i * w + w // 2
        if i == 0:
            rr(d, cx - 80, 1570, 160, 112, 30, fill=255)
        # 简化图标：方块/圆/三角/圆角
        c = 0 if i == 0 else MUTED
        if i == 0:
            rr(d, cx - 23, 1592, 46, 46, 8, fill=c)
        elif i == 1:
            d.ellipse([cx - 23, 1592, cx + 23, 1638], outline=c, width=5)
        elif i == 2:
            d.ellipse([cx - 22, 1592, cx + 14, 1628], outline=c, width=5)
            d.line([cx + 8, 1626, cx + 24, 1642], fill=c, width=6)
        else:
            d.ellipse([cx - 14, 1590, cx + 14, 1618], outline=c, width=5)
            d.arc([cx - 26, 1616, cx + 26, 1668], 200, 340, fill=c, width=5)
        txt(d, cx, 1668, lab, 'ui', 28, c, 'mm')


def draw_page_num(d, x_right, cy, color=MUTED_SOFT):
    txt(d, x_right, cy, '1/2', 'ui', 28, color, 'rm')


def base_screen():
    im = Image.new('L', (W, H), 255)
    d = ImageDraw.Draw(im)
    draw_chips(d)
    draw_menu(d)
    draw_nav(d)
    return im, d


def scheme_current():
    im, d = base_screen()
    draw_hero(d, 118, 224)
    cy = (118 + 224 + 424) // 2
    txt(d, 56, cy, '最近阅读', 'ui', 40, 0, 'lm')
    draw_page_num(d, W - 56, cy)
    draw_grid(d, 424)
    return im


def scheme_a():
    im, d = base_screen()
    draw_hero(d, 118, 282)
    draw_page_num(d, 1216 - 44 - 20, 62)
    draw_grid(d, 424)
    return im


def scheme_b():
    im, d = base_screen()
    draw_hero(d, 118, 224)
    cy = 396
    txt(d, 56, cy, '全部在读 · 共 11 本', 'ui', 26, MUTED, 'lm')
    draw_page_num(d, W - 56, cy)
    draw_grid(d, 424)
    return im


def scheme_c():
    im, d = base_screen()
    # 顶栏右侧排序胶囊（在菜单左侧）
    label = '最近阅读 ▾'
    tw = d.textlength(label, font=F('ui', 26))
    pw = int(tw + 36)
    px = 1172 - 20 - pw
    rr(d, px, 38, pw, 48, 24, fill=255, outline=BORDER_SOFT, width=2)
    txt(d, px + pw / 2, 62, label, 'ui', 26, INK, 'mm')
    draw_hero(d, 118, 282)
    draw_grid(d, 424)
    return im


def main():
    outs = [
        ('shelf_scheme_0_current.png', scheme_current(), '现状'),
        ('shelf_scheme_a.png', scheme_a(), '方案 A：去标题 · hero 加高'),
        ('shelf_scheme_b.png', scheme_b(), '方案 B：标题弱化为「全部在读」'),
        ('shelf_scheme_c.png', scheme_c(), '方案 C：标题移到顶栏作排序入口'),
    ]
    for fn, im, _ in outs:
        p = os.path.join(ROOT, 'design', fn)
        im.save(p)
        print('wrote', p)
    # 2x2 对比总览
    sc = 0.5
    tw, th = int(W * sc), int(H * sc)
    pad, lab_h = 28, 54
    canvas = Image.new('L', (pad * 3 + tw * 2, pad * 3 + (th + lab_h) * 2), 250)
    dc = ImageDraw.Draw(canvas)
    for i, (_, im, label) in enumerate(outs):
        col, row = i % 2, i // 2
        x = pad + col * (tw + pad)
        y = pad + row * (th + lab_h + pad)
        txt(dc, x, y + lab_h / 2, label, 'ui', 30, 0, 'lm')
        canvas.paste(im.resize((tw, th), Image.LANCZOS), (x, y + lab_h))
    p = os.path.join(ROOT, 'design', 'shelf_top_schemes.png')
    canvas.save(p)
    print('wrote', p)


if __name__ == '__main__':
    main()
