from PIL import Image, ImageDraw, ImageFont
import os
d = r'D:\deepseek\legado-kindle\design\chrome'
font_path = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\AlibabaPuHuiTi-3-55-Regular.ttf'
def F(sz): return ImageFont.truetype(font_path, sz)
W,H = 1800, 1150
board = Image.new('RGB', (W,H), '#eeeeee')
dr = ImageDraw.Draw(board)
dr.text((66, 34), 'Kindle 正文导航栏 / 工具栏 · 三套方案', font=F(52), fill='#000000')
dr.text((68, 106), '1272×1696 灰度界面 · 沿用现有界面字体与小圆角 · 前层为正文阅读页', font=F(26), fill='#666666')
items = [
  ('A', '墨线双栏（极简常驻）', 'scheme-a.png', [
    '顶部：返回 / 章节名 / 书签 / 电量',
    '底部：进度条 + 页码 + 5 个常驻工具',
    '直接点选、层级清晰；正文高度少约一行']),
  ('B', '沉浸页边（按需悬浮）', 'scheme-b.png', [
    '顶部细栏 + 底部进度线；图示为唤出工具栏',
    '默认隐藏按钮，点按页边唤出 5 项悬浮栏',
    '正文最完整、按钮热区大；操作多一步']),
  ('C', '书卷页眉页脚（对称书卷）', 'scheme-c.png', [
    '居中书名页眉 + 对称页脚工具栏',
    '页码/章节进度居中，左右各 2 个工具',
    '书卷气、均衡稳定；常驻工具少一些']),
]
tw = 520
th = round(tw * 1696 / 1272)
y0 = 206
xs = [66, 640, 1214]
for i,(tag,title,fn,desc) in enumerate(items):
    x = xs[i]
    dr.rounded_rectangle((x, 150, x+42, 192), radius=8, fill='#000000')
    dr.text((x+13, 156), tag, font=F(28), fill='#ffffff')
    dr.text((x+56, 148), title, font=F(31), fill='#000000')
    im = Image.open(os.path.join(d, fn)).convert('RGB').resize((tw, th), Image.LANCZOS)
    board.paste(im, (x, y0))
    dr.rectangle((x-2, y0-2, x+tw+1, y0+th+1), outline='#bbbbbb', width=2)
    for j,line in enumerate(desc):
        dr.text((x, y0 + th + 24 + j*40), line, font=F(25), fill='#333333')
dr.line((66, 1074, W-66, 1074), fill='#cccccc', width=2)
dr.text((66, 1090), '建议：方案 A 作默认常驻工具栏；更重视沉浸阅读可选方案 B。两套工具项与样式也可按喜好混搭。', font=F(26), fill='#444444')
out = os.path.join(d, 'overview.png')
board.save(out, optimize=True)
print(out, board.size, os.path.getsize(out))
