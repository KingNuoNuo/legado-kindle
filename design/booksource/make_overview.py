from PIL import Image, ImageDraw, ImageFont
import os
d = r'D:\deepseek\legado-kindle\design\booksource'
font_path = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\AlibabaPuHuiTi-3-55-Regular.ttf'
def F(sz): return ImageFont.truetype(font_path, sz)
def wrap(dr, text, font, maxw):
    lines=[]; cur=''
    for ch in text:
        if dr.textlength(cur+ch, font=font) <= maxw:
            cur += ch
        else:
            lines.append(cur); cur = ch
    if cur: lines.append(cur)
    return lines
W, H = 1800, 1700
board = Image.new('RGB', (W, H), '#eeeeee')
dr = ImageDraw.Draw(board)
dr.text((66, 34), '书源管理 · 三套设计方向', font=F(52), fill='#000000')
dr.text((68, 106), '按 legado-eink 书源功能 1:1 还原 · 1272×1696 墨水屏 · 静态设计稿', font=F(26), fill='#666666')
items = [
  ('A', '单栏列表（还原原版）', 'scheme-a.png', [
    '最贴近 legado-eink 原版单列表结构',
    '顶部搜索 + 状态筛选胶囊 + 排序/分组/批量',
    '列表行：勾选 / 名称分组 / 发现标签 / 校验状态',
    '底部常驻：新建书源 / 导入书源 / 分组管理']),
  ('B', '左分组 + 右列表（双栏）', 'scheme-b.png', [
    '左侧固定：全部/启用/禁用/需登录/未分组/发现/分组',
    '右侧搜索 + 排序 + 书源列表 + 批量入口',
    '分组切换一步到位，和规则管理/书库双栏一致',
    '一屏信息密度高，适合书源较多时使用']),
  ('C', '概览卡片 + 筛选胶囊', 'scheme-c.png', [
    '顶部四格统计：总数 / 启用 / 可发现 / 需登录',
    '搜索与新建同排，筛选与排序胶囊收在一行',
    '卡片行带启用色条、发现/登录标签、校验状态',
    '底部：全选 / 导入 / 分组管理 / 批量操作']),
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
    yy = y0 + th + 24
    for line in desc:
        for l in wrap(dr, line, F(23), tw):
            dr.text((x, yy), l, font=F(23), fill='#333333'); yy += 36
fy = y0 + th + 24 + 4*40 + 40
dr.line((66, fy, W-66, fy), fill='#cccccc', width=2)
dr.text((66, fy+22), '功能覆盖（三套方案共用，按 legado-eink 书源管理 1:1 还原）', font=F(32), fill='#000000')
feat_l = [
  '搜索筛选：名称 / 网址 / 分组；启用 / 禁用 / 需登录 / 未分组 / 分组',
  '排序：手动 / 智能 / 名称 / 网址 / 更新时间 / 响应时间 / 启用 + 升降序',
  '分组：分组管理（新增 / 编辑 / 删除）、批量加入 / 移出分组',
  '列表项：勾选、启用开关、编辑、更多菜单、发现圆点、校验状态',
  '更多菜单：置顶 / 置底 / 登录 / 搜索 / 调试 / 删除 / 发现开关',
]
feat_r = [
  '批量：全选 / 反选 / 区间、启停、分组、发现、置顶置底、导出/分享、校验、删除',
  '新建/编辑：7 标签（源/搜索/发现/详情/目录/正文/评论）+ 启停/发现/Cookie/类型',
  '导入：本地 JSON/TXT、在线 URL、新增/更新/已有预览、保留原名/分组/启用',
  '调试与校验：关键词、超时/校验项配置、实时日志与帮助',
  '登录：书源登录页、清 Cookie、书源搜索与调试入口',
]
fcol = F(22)
ly = fy + 82
for t in feat_l:
    for l in wrap(dr, '· '+t, fcol, 810):
        dr.text((66, ly), l, font=fcol, fill='#333333'); ly += 36
    ly += 2
ry = fy + 82
for t in feat_r:
    for l in wrap(dr, '· '+t, fcol, 810):
        dr.text((920, ry), l, font=fcol, fill='#333333'); ry += 36
    ry += 2
fy2 = max(ly, ry) + 26
dr.line((66, fy2, W-66, fy2), fill='#cccccc', width=2)
dr.text((66, fy2+18), '推荐方案 B（双栏分组）：与本应用规则管理/书库风格一致，分组切换一步到位；偏好原版体验可选 A，重视书源健康度总览可选 C。', font=F(25), fill='#444444')
dr.text((66, fy2+62), '另附通用「书源编辑页」设计稿（scheme-edit.png）：7 个规则标签 + 启停/发现/Cookie/类型 + 字段编辑 + 调试/登录/校验/保存。', font=F(25), fill='#444444')
H2 = fy2 + 130
board = board.crop((0, 0, W, H2))
out = os.path.join(d, 'overview.png')
board.save(out, optimize=True)
print(out, board.size, os.path.getsize(out))
