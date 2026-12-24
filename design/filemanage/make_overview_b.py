from PIL import Image, ImageDraw, ImageFont
import os

d = r'D:\deepseek\legado-kindle\design\filemanage'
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
board = Image.new('RGB', (W, 1800), '#eeeeee')
dr = ImageDraw.Draw(board)

dr.text((60, 34), '文件管理 · 方案 B 定稿', font=F(52), fill='#000000')
dr.text((62, 108), 'Kindle 墨水屏 1272×1696 · 黑白灰 · 左侧位置栏 + 右侧清单（浏览态 B / 批量管理态 D / 关键状态）', font=F(25), fill='#666666')

# 第一行：B 浏览态 + D 管理态
top_y = 224
tw, th = 560, round(560 * 1696 / 1272)
top_items = [
    ('B', '浏览态 · 左侧位置栏 + 右侧清单', 'scheme-b.png', [
        '左栏常驻存储占用 + 7 个常用位置 + 手机传书地址',
        '右栏 10 行清单：路径栏、排序、分页、管理']),
    ('D', '批量管理态（从 B 底部「管理」进入）', 'scheme-d.png', [
        '复选框常显，已选统计 + 清空 / 全选本页',
        '移动 / 复制 / 重命名 / 删除；删除走二次确认']),
]
x_top = [340, 960]
for i, (tag, title, fn, desc) in enumerate(top_items):
    x = x_top[i]
    dr.rounded_rectangle((x, top_y - 58, x + 38, top_y - 22), radius=7, fill='#000000')
    dr.text((x + 11, top_y - 53), tag, font=F(25), fill='#ffffff')
    dr.text((x + 50, top_y - 62), title, font=F(26), fill='#000000')
    im = Image.open(os.path.join(d, fn)).convert('RGB').resize((tw, th), Image.LANCZOS)
    board.paste(im, (x, top_y))
    dr.rectangle((x - 2, top_y - 2, x + tw + 1, top_y + th + 1), outline='#bbbbbb', width=2)
    yy = top_y + th + 18
    for line in desc:
        for l in wrap(dr, line, F(22), tw):
            dr.text((x, yy), l, font=F(22), fill='#333333')
            yy += 32

# 第二行：三个关键状态
sec_y = top_y + th + 18 + 2 * 32 + 52
dr.text((60, sec_y), '关键状态', font=F(36), fill='#000000')
st_y = sec_y + 70
sw, sh = 400, round(400 * 1696 / 1272)
states = [
    ('1', '空目录', 'state-empty.png', ['保留路径、快捷位置与刷新入口', '给出手机传书地址，避免空白页']),
    ('2', '移动到…', 'state-move.png', ['只列文件夹，系统目录标只读', '底部固定目标路径与「移到此处」']),
    ('3', '删除确认', 'state-confirm.png', ['列清待删文件、数量与总大小', '说明已导入书籍仍在书架']),
]
x_st = [230, 730, 1230]
for i, (num, title, fn, desc) in enumerate(states):
    x = x_st[i]
    dr.rounded_rectangle((x, st_y - 52, x + 32, st_y - 20), radius=6, fill='#000000')
    dr.text((x + 10, st_y - 48), num, font=F(21), fill='#ffffff')
    dr.text((x + 44, st_y - 56), title, font=F(26), fill='#000000')
    im = Image.open(os.path.join(d, fn)).convert('RGB').resize((sw, sh), Image.LANCZOS)
    board.paste(im, (x, st_y))
    dr.rectangle((x - 2, st_y - 2, x + sw + 1, st_y + sh + 1), outline='#bbbbbb', width=2)
    yy = st_y + sh + 16
    for line in desc:
        for l in wrap(dr, line, F(22), sw):
            dr.text((x, yy), l, font=F(22), fill='#333333')
            yy += 32

H = st_y + sh + 16 + 2 * 32 + 40
board = board.crop((0, 0, W, H))
out = os.path.join(d, 'overview-b.png')
board.save(out, optimize=True)
print(out, board.size, os.path.getsize(out))
