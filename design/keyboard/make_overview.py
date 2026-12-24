from PIL import Image, ImageDraw, ImageFont
import os

d = r'D:\deepseek\legado-kindle\design\keyboard'
font_path = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\AlibabaPuHuiTi-3-55-Regular.ttf'

def F(sz):
    return ImageFont.truetype(font_path, sz)

def wrap(dr, text, font, maxw):
    lines, cur = [], ''
    for ch in text:
        if dr.textlength(cur + ch, font=font) <= maxw:
            cur += ch
        else:
            lines.append(cur); cur = ch
    if cur:
        lines.append(cur)
    return lines

W = 1860
tw = 400
th = round(tw * 1696 / 1272)
xs = [60, 500, 940, 1380]
y0 = 218

items = [
    ('A', '纸感键帽（定稿）', 'scheme-a-top.png', [
        '输入弹窗在上半屏，键盘只占 686 高（y=1010 起）',
        '浅灰面板 + 白色圆角键帽，键深 4px；字母上方小号数字/符号',
        '中/英键：中 / 英 紧凑组合，英文态整键反黑',
        '最接近参考图，已按此方案落地代码']),
    ('B', '墨线方键（贴近现有界面）', 'scheme-b.png', [
        '白底 + 2.5px 黑描边方角键，无阴影',
        '小写字母，保留数字 / 符号提示',
        '中/英键同规则，与书源 / 文件管理语言一致',
        '改动成本最低']),
    ('C', '大键高对比', 'scheme-c.png', [
        '3px 黑描边、字母 44px 加粗，功能键 #b9b9b9',
        '示例为英文态：中/英键黑底，英大字白 / 中小字灰',
        '候选栏收为一行提示，适合英文 / 密码输入',
        '强光下最清晰']),
    ('D', '极简无符号', 'scheme-d.png', [
        '只保留首行数字提示，字母 42px 更干净',
        '18px 大圆角键帽 + 3px 键深',
        '候选栏整条白底文字，中/英键同规则',
        '界面最简洁']),
]

line_h = 34
tmp = ImageDraw.Draw(Image.new('RGB', (10, 10)))
wrapped = []
for _, _, _, desc in items:
    ls = []
    for line in desc:
        ls.extend(wrap(tmp, line, F(22), tw))
    wrapped.append(ls)
max_lines = max(len(ls) for ls in wrapped)
desc_h = max_lines * line_h + 18
H = y0 + th + 24 + desc_h + 40
board = Image.new('RGB', (W, H), '#eeeeee')
dr = ImageDraw.Draw(board)
dr.text((60, 34), '软键盘改版 · 四套设计方向（A 定稿）', font=F(52), fill='#000000')
dr.text((62, 108), 'Kindle 墨水屏 1272×1696 · A：输入弹窗在上半屏 + 键盘 1010..1696（686 高）· 中/英键：中 / 英 紧凑组合 + 字号与反色区分', font=F(25), fill='#666666')

for i, (tag, title, fn, desc) in enumerate(items):
    x = xs[i]
    dr.rounded_rectangle((x, 152, x + 42, 194), radius=8, fill='#000000')
    dr.text((x + 13, 158), tag, font=F(28), fill='#ffffff')
    dr.text((x + 54, 150), title, font=F(28), fill='#000000')
    im = Image.open(os.path.join(d, fn)).convert('RGB').resize((tw, th), Image.LANCZOS)
    board.paste(im, (x, y0))
    dr.rectangle((x - 2, y0 - 2, x + tw + 1, y0 + th + 1), outline='#bbbbbb', width=2)
    yy = y0 + th + 22
    for l in wrapped[i]:
        dr.text((x, yy), l, font=F(22), fill='#333333')
        yy += line_h

out = os.path.join(d, 'overview.png')
board.save(out, optimize=True)
print(out, board.size, os.path.getsize(out))
