from PIL import Image, ImageDraw, ImageFont
import os

d = r'D:\deepseek\legado-kindle\design\discover'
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

items = [
    ('A', '书墙网格', 'scheme-a.png', [
        '3 列 × 2 行，6 本 / 页，封面墙信息密度高',
        '顶栏书源胶囊 + 分类 chips + 换一批',
        '封面、书名、作者、最新章节一目了然',
        '最接近现有发现页习惯，改动成本最低']),
    ('B', '编辑精选头条', 'scheme-b.png', [
        '顶部大主推书 + 2 列 × 3 行推荐，7 本 / 页',
        '主推书突出简介，带「开始阅读 / 加入书架」',
        '编辑精选感强，每页能看到更多书',
        '适合快速决定读哪本，首屏更有吸引力']),
    ('C', '左侧分类 + 右侧书单', 'scheme-c.png', [
        '左侧固定分类栏 + 右侧 5 条大卡片',
        '分类切换一步到位，含热门 / 排行榜入口',
        '与书源管理、书库双栏风格保持一致',
        '单条简介更完整，适合按分类慢慢逛']),
    ('D', '大字榜单', 'scheme-d.png', [
        '排名 01–05 + 封面 + 标题 / 作者 / 简介 / 最新章',
        '榜单标签（热读 / 新书 / 完结 / 口碑）置顶',
        '强调名次与最新更新，追更感强',
        '适合看热门排行，弱化封面墙浏览']),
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
dr.text((60, 34), '发现页 · 四套设计方向', font=F(52), fill='#000000')
dr.text((62, 108), 'Kindle 墨水屏 1272×1696 · 黑白灰 · 静态设计稿（每套含顶栏书源 / 分类 / 换一批 / 分页 / 底部导航）', font=F(25), fill='#666666')

for i, (tag, title, fn, desc) in enumerate(items):
    x = xs[i]
    dr.rounded_rectangle((x, 152, x + 42, 194), radius=8, fill='#000000')
    dr.text((x + 13, 158), tag, font=F(28), fill='#ffffff')
    dr.text((x + 54, 150), title, font=F(30), fill='#000000')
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
