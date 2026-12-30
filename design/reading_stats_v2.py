# -*- coding: utf-8 -*-
"""阅读统计 V2 设计稿：年度总览 + 当日明细 两屏。

运行：python design/reading_stats_v2.py
输出：
  design/reading_stats_v2_overview.png  (1272x1696)
  design/reading_stats_v2_day.png       (1272x1696)
字体：界面 HarmonyOS Sans SC（当前 UI 字体）/ 大数字 Georgia / 书名 霞鹜文楷。
"""
import os
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
W, H = 1272, 1696
INK, INK2 = 0, 34
MUTED, MUTED_SOFT = 96, 122
BORDER, BORDER_SOFT, SUNK, SURF = 153, 187, 221, 238
BG = 255

UI_PATH = os.path.join(ROOT, '.mcode-work', 'fonts-harmony', 'HarmonyOS_SansSC_Regular.ttf')
if not os.path.isfile(UI_PATH):
    UI_PATH = os.path.join(ROOT, 'kindle-legado-0.7.1', 'fonts', 'AlibabaPuHuiTi-3-55-Regular.ttf')
SERIF_PATH = r'C:/Windows/Fonts/georgia.ttf'
KAI_PATH = os.path.join(ROOT, 'kindle-legado-0.7.1', 'fonts', 'LXGWWenKai-Regular.ttf')
if not os.path.isfile(KAI_PATH):
    KAI_PATH = UI_PATH

_fonts = {}
def F(kind, size):
    path = {'ui': UI_PATH, 'serif': SERIF_PATH, 'kai': KAI_PATH}[kind]
    k = (path, size)
    if k not in _fonts:
        _fonts[k] = ImageFont.truetype(path, size)
    return _fonts[k]

warn = []
def text(d, x, y, s, kind, size, color, anchor='la', limit=None, limit_right=None):
    f = F(kind, size)
    d.text((x, y), s, font=f, fill=color, anchor=anchor)
    w = d.textlength(s, font=f)
    if anchor[0] == 'l':
        x0, x1 = x, x + w
    elif anchor[0] == 'r':
        x0, x1 = x - w, x
    else:
        x0, x1 = x - w / 2, x + w / 2
    if limit is not None and x1 > limit:
        warn.append('OVERFLOW %r x1=%.0f > %d' % (s, x1, limit))
    if limit_right is not None and x0 < limit_right:
        warn.append('OVERFLOW L %r x0=%.0f < %d' % (s, x0, limit_right))
    return w

def tracked(d, x, y, s, kind, size, color, track=4, anchor='l'):
    f = F(kind, size)
    total = sum(d.textlength(ch, font=f) for ch in s) + track * max(0, len(s) - 1)
    cx = x - total if anchor == 'r' else x
    for ch in s:
        d.text((cx, y), ch, font=f, fill=color)
        cx += d.textlength(ch, font=f) + track
    return total

def hline(d, x0, x1, y, color, w=1):
    d.rectangle([x0, y, x1, y + w - 1], fill=color)

def vline(d, x, y0, y1, color, w=1):
    d.rectangle([x, y0, x + w - 1, y1], fill=color)

def dashed(d, x0, x1, y, color, w=2, dash=10, gap=8):
    x = x0
    while x < x1:
        d.rectangle([x, y, min(x + dash, x1), y + w - 1], fill=color)
        x += dash + gap

def button(d, x, y, w, h, label, size=28, color=INK, r=14, border=2, border_color=BORDER, fill=None):
    d.rounded_rectangle([x, y, x + w, y + h], radius=r, fill=fill, outline=border_color, width=border)
    text(d, x + w / 2, y + (h - size) / 2 - 5, label, 'ui', size, color, anchor='ma')

# ---------------------------- 数据（与旧稿一致） ----------------------------
MONTHS_MIN = [298, 252, 341, 316, 372, 398, 355, 288, 329, 384, 360, 829]
MONTHS_WORD = [11.2, 9.6, 13.1, 12.4, 14.6, 15.8, 14.2, 11.5, 13.3, 15.2, 14.1, 41.4]

def level_fill(mins, future=False):
    if future:
        return BG, 232, BORDER_SOFT
    if mins <= 0:
        return BG, SUNK, INK
    if mins < 30:   return 238, None, INK
    if mins < 60:   return 214, None, INK
    if mins < 90:   return 170, None, INK
    if mins < 120:  return 100, None, BG
    return 34, None, BG

def header(d, right_text):
    d.line([(78, 46), (58, 60), (78, 74)], fill=INK, width=5, joint='curve')
    text(d, 108, 32, '阅读统计', 'ui', 44, INK)
    text(d, 1224, 42, right_text, 'ui', 24, MUTED_SOFT, anchor='ra')
    hline(d, 0, W, 110, BORDER_SOFT, 3)

def overview():
    img = Image.new('L', (W, H), BG)
    d = ImageDraw.Draw(img)
    header(d, '')
    # 顶栏年份切换
    text(d, 1075, 34, '2026', 'serif', 46, INK, anchor='ma')
    for ch, bx in [('‹', 926), ('›', 1160)]:
        d.rounded_rectangle([bx, 32, bx + 64, 92], radius=14, outline=BORDER_SOFT, width=2)
        text(d, bx + 32, 38, ch, 'serif', 38, INK, anchor='ma')

    # 年度三指标
    kpis = [
        (48, '阅读时长', '75 小时 22 分', '阅读日 67 天'),
        (440, '阅读字数', '186.4 万字', '日均 2.8 万字'),
        (832, '阅读速度', '412 字/分', '连续阅读 5 天'),
    ]
    vline(d, 420, 152, 288, SUNK, 1)
    vline(d, 812, 152, 288, SUNK, 1)
    for x, lab, val, sub in kpis:
        text(d, x, 148, lab, 'ui', 24, MUTED)
        text(d, x, 190, val, 'ui', 42, INK, limit=1200)
        text(d, x, 252, sub, 'ui', 22, MUTED_SOFT)
    hline(d, 48, 1224, 316, SUNK, 1)

    # 月度节奏（单指标柱图 + 时长/字数切换）
    text(d, 48, 344, '月度节奏', 'ui', 30, INK)
    d.rounded_rectangle([1000, 338, 1224, 392], radius=27, outline=BORDER_SOFT, width=2)
    d.rounded_rectangle([1004, 342, 1110, 388], radius=23, fill=INK)
    text(d, 1057, 351, '时长', 'ui', 24, BG, anchor='ma')
    text(d, 1167, 351, '字数', 'ui', 24, MUTED, anchor='ma')
    text(d, 1224, 408, '月均 6 小时 17 分', 'ui', 22, MUTED, anchor='ra')

    base_y, max_h = 656, 176
    vals = MONTHS_MIN
    mx = max(vals)
    avg_y = base_y - int((sum(vals) / 12.0) / mx * max_h)
    dashed(d, 48, 1224, avg_y, BORDER_SOFT, 2, 10, 8)
    for i, v in enumerate(vals):
        cx = 48 + i * 98 + 49
        h = max(4, int(v / mx * max_h))
        col = INK if i == 11 else 90
        d.rectangle([cx - 18, base_y - h, cx + 18, base_y - 1], fill=col)
        text(d, cx, 674, str(i + 1), 'ui', 22, INK if i == 11 else MUTED, anchor='ma')
        if i == 11:
            hline(d, cx - 20, cx + 20, 706, INK, 3)
    hline(d, 48, 1224, base_y, BORDER, 2)
    hline(d, 48, 1224, 736, SUNK, 1)

    # 左栏：月历热力图
    text(d, 48, 754, '12', 'serif', 60, INK)
    text(d, 132, 774, '月', 'ui', 28, INK)
    tracked(d, 178, 786, 'DECEMBER', 'ui', 18, MUTED_SOFT, 4)
    text(d, 800, 780, '13 天 · 13 小时 49 分', 'ui', 22, MUTED, anchor='ra')

    week = '一二三四五六日'
    cell_w, cell_h, gx, gy, cols, rows = 96, 88, 12, 12, 7, 5
    for i, ch in enumerate(week):
        text(d, 48 + i * (cell_w + gx) + cell_w / 2, 842, ch, 'ui', 22, MUTED, anchor='ma')

    start_y = 882
    sample = {1: 15, 2: 8, 3: 55, 4: 70, 5: 80, 6: 20, 7: 110, 8: 10, 9: 45, 10: 25, 11: 95, 12: 130,
              13: 35, 14: 75, 15: 120, 16: 65, 17: 105, 18: 88, 19: 0, 20: 40, 21: 30, 22: 105,
              23: 82, 24: 48, 25: 22, 26: 58, 27: 15, 28: 38, 29: 52, 30: 70, 31: 100}
    for day in range(1, 32):
        idx = day - 1
        col = idx % 7
        row = idx // 7
        x = 48 + col * (cell_w + gx)
        y = start_y + row * (cell_h + gy)
        mins = sample.get(day, 0)
        fill, outline, txt_col = level_fill(mins, future=day > 18)
        d.rounded_rectangle([x, y, x + cell_w, y + cell_h], radius=12, fill=fill, outline=outline, width=2 if outline else 1)
        text(d, x + 14, y + 12, str(day), 'serif', 24, txt_col)
        if day == 18:
            d.rounded_rectangle([x - 5, y - 5, x + cell_w + 5, y + cell_h + 5], radius=16, outline=INK, width=4)

    ly = 1398
    text(d, 48, ly, '少', 'ui', 22, MUTED)
    stops = [(BG, SUNK), (238, None), (214, None), (170, None), (100, None), (34, None)]
    lx = 98
    for fill, outline in stops:
        d.rounded_rectangle([lx, ly + 2, lx + 26, ly + 28], radius=6, fill=fill, outline=outline, width=2 if outline else 0)
        lx += 36
    text(d, lx + 2, ly, '多', 'ui', 22, MUTED)
    text(d, 800, ly, '点日期查看当日详情', 'ui', 22, MUTED_SOFT, anchor='ra')

    # 右栏：本月之最
    rx = 844
    text(d, rx, 754, '本月之最', 'ui', 30, INK)
    items = [
        ('最长一日', '1 小时 45 分', '12 月 17 日 · 3 次阅读', 'ui', 32),
        ('最多字数', '3.4 万字', '12 月 17 日', 'ui', 32),
        ('最常读', '夜航西飞', '2 小时 01 分 · 柏瑞尔·马卡姆', 'kai', 32),
    ]
    y = 824
    for idx, (label, value, meta, kind, size) in enumerate(items):
        text(d, rx, y, label, 'ui', 22, MUTED)
        text(d, rx, y + 36, value, kind, size, INK, limit=1224)
        text(d, rx, y + 92, meta, 'ui', 22, MUTED_SOFT, limit=1224)
        if idx < 2:
            hline(d, rx, 1224, y + 140, SUNK, 1)
        y += 160
    button(d, rx, 1300, 380, 80, '查看 18 日详情 ›', 26)

    # 底栏
    hline(d, 0, W, 1516, SUNK, 1)
    button(d, 48, 1560, 188, 80, '返回', 28)
    text(d, 1224, 1582, '2026 · 共 67 个阅读日', 'ui', 24, MUTED, anchor='ra')

    out = os.path.join(ROOT, 'design', 'reading_stats_v2_overview.png')
    img.save(out)
    return out

def day_detail():
    img = Image.new('L', (W, H), BG)
    d = ImageDraw.Draw(img)
    header(d, '2026 · 第 51 周')

    # 日期主视觉
    text(d, 48, 128, '18', 'serif', 110, INK)
    text(d, 238, 156, '12 月 · 周五', 'ui', 34, INK)
    text(d, 238, 214, '2026 年 · 第 51 周', 'ui', 24, MUTED)
    text(d, 1224, 178, '今天', 'ui', 26, MUTED, anchor='ra')
    hline(d, 48, 1224, 304, SUNK, 1)

    # 当日两指标
    vline(d, 636, 344, 512, SUNK, 1)
    text(d, 48, 338, '阅读时长', 'ui', 24, MUTED)
    text(d, 48, 384, '1 小时 28 分', 'ui', 52, INK, limit=600)
    text(d, 48, 466, '3 次阅读', 'ui', 24, MUTED_SOFT)
    text(d, 672, 338, '阅读字数', 'ui', 24, MUTED)
    text(d, 672, 384, '2.9 万字', 'ui', 52, INK, limit=1224)
    text(d, 672, 466, '约 330 字/分', 'ui', 24, MUTED_SOFT)
    hline(d, 48, 1224, 548, SUNK, 1)

    # 时段分布
    text(d, 48, 590, '时段分布', 'ui', 30, INK)
    text(d, 1224, 594, '0–24 时', 'ui', 22, MUTED, anchor='ra')
    base_y, max_h = 812, 150
    hours = {8: 29, 12: 25, 21: 34}
    hline(d, 48, 1224, base_y, BORDER, 2)
    for h in range(24):
        cx = 48 + h * 49 + 24.5
        if h in hours:
            hh = max(6, int(hours[h] / 40.0 * max_h))
            col = INK if h == 21 else 90
            d.rectangle([cx - 12, base_y - hh, cx + 12, base_y - 1], fill=col)
        else:
            d.rectangle([cx - 12, base_y - 4, cx + 12, base_y - 1], fill=SURF)
    for h in (0, 6, 12, 18):
        text(d, 48 + h * 49 + 24.5, 828, str(h), 'ui', 22, MUTED_SOFT, anchor='ma')
    text(d, 1224, 828, '24', 'ui', 22, MUTED_SOFT, anchor='ra')
    hline(d, 48, 1224, 872, SUNK, 1)

    # 当日书目
    text(d, 48, 912, '当日书目', 'ui', 30, INK)
    text(d, 1224, 918, '按阅读时长', 'ui', 22, MUTED_SOFT, anchor='ra')
    books = [
        ('夜航西飞', '柏瑞尔·马卡姆', 34, 1.2, 88),
        ('置身事内', '兰小欢', 29, 0.9, 88),
        ('潮汐图', '林棹', 25, 0.8, 88),
    ]
    ry = 972
    for i, (title, author, mins, words, total) in enumerate(books):
        w_title = text(d, 48, ry, title, 'kai', 32, INK)
        text(d, 48 + w_title + 18, ry + 8, author, 'ui', 22, MUTED_SOFT, limit=860)
        text(d, 1224, ry + 2, '%d 分 · %.1f 万字' % (mins, words), 'ui', 26, INK2, anchor='ra')
        d.rounded_rectangle([48, ry + 72, 1224, ry + 78], radius=3, fill=SUNK)
        d.rounded_rectangle([48, ry + 72, 48 + int(1176 * mins / total), ry + 78], radius=3, fill=90)
        if i < 2:
            hline(d, 48, 1224, ry + 112, SUNK, 1)
        ry += 146

    # 连续阅读
    text(d, 48, 1420, '连续阅读', 'ui', 26, MUTED)
    w = text(d, 186, 1412, '5 天', 'ui', 42, INK)
    sx = 1224 - (14 * 26 + 13 * 10)
    pattern = [1, 0, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1]
    for i, on in enumerate(pattern):
        x = sx + i * 36
        d.rounded_rectangle([x, 1408, x + 26, 1434], radius=5, fill=INK2 if on else SURF)
    text(d, 1224, 1450, '12/05 – 12/18', 'ui', 20, MUTED_SOFT, anchor='ra')

    # 底栏
    hline(d, 0, W, 1516, SUNK, 1)
    button(d, 48, 1560, 300, 84, '‹ 上一日', 28)
    button(d, 364, 1560, 300, 84, '下一日 ›', 28)
    text(d, 854, 1584, '12/18 · 周五', 'ui', 24, MUTED, anchor='ma')
    button(d, 1044, 1560, 180, 84, '返回', 28)

    out = os.path.join(ROOT, 'design', 'reading_stats_v2_day.png')
    img.save(out)
    return out

if __name__ == '__main__':
    o1 = overview()
    o2 = day_detail()
    print('saved', o1)
    print('saved', o2)
    if warn:
        print('WARNINGS:')
        for w in warn:
            print(' ', w)
    else:
        print('no overflow warnings')
