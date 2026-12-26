#!/usr/bin/env python3
"""输入法联想词库与候选栏放大预览（方案 A 键盘，1272×1696 逻辑坐标）。

源数据读取 legado-kindle-rs/assets/ime_*.tsv，几何尺寸与 keyboard.rs 保持同步：
  候选栏两行 y=1098/1158，行高 56，字号 40/34/30/26；键区 y=1218..1674。
输出：design/keyboard/ime-assoc-preview.png（三个状态：中文拼音 / 中文上屏联想 / 英文补全）。
"""
import os
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ASSET = os.path.join(ROOT, 'legado-kindle-rs', 'assets')
OUT = os.path.join(ROOT, 'design', 'keyboard', 'ime-assoc-preview.png')

W, H = 1272, 1696
PANEL_TOP = 1010
CAND_Y = PANEL_TOP + 88
CAND_H = 56
CAND_GAP = 4
CHAR_Y = CAND_Y + CAND_H + CAND_GAP
ROW_Y = [PANEL_TOP + 208, PANEL_TOP + 324, PANEL_TOP + 440, PANEL_TOP + 556]
KEY_W, KEY_GAP, KEY_H = 116, 8, 108
KB_ROWS = ['QWERTYUIOP', 'ASDFGHJKL', 'ZXCVBNM']
KB_HINTS = [
    ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'],
    ['-', '/', ':', ';', '(', ')', '~', '“', '”'],
    ['@', '.', '#', '`', '?', '!', '…'],
]

FONT_PATHS = [
    r'C:\Windows\Fonts\msyh.ttc',
    r'C:\Windows\Fonts\msyhbd.ttc',
    os.path.join(ROOT, '.mcode-work', 'STHeitiMedium.ttf'),
]
FONT_PATH = next((p for p in FONT_PATHS if os.path.exists(p)), None)
if not FONT_PATH:
    raise SystemExit('no CJK font found')


def font(size):
    return ImageFont.truetype(FONT_PATH, size)


def rr(d, box, r, fill=None, outline=None, width=1):
    d.rounded_rectangle(box, radius=r, fill=fill, outline=outline, width=width)


def draw_key(d, x, y, w, h, label='', hint='', face=255, border=198, depth=188, fg=0, fs=40, fn=False):
    if depth:
        rr(d, (x, y + 4, x + w, y + h + 4), 14, fill=(depth,) * 3)
    rr(d, (x, y, x + w, y + h), 14, fill=(face,) * 3, outline=(border,) * 3 if border else None, width=2)
    if hint:
        d.text((x + w / 2, y + 24), hint, font=font(19), fill=(138,) * 3, anchor='mm')
        d.text((x + w / 2, y + 70), label, font=font(fs), fill=(fg,) * 3, anchor='mm')
    elif label:
        d.text((x + w / 2, y + h / 2), label, font=font(fs), fill=(fg,) * 3, anchor='mm')


def draw_cand_slot_width(text):
    n = len(text)
    if text.isascii():
        return KEY_W if n <= 4 else (KEY_W * 2 + KEY_GAP if n <= 7 else KEY_W * 3 + KEY_GAP * 2)
    return KEY_W if n <= 2 else (KEY_W * 2 + KEY_GAP if n <= 4 else KEY_W * 3 + KEY_GAP * 2)


def cand_font(text):
    n = len(text)
    return 40 if n <= 2 else (34 if n <= 4 else (30 if n <= 6 else 26))


def draw_candidates(d, cands, page=0):
    x, idx = 20, page * 6
    while idx < len(cands):
        t = cands[idx]
        w = draw_cand_slot_width(t)
        if x + w > 1128:
            break
        rr(d, (x, CAND_Y, x + w, CAND_Y + CAND_H), 10, fill=(255,) * 3, outline=(198,) * 3, width=2)
        d.text((x + w / 2, CAND_Y + CAND_H / 2), t, font=font(cand_font(t)), fill=(0,) * 3, anchor='mm')
        x += w + KEY_GAP
        idx += 1
    # 多页提示
    total_w = 0
    for t in cands:
        total_w += draw_cand_slot_width(t) + KEY_GAP
    if total_w > 1108 + KEY_GAP:
        rr(d, (1140, CAND_Y, 1216, CAND_Y + CAND_H), 14, fill=(200,) * 3, outline=(180,) * 3, width=2)
        d.text((1178, CAND_Y + CAND_H / 2), '更', font=font(24), fill=(0,) * 3, anchor='mm')


def draw_char_row(d, chars, page=0):
    if not chars:
        return
    # 单字一页 9 个；支持两页
    page_chars = chars[page * 9:(page + 1) * 9]
    for i, ch in enumerate(page_chars):
        x = 20 + i * (KEY_W + KEY_GAP)
        rr(d, (x, CHAR_Y, x + KEY_W, CHAR_Y + CAND_H), 10, fill=(255,) * 3, outline=(198,) * 3, width=2)
        d.text((x + KEY_W / 2, CHAR_Y + CAND_H / 2), ch, font=font(40), fill=(0,) * 3, anchor='mm')
    if len(chars) > 9:
        rr(d, (1140, CHAR_Y, 1216, CHAR_Y + CAND_H), 14, fill=(200,) * 3, outline=(180,) * 3, width=2)
        d.text((1178, CHAR_Y + CAND_H / 2), '更', font=font(24), fill=(0,) * 3, anchor='mm')


def draw_keyboard(img, d, title, ascii_mode, ascii_title):
    d.rectangle((0, PANEL_TOP - 6, W, PANEL_TOP), fill=(208,) * 3)
    d.rectangle((0, PANEL_TOP, W, H), fill=(231,) * 3)
    # 顶部提示行
    d.text((24, PANEL_TOP + 44), title, font=font(24), fill=(0,) * 3, anchor='lm')
    d.text((760, PANEL_TOP + 44), '联想候选已开启', font=font(20), fill=(102,) * 3, anchor='lm')
    rr(d, (W - 20 - 128, PANEL_TOP + 16, W - 20, PANEL_TOP + 72), 12, fill=(200,) * 3, outline=(180,) * 3, width=2)
    d.text((W - 20 - 64, PANEL_TOP + 44), '收起', font=font(24), fill=(0,) * 3, anchor='mm')
    # 四行键
    for row in range(3):
        ry = ROW_Y[row]
        if row == 2:
            draw_key(d, 20, ry, 180, KEY_H, '', '', face=200, border=180, depth=169, fn=True)
            d.polygon([(110, ry + 34), (132, ry + 56), (119, ry + 56), (119, ry + 74), (101, ry + 74), (101, ry + 56), (88, ry + 56)], fill=(0,) * 3)
        start = {0: 20, 1: 82, 2: 216}[row]
        for i, ch in enumerate(KB_ROWS[row]):
            bx = start + i * (KEY_W + KEY_GAP)
            draw_key(d, bx, ry, KEY_W, KEY_H, ch.lower(), KB_HINTS[row][i] if i < len(KB_HINTS[row]) else '')
        if row == 2:
            draw_key(d, 1092, ry, 160, KEY_H, '', '', face=200, border=180, depth=169)
            d.polygon([(1172 - 20, ry + 54), (1172 - 6, ry + 39), (1172 + 20, ry + 39), (1172 + 20, ry + 69), (1172 - 6, ry + 69)], fill=(0,) * 3)
    # 底部功能行
    dy = ROW_Y[3]
    draw_key(d, 20, dy, 160, KEY_H, '符号', '', face=200, border=180, depth=169, fs=24)
    draw_key(d, 192, dy, 150, KEY_H, '', '', face=0 if ascii_mode else 200, border=0, depth=68)
    if ascii_mode:
        d.text((192 + 48, dy + 30), '中', font=font(20), fill=(189,) * 3)
        d.text((192 + 66, dy + 40), '/', font=font(24), fill=(189,) * 3)
        d.text((192 + 72, dy + 62), '英', font=font(32), fill=(255,) * 3)
    else:
        d.text((192 + 42, dy + 26), '中', font=font(32), fill=(0,) * 3)
        d.text((192 + 72, dy + 50), '/', font=font(24), fill=(136,) * 3)
        d.text((192 + 86, dy + 70), '英', font=font(20), fill=(119,) * 3)
    draw_key(d, 354, dy, 100, KEY_H, '，', '')
    draw_key(d, 466, dy, 380, KEY_H, '空格', '', fs=26)
    draw_key(d, 858, dy, 100, KEY_H, '。', '')
    draw_key(d, 970, dy, 120, KEY_H, '123', '', face=200, border=180, depth=169, fs=24)
    draw_key(d, 1102, dy, 150, KEY_H, ascii_title, '', face=0, border=0, depth=68, fg=255, fs=24)


def top_area(d, state_label, typed, note_a, note_b):
    d.rectangle((0, 0, W, PANEL_TOP - 6), fill=(246,) * 3)
    d.text((64, 110), state_label, font=font(38), fill=(0,) * 3, anchor='lm')
    d.text((64, 166), note_a, font=font(24), fill=(90,) * 3, anchor='lm')
    d.text((64, 206), note_b, font=font(24), fill=(90,) * 3, anchor='lm')
    # 输入框示意
    rr(d, (64, 270, 1208, 390), 16, fill=(255,) * 3, outline=(0,) * 3, width=3)
    d.text((92, 330), typed, font=font(38), fill=(0,) * 3, anchor='lm')
    # 旧版 / 新版字号对比条
    d.text((64, 470), '候选字号：旧 34 / 28 / 24 / 20  →  新 40 / 34 / 30 / 26；行高 48 → 56', font=font(24), fill=(80,) * 3, anchor='lm')


def read_first_col(path):
    out = []
    for line in open(path, encoding='utf-8'):
        p = line.rstrip('\n').split('\t')
        if len(p) == 2:
            out.append(p)
    return out


def lookup_chars_xian():
    # 复刻 lookup_chars：xian 与模糊音 xiang 交替合并
    tb = {}
    for line in open(os.path.join(ASSET, 'pinyin.tsv'), encoding='utf-8'):
        if '\t' in line:
            k, v = line.rstrip('\n').split('\t', 1)
            tb[k] = v
    lists = [tb.get('xian', ''), tb.get('xiang', '')]
    out, i = [], 0
    while True:
        any_ = False
        for s in lists:
            if i < len(s):
                if s[i] not in out:
                    out.append(s[i])
                any_ = True
        if not any_:
            break
        i += 1
    return out


def main():
    zh_assoc = dict(read_first_col(os.path.join(ASSET, 'ime_zh_assoc.tsv')))
    en_words = [l.strip() for l in open(os.path.join(ASSET, 'ime_en_words.tsv'), encoding='utf-8') if l.strip()]
    en_assoc = dict(read_first_col(os.path.join(ASSET, 'ime_en_assoc.tsv')))
    xian_chars = lookup_chars_xian()

    panels = []
    # 1) 中文拼音 xian
    img = Image.new('RGB', (W, H), (246,) * 3)
    d = ImageDraw.Draw(img)
    top_area(d, '状态 1 · 中文拼音输入「xian」', 'xian',
             '第一行：通用中文词联想（拼音前缀，高频优先）  现在 / 先生 / 相信',
             '第二行：当前音节单字候选（40px，大号易点）')
    draw_keyboard(img, d, '搜索输入', False, '搜索')
    draw_candidates(d, ['现在', '先生', '相信'])
    draw_char_row(d, xian_chars[:12])
    panels.append(img)

    # 2) 中文上屏联想 你好
    img = Image.new('RGB', (W, H), (246,) * 3)
    d = ImageDraw.Draw(img)
    cands = zh_assoc.get('你好', '我,吗,你是,像,好,怎么样').split(',')[:6]
    top_area(d, '状态 2 · 中文上屏联想「你好」', '你好',
             '上屏后按上文最长后缀查词序搭配：你好 → ' + ' / '.join(cands),
             '中文单字、两字、多字候选统一放大，自动分页（更）')
    draw_keyboard(img, d, '写想法', False, '确定')
    draw_candidates(d, cands)
    panels.append(img)

    # 3) 英文补全 hel
    img = Image.new('RGB', (W, H), (246,) * 3)
    d = ImageDraw.Draw(img)
    hel = [w for w in en_words if w.startswith('hel') and len(w) > 3][:8]
    top_area(d, '状态 3 · 英文前缀补全「hel」', 'hel',
             '英文直输时按前缀补全：' + ' / '.join(hel[:6]),
             '选词替换半截词并补空格；空格后按前一个词预测下一词（如 thank → you）')
    draw_keyboard(img, d, '', True, '搜索')
    draw_candidates(d, hel)
    panels.append(img)

    gap = 24
    canvas = Image.new('RGB', (W, H * len(panels) + gap * (len(panels) - 1)), (210,) * 3)
    for i, p in enumerate(panels):
        canvas.paste(p, (0, i * (H + gap)))
    canvas.save(OUT)
    print('written', OUT, canvas.size)


if __name__ == '__main__':
    main()
