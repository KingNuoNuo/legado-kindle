# -*- coding: utf-8 -*-
"""一隅阅读 v0.5.0 · 小红书宣传图（3 张，1242×1660，3:4）

产出（与本脚本同目录）：
  xhs-050-cover.png      封面：Kindle 上也能读 PDF 了
  xhs-050-features.png   亮点：四个实用变化 + 我的页界面
  xhs-050-pdf.png        PDF 阅读：三种适配 / 横屏双页 / 画面调节
  以及同名 .html 源稿（内嵌图片，可独立打开）。

用法：python design/yiyu-reading/promo/xhs-050/build_xhs.py
"""
import base64, io, os, random, subprocess
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", "..", ".."))
POSTER_RAW = os.path.join(REPO, "design", "yiyu-reading", "poster", "raw")
SHOT = os.path.join(REPO, ".mcode-work", "sim_my.png")
REAL_SHELF = os.path.join(REPO, ".mcode-work", "real_shelf.png")
REAL_MY = os.path.join(REPO, ".mcode-work", "real147_shot.png")
CHROME = r"C:/Program Files/Google/Chrome/Application/chrome.exe"
W, H = 1242, 1660


def trim_border(im):
    im = im.convert("RGB")
    w, h = im.size
    bg = im.getpixel((4, 4))

    def diff(px):
        return abs(px[0] - bg[0]) + abs(px[1] - bg[1]) + abs(px[2] - bg[2])

    midy, midx = h // 2, w // 2
    l = 0
    while l < w // 4 and diff(im.getpixel((l, midy))) < 30:
        l += 1
    r = w - 1
    while r > w * 3 // 4 and diff(im.getpixel((r, midy))) < 30:
        r -= 1
    t = 0
    while t < h // 4 and diff(im.getpixel((midx, t))) < 30:
        t += 1
    b = h - 1
    while b > h * 3 // 4 and diff(im.getpixel((midx, b))) < 30:
        b -= 1
    l += 7; r -= 7; t += 7; b -= 7
    return im.crop((l, t, r, b))


def art_uri():
    src = Image.open(os.path.join(POSTER_RAW, "poster-art-4x3-cat.png"))
    im = trim_border(src)
    w, h = im.size
    tw, th = w, int(round(w * 3 / 4))
    if th > h:
        th, tw = h, int(round(h * 4 / 3))
    x0, y0 = (w - tw) // 2, (h - th) // 2
    im = im.crop((x0, y0, x0 + tw, y0 + th)).resize((1600, 1200), Image.LANCZOS)
    buf = io.BytesIO()
    im.save(buf, "JPEG", quality=94, subsampling=1, optimize=True)
    return "data:image/jpeg;base64," + base64.b64encode(buf.getvalue()).decode()


def shot_uri():
    im = Image.open(SHOT).convert("RGB")
    buf = io.BytesIO()
    im.save(buf, "JPEG", quality=92, subsampling=1, optimize=True)
    return "data:image/jpeg;base64," + base64.b64encode(buf.getvalue()).decode()


def real_uri(path, crop=None):
    im = Image.open(path).convert("RGB")
    if crop:
        im = im.crop(crop)
    buf = io.BytesIO()
    im.save(buf, "JPEG", quality=92, subsampling=1, optimize=True)
    return "data:image/jpeg;base64," + base64.b64encode(buf.getvalue()).decode()


def grain_uri():
    random.seed(7)
    size = 160
    g = Image.new("RGBA", (size, size))
    px = g.load()
    for y in range(size):
        for x in range(size):
            px[x, y] = (58, 44, 26, random.randint(0, 15))
    buf = io.BytesIO()
    g.save(buf, "PNG", optimize=True)
    return "data:image/png;base64," + base64.b64encode(buf.getvalue()).decode()


CSS = """
*{margin:0;padding:0;box-sizing:border-box}
html,body{width:1242px;height:1660px;overflow:hidden}
body{background:#F8EDD9;color:#1F3A30;font-family:"Noto Serif SC",serif;-webkit-font-smoothing:antialiased;text-rendering:geometricPrecision}
.poster{position:relative;width:1242px;height:1660px;padding:58px 84px 48px;display:flex;flex-direction:column;overflow:hidden;
  background:
    radial-gradient(1100px 700px at 84% 6%, rgba(224,161,40,.22), rgba(224,161,40,0) 62%),
    radial-gradient(900px 620px at 10% 97%, rgba(196,90,56,.10), rgba(196,90,56,0) 65%),
    linear-gradient(180deg,#FAF0DE 0%,#F7EAD4 100%);}
.grain{position:absolute;inset:0;z-index:9;pointer-events:none;background-image:url("%GRAIN%");background-size:160px 160px;opacity:.7;mix-blend-mode:multiply}
.header{position:relative;z-index:1;display:flex;justify-content:space-between;align-items:center;height:64px}
.brand{display:flex;align-items:center;gap:20px}
.wm{display:flex;align-items:baseline;gap:11px;font-family:"Noto Serif SC",serif;line-height:1;letter-spacing:.04em;color:#1F3A30}
.wm .w1{font-weight:700;font-size:45px}
.wm .w2{font-weight:340;font-size:45px}
.brand-en{font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:12px;letter-spacing:.46em;color:#8C7B64;padding-top:9px}
.pill{font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:20px;letter-spacing:.14em;color:#F8EDD9;background:#1F3A30;border-radius:999px;padding:13px 27px 14px 29px}
.hero{position:relative;z-index:1;margin-top:38px;text-align:center}
.eyebrow{display:inline-flex;align-items:center;gap:18px;font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:22px;letter-spacing:.28em;color:#B55337;padding-left:.28em}
.eyebrow::before,.eyebrow::after{content:"";width:38px;height:1.5px;background:#B55337;opacity:.75}
h1{margin-top:22px;font-family:"Noto Serif SC",serif;font-weight:700;font-size:112px;line-height:1.14;letter-spacing:.02em;color:#1F3A30}
h1 .accent{color:#C45A38}
.subline{margin-top:18px;font-family:"Noto Serif SC",serif;font-weight:500;font-size:28px;line-height:1.4;letter-spacing:.3em;color:#6D5942;padding-left:.3em}
.card{position:relative;z-index:1;margin:28px auto 0;width:1074px;border-radius:34px;overflow:hidden;box-shadow:0 0 0 2px rgba(31,58,48,.12);background:#E7DAC3}
.card img{display:block;width:100%;height:100%;object-fit:cover;object-position:center 58%}
.features{position:relative;z-index:1;margin-top:30px;display:grid;grid-template-columns:repeat(3,1fr);gap:30px}
.feat{border-top:2px solid rgba(31,58,48,.20);padding-top:15px;display:grid;grid-template-columns:38px 1fr;column-gap:4px}
.feat .num{font-family:"Noto Serif SC",serif;font-weight:700;font-size:17px;letter-spacing:.08em;color:#C45A38;padding-top:9px}
.feat h3{font-family:"Noto Serif SC",serif;font-weight:700;font-size:29px;letter-spacing:.06em;color:#1F3A30;line-height:1.25}
.feat p{grid-column:2;margin-top:6px;font-family:"Noto Sans SC",sans-serif;font-weight:400;font-size:18.5px;line-height:1.6;letter-spacing:.02em;color:#786650;white-space:pre-line}
.footer{margin-top:auto;padding-top:18px;border-top:1px solid rgba(31,58,48,.16);display:flex;justify-content:space-between;align-items:center}
.footer .sl{font-family:"Noto Serif SC",serif;font-weight:500;font-size:24px;letter-spacing:.24em;color:#6D5942}
.footer .meta{font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:14px;letter-spacing:.26em;color:#8E7C66}
/* features page */
.f-grid{position:relative;z-index:1;margin-top:34px;display:grid;grid-template-columns:repeat(2,1fr);gap:24px}
.f-card{background:rgba(255,255,255,.52);border:1.5px solid rgba(31,58,48,.16);border-radius:22px;padding:26px 28px 24px}
.f-card .k{font-family:"Noto Sans SC",sans-serif;font-weight:600;font-size:16px;letter-spacing:.18em;color:#C45A38}
.f-card h3{margin-top:8px;font-family:"Noto Serif SC",serif;font-weight:700;font-size:34px;letter-spacing:.04em;color:#1F3A30;line-height:1.25}
.f-card p{margin-top:10px;font-family:"Noto Sans SC",sans-serif;font-weight:400;font-size:20px;line-height:1.65;color:#6D5942}
.shot-row{position:relative;z-index:1;flex:1;margin-top:20px;display:flex;align-items:center;gap:34px}
.shot-pair{flex:0 0 auto;display:flex;gap:16px}
.shot-box{flex:0 0 auto;width:232px;border-radius:20px;overflow:hidden;box-shadow:0 0 0 2px rgba(31,58,48,.14), 0 16px 36px rgba(58,44,26,.14);background:#fff}
.shot-box img{display:block;width:100%;height:auto}
.real-band{position:relative;z-index:1;margin-top:22px;border-radius:18px;overflow:hidden;box-shadow:0 0 0 2px rgba(31,58,48,.14), 0 14px 30px rgba(58,44,26,.12);background:#fff}
.real-band img{display:block;width:100%;height:auto}
.real-cap{position:relative;z-index:1;margin-top:10px;text-align:center;font-family:"Noto Sans SC",sans-serif;font-size:15px;letter-spacing:.12em;color:#8E7C66}
.shot-notes{flex:1}
.shot-notes h4{font-family:"Noto Serif SC",serif;font-weight:700;font-size:30px;letter-spacing:.05em;color:#1F3A30}
.shot-notes .cap2{margin-top:8px;font-family:"Noto Sans SC",sans-serif;font-size:15px;letter-spacing:.12em;color:#8E7C66}
.note{margin-top:18px;padding-top:14px;border-top:1px solid rgba(31,58,48,.14);font-family:"Noto Sans SC",sans-serif;font-size:21px;line-height:1.7;color:#5C4C39}
.note b{color:#1F3A30;font-weight:600}
/* pdf page */
.pdf-list{position:relative;z-index:1;margin-top:22px;display:flex;flex-direction:column;gap:24px}
.pdf-item{display:flex;gap:24px;align-items:flex-start;background:rgba(255,255,255,.5);border:1.5px solid rgba(31,58,48,.15);border-radius:22px;padding:24px 32px}
.pdf-item .n{font-family:"Noto Serif SC",serif;font-weight:700;font-size:22px;color:#C45A38;padding-top:6px;letter-spacing:.06em}
.pdf-item h3{font-family:"Noto Serif SC",serif;font-weight:700;font-size:36px;letter-spacing:.04em;color:#1F3A30}
.pdf-item p{margin-top:8px;font-family:"Noto Sans SC",sans-serif;font-size:22px;line-height:1.65;color:#6D5942}
.pdf-tabs{position:relative;z-index:1;display:flex;justify-content:center;gap:16px;margin-top:22px}
.pdf-tabs span{font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:22px;letter-spacing:.12em;color:#1F3A30;background:rgba(255,255,255,.55);border:1.5px solid rgba(31,58,48,.16);border-radius:999px;padding:12px 28px}
.pdf-tip{position:relative;z-index:1;margin-top:24px;text-align:center;font-family:"Noto Sans SC",sans-serif;font-size:18px;letter-spacing:.12em;color:#8E7C66}
/* news page */
.sel-demo{position:relative;z-index:1;margin-top:26px;background:rgba(255,255,255,.55);border:1.5px solid rgba(31,58,48,.15);border-radius:22px;padding:20px 26px 24px}
.sel-demo .cap2{font-family:"Noto Sans SC",sans-serif;font-size:15px;letter-spacing:.12em;color:#8E7C66;margin-bottom:8px}
.sel-row{display:flex;align-items:center;gap:10px;margin-top:12px}
.sel-row .lbl{font-family:"Noto Sans SC",sans-serif;font-size:17px;color:#6D5942;flex:0 0 78px}
.chip{font-family:"Noto Sans SC",sans-serif;font-size:17px;color:#1F3A30;background:#fff;border:1.5px solid rgba(31,58,48,.25);border-radius:999px;padding:8px 18px;white-space:nowrap}
.btn{font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:17px;color:#1F3A30;background:#fff;border:1.5px solid rgba(31,58,48,.25);border-radius:12px;padding:11px 0;text-align:center;flex:1}
.btn.hot{background:#1F3A30;color:#F8EDD9;border-color:#1F3A30}
"""


def page(body, grain, art="", shot=""):
    html = ('<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8">'
            '<title>一隅阅读 v0.5.0 · 小红书</title><style>%s</style></head><body>'
            '<div class="poster"><div class="grain"></div>%s</div></body></html>' % (CSS, body))
    html = html.replace("%GRAIN%", grain)
    if art:
        html = html.replace("%ART%", art)
    if shot:
        html = html.replace("%SHOT%", shot)
    return html


def header(pill):
    return ('<div class="header"><div class="brand"><div class="wm"><span class="w1">一隅</span><span class="w2">阅读</span></div>'
            '<div class="brand-en">YIYU READING</div></div><div class="pill">%s</div></div>' % pill)


def footer(meta):
    return ('<div class="footer"><div class="sl">一隅阅读</div>'
            '<div class="meta">YIYU READING · %s</div></div>' % meta)


def cover_body():
    return header("KINDLE 原生墨水屏") + """
<div class="hero">
  <div class="eyebrow">v0.5.0 更新</div>
  <h1>Kindle 上<br>也能读<span class="accent">PDF</span>了</h1>
  <div class="subline">静守一隅，沉浸阅读</div>
</div>
<div class="card" style="height:700px"><img src="%ART%" alt="一隅阅读 · 阅读角插画"></div>
<div class="features">
  <div class="feat"><div class="num">01</div><h3>PDF 阅读与排版</h3><p>适合屏幕 · 适合宽度 · 原始尺寸
横屏双页 · 裁白边 · 画面调节</p></div>
  <div class="feat"><div class="num">02</div><h3>五档界面字号</h3><p>小 / 较小 / 标准 / 较大 / 大
全页面统一排版，大字不重叠</p></div>
  <div class="feat"><div class="num">03</div><h3>九宫格点击区域</h3><p>正文更多逐格设置动作
翻页、菜单、目录、搜索随心配</p></div>
</div>
""" + footer("v0.5.1")


def features_body():
    return header("v0.5.0 新功能") + """
<div class="hero" style="text-align:left;margin-top:34px">
  <div class="eyebrow" style="font-size:20px">这次更新，四个实用变化</div>
  <h1 style="font-size:86px;margin-top:14px;text-align:left">更好读，也<span class="accent">更好用</span></h1>
</div>
<div class="f-grid">
  <div class="f-card"><div class="k">01 · PDF</div><h3>PDF 也能读了</h3><p>三种适配方式，适合宽度与原始尺寸可上下左右拖动查看；横屏支持双页并排，还能旋转、自动裁白边与调节画面。</p></div>
  <div class="f-card"><div class="k">02 · 字号</div><h3>五档界面字号</h3><p>小 / 较小 / 标准 / 较大 / 大，设置、书架、书库、发现页与 PDF 排版面板统一跟随，大字不再重叠。</p></div>
  <div class="f-card"><div class="k">03 · 交互</div><h3>九宫格点击区域</h3><p>正文「更多」新增点击区域设置：九宫格逐格指定动作，至少保留一个「菜单」，随时可恢复默认。</p></div>
  <div class="f-card"><div class="k">04 · 书库</div><h3>导入自动归类</h3><p>导入时按目录第一级子目录自动归入分类；书库导入页改版，支持待导入列表、导入到指定分类与批量管理。</p></div>
</div>
<div class="shot-row">
  <div class="shot-pair">
    <div class="shot-box"><img src="%REAL_SHELF%" alt="真机书架"></div>
    <div class="shot-box"><img src="%REAL_MY%" alt="真机我的页"></div>
  </div>
  <div class="shot-notes">
    <h4>真机上的样子</h4>
    <div class="cap2">真机截图 · Kindle Paperwhite 6</div>
    <div class="note"><b>书架</b>：继续阅读、最近阅读与 PDF 书籍封面。</div>
    <div class="note"><b>我的</b>：五档界面字号、快捷开关与远程书库入口。</div>
  </div>
</div>
""" + footer("v0.5.1")


def pdf_body():
    return header("PDF 阅读") + """
<div class="hero" style="text-align:left;margin-top:34px">
  <div class="eyebrow" style="font-size:20px">v0.5.0 · PDF 排版面板</div>
  <h1 style="font-size:86px;margin-top:14px;text-align:left">PDF，也能读得<span class="accent">很顺</span></h1>
</div>
<div class="pdf-tabs"><span>页面</span><span>裁切</span><span>画面</span><span>阅读</span><span>主题</span></div>
<div class="pdf-list">
  <div class="pdf-item"><div class="n">01</div><div><h3>三种适配，自由查看</h3><p>适合屏幕整页显示；适合宽度与原始尺寸支持上下左右拖动，翻页或切换设置后自动复位。</p></div></div>
  <div class="pdf-item"><div class="n">02</div><div><h3>横屏双页并排</h3><p>横屏时左右并排显示两页，翻页按跨页步进；页面旋转、屏幕方向与横屏方向均可切换。</p></div></div>
  <div class="pdf-item"><div class="n">03</div><div><h3>裁白边与画面调节</h3><p>自动裁白边、对比度、纸面亮度、文字加深、夜间反色、去底灰、边缘锐化与二值化，按页即时生效。</p></div></div>
  <div class="pdf-item"><div class="n">04</div><div><h3>排版主题与目录</h3><p>五个页签的排版面板，设置按书籍保存并可存为主题；支持 PDF 目录与内嵌书签大纲。</p></div></div>
</div>
<div class="real-band"><img src="%REAL_BAND%" alt="真机书架上的 PDF 书籍"></div>
<div class="real-cap">真机截图 · 书架上的 PDF 书籍</div>
<div class="pdf-tip" style="margin-top:14px">支持已越狱的 Kindle Paperwhite 3 及更新机型 · 安装包与图文教程见 GitHub 发布页</div>
""" + footer("v0.5.1")


def news_body():
    return header("v0.5.1 更新") + """
<div class="hero" style="text-align:left;margin-top:34px">
  <div class="eyebrow" style="font-size:20px">v0.5.0 + v0.5.1 · 合并更新</div>
  <h1 style="font-size:86px;margin-top:14px;text-align:left">选中，就能<span class="accent">替换</span></h1>
</div>
<div class="pdf-list" style="margin-top:26px;gap:22px">
  <div class="pdf-item"><div class="n">01</div><div><h3>正文选区新增「替换」</h3><p>选中文字后，在选区工具栏点「替换」：以选中文本作为匹配内容，新建或编辑替换规则；可修改替换为、正则与启用，保存后回到阅读页立即生效。</p></div></div>
  <div class="pdf-item"><div class="n">02</div><div><h3>更新检测更直接</h3><p>默认更新源改为 GitHub Release 最新更新清单，发布新版本后即可直接检测到，不再依赖单独的镜像清单；仍可自定义更新地址或选择加速线路。</p></div></div>
</div>
<div class="sel-demo">
  <div class="cap2">选区工具栏示意 · 新增「替换」按钮</div>
  <div class="sel-row"><span class="lbl">标记样式</span><span class="chip">反白</span><span class="chip">下划线</span><span class="chip">波浪线</span><span class="chip">清除标记</span></div>
  <div class="sel-row"><span class="btn" style="flex:1.4">写想法</span><span class="btn">查词</span><span class="btn">复制</span><span class="btn hot">替换</span><span class="btn">取消</span></div>
</div>
<div class="pdf-tip">支持已越狱的 Kindle Paperwhite 3 及更新机型 · 安装包与图文教程见 GitHub 发布页</div>
""" + footer("v0.5.1")


def render(html, html_path, png_path):
    with open(html_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(html)
    raw_png = os.path.join(HERE, "_tmp_raw.png")
    for p in (raw_png, png_path):
        if os.path.exists(p):
            os.remove(p)
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
                    "--force-device-scale-factor=2", "--screenshot=" + raw_png,
                    "--window-size=%d,%d" % (W, H), "file:///" + html_path.replace("\\", "/")],
                   capture_output=True, timeout=180)
    im = Image.open(raw_png).convert("RGB")
    if im.size != (W, H):
        im = im.resize((W, H), Image.LANCZOS)
    im.save(png_path, optimize=True)
    os.remove(raw_png)
    return im.size, os.path.getsize(png_path)


def main():
    grain = grain_uri()
    art = art_uri()
    shot = shot_uri()
    real_shelf = real_uri(REAL_SHELF)
    real_my = real_uri(REAL_MY)
    # 书架真机图裁出继续阅读卡片（含 PDF 书籍），作 PDF 更新点横幅
    real_band = real_uri(REAL_SHELF, crop=(40, 80, 1192, 316))
    jobs = [
        ("xhs-050-cover", cover_body(), art, ""),
        ("xhs-050-features", features_body(), "", shot),
        ("xhs-050-pdf", pdf_body(), "", ""),
        ("xhs-051-news", news_body(), "", ""),
    ]
    for name, body, a, s in jobs:
        html = page(body, grain, a, s)
        html = html.replace("%REAL_SHELF%", real_shelf).replace("%REAL_MY%", real_my).replace("%REAL_BAND%", real_band)
        size, n = render(html, os.path.join(HERE, name + ".html"), os.path.join(HERE, name + ".png"))
        print(name, size, n)


if __name__ == "__main__":
    main()
