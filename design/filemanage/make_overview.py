from PIL import Image, ImageDraw, ImageFont
import os

d = r'D:\deepseek\legado-kindle\design\filemanage'
font_path = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\AlibabaPuHuiTi-3-55-Regular.ttf'

def F(sz):
    return ImageFont.truetype(font_path, sz)

def wrap(dr, text, font, maxw):
    lines = []
    cur = ''
    for ch in text:
        if dr.textlength(cur + ch, font=font) <= maxw:
            cur += ch
        else:
            lines.append(cur)
            cur = ch
    if cur:
        lines.append(cur)
    return lines

W = 1860
tw = 400
th = round(tw * 1696 / 1272)
xs = [60, 500, 940, 1380]
y0 = 218

schemes = [
    ('A', '位置胶囊 + 单栏清单', 'scheme-a.png', [
        '顶栏 + 路径栏 + 快捷位置胶囊，10 行 / 页',
        '文件夹与书籍混排，显示已导入 / 未导入',
        '底部 管理 / 翻页 / 新建文件夹',
        '与书库页同构，改动成本最低']),
    ('B', '左侧位置栏 + 右侧清单', 'scheme-b.png', [
        '左侧固定存储占用 + 常用位置，一步直达',
        '右侧 10 行清单，保留路径栏与上级入口',
        '底部 管理 / 翻页，双栏与发现页方案 C 同源',
        '推荐：常用目录切换最快，信息密度适中']),
    ('C', '存储总览 + 分类卡片', 'scheme-c.png', [
        '顶部存储卡片：可用空间 + 分类占用条',
        '6 张常用位置卡片 + 最近改动 5 条',
        '缓存卡片标「可清理」，适合清理空间',
        '先看占用再进目录，定位大文件更快']),
    ('D', '批量管理模式', 'scheme-d.png', [
        '复选框常显，已选统计 + 清空 / 全选本页',
        '底部 移动 / 复制 / 重命名 / 删除',
        '重命名仅单选可用；删除走二次确认',
        '批量整理时效率最高，可作管理模式']),
]

states = [
    ('空目录', 'state-empty.png', [
        '空目录保留路径、快捷位置与刷新入口',
        '并给出手机传书地址，避免空白页']),
    ('移动到…', 'state-move.png', [
        '目录选择器只列文件夹，系统目录标只读',
        '底部固定显示目标路径与「移到此处」']),
    ('删除确认', 'state-confirm.png', [
        '列清待删文件、数量与总大小',
        '说明已导入书籍仍在书架，避免误删']),
]

line_h = 34
tmp = ImageDraw.Draw(Image.new('RGB', (10, 10)))
wrapped = []
for _, _, _, desc in schemes:
    ls = []
    for line in desc:
        ls.extend(wrap(tmp, line, F(22), tw))
    wrapped.append(ls)
max_lines = max(len(ls) for ls in wrapped)
desc_h = max_lines * line_h + 18
row1_end = y0 + th + 24 + desc_h

sec2_y = row1_end + 44
y2 = sec2_y + 62
x2s = [230, 730, 1230]
H = y2 + th + 22 + 2 * line_h + 44
board = Image.new('RGB', (W, H), '#eeeeee')
dr = ImageDraw.Draw(board)
dr.text((60, 34), '文件管理 · 四套设计方向', font=F(52), fill='#000000')
dr.text((62, 108), 'Kindle 墨水屏 1272×1696 · 黑白灰 · 静态设计稿（路径栏 / 快捷位置 / 清单 / 翻页 / 批量管理 / 空目录 / 移动 / 删除确认）', font=F(25), fill='#666666')

for i, (tag, title, fn, desc) in enumerate(schemes):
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

dr.text((60, sec2_y), '关键状态', font=F(36), fill='#000000')
for i, (title, fn, desc) in enumerate(states):
    x = x2s[i]
    dr.rounded_rectangle((x, y2 - 58, x + 34, y2 - 24), radius=7, fill='#000000')
    dr.text((x + 10, y2 - 53), str(i + 1), font=F(22), fill='#ffffff')
    dr.text((x + 46, y2 - 62), title, font=F(28), fill='#000000')
    im = Image.open(os.path.join(d, fn)).convert('RGB').resize((tw, th), Image.LANCZOS)
    board.paste(im, (x, y2))
    dr.rectangle((x - 2, y2 - 2, x + tw + 1, y2 + th + 1), outline='#bbbbbb', width=2)
    yy = y2 + th + 20
    for line in desc:
        for l in wrap(dr, line, F(22), tw):
            dr.text((x, yy), l, font=F(22), fill='#333333')
            yy += line_h

out = os.path.join(d, 'overview.png')
board.save(out, optimize=True)
print(out, board.size, os.path.getsize(out))
