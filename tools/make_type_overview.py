from PIL import Image, ImageDraw, ImageFont
import os
d = r'D:\deepseek\legado-kindle\design\typography'
font_path = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\AlibabaPuHuiTi-3-55-Regular.ttf'
def F(sz): return ImageFont.truetype(font_path, sz)
W,H = 1800, 1150
board = Image.new('RGB', (W,H), '#eeeeee')
dr = ImageDraw.Draw(board)
dr.text((66, 34), 'Kindle 排版菜单 · 三套方案', font=F(52), fill='#000000')
dr.text((68, 106), '1272×1696 灰度界面 · 参考开源阅读排版设置 · 滑杆步进 + 选项直选', font=F(26), fill='#666666')
items = [
  ('A', '底部一屏抽屉', 'scheme-a.png', ['保留正文实景，一屏容纳 6 个主参数', '滑杆 + 7 项快捷选择，改动即时重排', '适合：习惯开源阅读底部面板']),
  ('B', '全屏样张工作台', 'scheme-b.png', ['左侧整页样张，右侧 14 项参数分 4 组', '无需滚动/切页，全部参数同屏可见', '适合：一次调全，最充分利用大屏']),
  ('C', '两段式快捷条', 'scheme-c.png', ['常驻 3 个高频步进 + 4 个入口', '遮挡最少；“更多”进入方案 B', '适合：阅读中快速微调字号/行距']),
]
tw = 520
th = round(tw * 1696 / 1272)
y0 = 206
xs = [66, 640, 1214]
for i,(tag,title,fn,desc) in enumerate(items):
    x = xs[i]
    dr.rounded_rectangle((x, 150, x+42, 192), radius=8, fill='#000000')
    dr.text((x+13, 156), tag, font=F(28), fill='#ffffff')
    dr.text((x+56, 148), title, font=F(32), fill='#000000')
    im = Image.open(os.path.join(d, fn)).convert('RGB').resize((tw, th), Image.LANCZOS)
    board.paste(im, (x, y0))
    dr.rectangle((x-2, y0-2, x+tw+1, y0+th+1), outline='#bbbbbb', width=2)
    for j,line in enumerate(desc):
        dr.text((x, y0 + th + 24 + j*40), line, font=F(25), fill='#333333')
dr.line((66, 1074, W-66, 1074), fill='#cccccc', width=2)
dr.text((66, 1090), '建议：方案 B 作为完整「排版设置」页，方案 C 作为阅读页快捷入口；方案 A 可作为单层抽屉备选。', font=F(26), fill='#444444')
out = os.path.join(d, 'overview.png')
board.save(out, optimize=True)
print(out, board.size, os.path.getsize(out))
