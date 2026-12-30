# -*- coding: utf-8 -*-
"""一隅阅读 v0.5.0 → v0.5.2 · 小红书宣传图（3 张，1242×1660，3:4）

全部界面截图来自 0.5.2 构建在模拟器上的真实画面（shots/）：
  feedback-list.png      PW3 模拟器「问题反馈」页（置顶公告 + 官方回复）
  selection-replace.png  PW3 模拟器正文选区工具栏（含「替换」）
  click-regions.png      PW3 模拟器「点击区域设置」九宫格
  reader-page.png        PW3 模拟器正文阅读页（行距与排版）
  library-pdf.png        PW3 模拟器书库页（PDF 书籍与导入入口）
  my-page.png            KPW6 模拟器「我的」页（v0.5.2 / 五档界面字号）

产出（与本脚本同目录）：
  xhs-052-cover.png      封面：Kindle 上，更好读也更顺手
  xhs-052-feedback.png   v0.5.2 新功能：问题反馈
  xhs-052-recap.png      v0.5.0 + v0.5.1 回顾
  以及同名 .html 源稿（内嵌图片，可独立打开）。

用法：python design/yiyu-reading/promo/xhs-052/build_xhs.py
"""
import base64, io, os, random, subprocess
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "shots")
CHROME = r"C:/Program Files/Google/Chrome/Application/chrome.exe"
W, H = 1242, 1660


def real_uri(path):
    im = Image.open(path).convert("RGB")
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
.hero{position:relative;z-index:1;margin-top:34px;text-align:center}
.eyebrow{display:inline-flex;align-items:center;gap:18px;font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:22px;letter-spacing:.26em;color:#B55337;padding-left:.26em}
.eyebrow::before,.eyebrow::after{content:"";width:38px;height:1.5px;background:#B55337;opacity:.75}
h1{margin-top:18px;font-family:"Noto Serif SC",serif;font-weight:700;font-size:112px;line-height:1.14;letter-spacing:.02em;color:#1F3A30}
h1 .accent{color:#C45A38}
.subline{margin-top:14px;font-family:"Noto Serif SC",serif;font-weight:500;font-size:27px;line-height:1.4;letter-spacing:.3em;color:#6D5942;padding-left:.3em}
.features{position:relative;z-index:1;margin-top:38px;display:grid;grid-template-columns:repeat(3,1fr);gap:30px}
.feat{border-top:2px solid rgba(31,58,48,.20);padding-top:15px;display:grid;grid-template-columns:38px 1fr;column-gap:4px}
.feat .num{font-family:"Noto Serif SC",serif;font-weight:700;font-size:17px;letter-spacing:.08em;color:#C45A38;padding-top:9px}
.feat h3{font-family:"Noto Serif SC",serif;font-weight:700;font-size:31px;letter-spacing:.06em;color:#1F3A30;line-height:1.25}
.feat p{grid-column:2;margin-top:6px;font-family:"Noto Sans SC",sans-serif;font-weight:400;font-size:19px;line-height:1.6;letter-spacing:.02em;color:#786650;white-space:pre-line}
.footer{margin-top:auto;padding-top:18px;border-top:1px solid rgba(31,58,48,.16);display:flex;justify-content:space-between;align-items:center}
.footer .sl{font-family:"Noto Serif SC",serif;font-weight:500;font-size:24px;letter-spacing:.24em;color:#6D5942}
.footer .meta{font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:14px;letter-spacing:.26em;color:#8E7C66}
.phone{border-radius:20px;overflow:hidden;box-shadow:0 0 0 2px rgba(31,58,48,.14), 0 14px 30px rgba(58,44,26,.14);background:#fff}
.phone img{display:block;width:100%;height:auto}
.shot-cap{margin-top:8px;text-align:center;font-family:"Noto Sans SC",sans-serif;font-size:14px;letter-spacing:.1em;color:#8E7C66}
/* cover: 4-up screenshots */
.cover-grid{position:relative;z-index:1;margin-top:34px;display:grid;grid-template-columns:repeat(4,1fr);gap:18px}
.cover-grid .phone{width:100%}
/* feedback page */
.fb-layout{position:relative;z-index:1;margin-top:24px;margin-bottom:10px;flex:1;display:flex;gap:34px;align-items:stretch}
.fb-shot{flex:0 0 536px}
.fb-shot .phone{width:536px}
.fb-side{flex:1;display:flex;flex-direction:column;gap:16px}
.fb-item{flex:1;display:flex;flex-direction:column;justify-content:center;background:rgba(255,255,255,.55);border:1.5px solid rgba(31,58,48,.15);border-radius:20px;padding:18px 26px}
.fb-item .k{font-family:"Noto Sans SC",sans-serif;font-weight:600;font-size:15px;letter-spacing:.16em;color:#C45A38}
.fb-item h3{margin-top:5px;font-family:"Noto Serif SC",serif;font-weight:700;font-size:32px;letter-spacing:.04em;color:#1F3A30;line-height:1.25}
.fb-item p{margin-top:7px;font-family:"Noto Sans SC",sans-serif;font-weight:400;font-size:19.5px;line-height:1.62;color:#6D5942}
.tip{position:relative;z-index:1;margin-top:18px;text-align:center;font-family:"Noto Sans SC",sans-serif;font-size:17px;letter-spacing:.1em;color:#8E7C66}
/* recap page */
.f-grid{position:relative;z-index:1;margin-top:24px;display:grid;grid-template-columns:repeat(2,1fr);gap:18px}
.f-card{background:rgba(255,255,255,.52);border:1.5px solid rgba(31,58,48,.16);border-radius:20px;padding:16px 24px 18px}
.f-card .k{font-family:"Noto Sans SC",sans-serif;font-weight:600;font-size:15px;letter-spacing:.16em;color:#C45A38}
.f-card h3{margin-top:5px;font-family:"Noto Serif SC",serif;font-weight:700;font-size:31px;letter-spacing:.04em;color:#1F3A30;line-height:1.25}
.f-card p{margin-top:7px;font-family:"Noto Sans SC",sans-serif;font-weight:400;font-size:19px;line-height:1.6;color:#6D5942}
.recap-strip{position:relative;z-index:1;margin-top:24px;display:flex;justify-content:center;align-items:flex-start;gap:24px}
.recap-strip .phone{width:342px}
.recap-notes2{position:relative;z-index:1;margin-top:18px;display:grid;grid-template-columns:1fr 1fr;gap:28px}
.recap-notes2 .note{padding-top:12px;border-top:1px solid rgba(31,58,48,.14);font-family:"Noto Sans SC",sans-serif;font-size:18.5px;line-height:1.62;color:#5C4C39}
.recap-notes2 .note b{color:#1F3A30;font-weight:600}
"""


def page(body, grain):
    html = ('<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8">'
            '<title>一隅阅读 v0.5.2 · 小红书</title><style>%s</style></head><body>'
            '<div class="poster"><div class="grain"></div>%s</div></body></html>' % (CSS, body))
    return html.replace("%GRAIN%", grain)


def header(pill):
    return ('<div class="header"><div class="brand"><div class="wm"><span class="w1">一隅</span><span class="w2">阅读</span></div>'
            '<div class="brand-en">YIYU READING</div></div><div class="pill">%s</div></div>' % pill)


def footer(meta):
    return ('<div class="footer"><div class="sl">一隅阅读</div>'
            '<div class="meta">YIYU READING · %s</div></div>' % meta)


def cover_body():
    return header("v0.5.2 更新") + """
<div class="hero">
  <div class="eyebrow">0.4.2 之后的三次更新</div>
  <h1>Kindle 上<br>更好读，也更<span class="accent">顺手</span></h1>
  <div class="subline">静守一隅，沉浸阅读</div>
</div>
<div class="cover-grid">
  <div><div class="phone"><img src="%FB%" alt="问题反馈"></div><div class="shot-cap">问题反馈</div></div>
  <div><div class="phone"><img src="%SEL%" alt="选区替换"></div><div class="shot-cap">选区「替换」</div></div>
  <div><div class="phone"><img src="%CLICK%" alt="点击区域设置"></div><div class="shot-cap">九宫格点击区域</div></div>
  <div><div class="phone"><img src="%MY%" alt="五档界面字号"></div><div class="shot-cap">五档界面字号</div></div>
</div>
<div class="features">
  <div class="feat"><div class="num">01</div><h3>问题反馈</h3><p>应用内看未解决问题、官方回复与置顶公告</p></div>
  <div class="feat"><div class="num">02</div><h3>PDF 与排版</h3><p>三种适配、五档字号、九宫格点击区域</p></div>
  <div class="feat"><div class="num">03</div><h3>更快更省电</h3><p>取消开屏停留，优化唤醒与刷新</p></div>
</div>
""" + footer("v0.5.2")


def feedback_body():
    return header("v0.5.2 新功能") + """
<div class="hero" style="text-align:left;margin-top:30px">
  <div class="eyebrow" style="font-size:20px">v0.5.2 · 问题反馈</div>
  <h1 style="font-size:96px;margin-top:12px;text-align:left">有问题，<span class="accent">直接说</span></h1>
</div>
<div class="fb-layout">
  <div class="fb-shot">
    <div class="phone"><img src="%FB%" alt="问题反馈列表"></div>
    <div class="shot-cap">模拟器实拍 · 问题反馈列表</div>
  </div>
  <div class="fb-side">
    <div class="fb-item"><div class="k">01 · 应用内查看</div><h3>我的反馈，一目了然</h3><p>「全部未解决 / 我的」两个视图，自己提交的反馈一眼找到。</p></div>
    <div class="fb-item"><div class="k">02 · 官方回复</div><h3>处理进度随时更新</h3><p>待处理、已确认、处理中与官方回复，都更新在卡片里。</p></div>
    <div class="fb-item"><div class="k">03 · 置顶公告</div><h3>重要通知不错过</h3><p>有公告时黑底横幅置顶，没有则自动隐藏不占位。</p></div>
    <div class="fb-item"><div class="k">04 · 还有这些</div><h3>更快，也更省电</h3><p>取消开屏停留、优化后台唤醒，顺手修正行距、横屏翻页与目录顺序。</p></div>
  </div>
</div>
<div class="tip">支持已越狱的 Kindle Paperwhite 3 及更新机型 · 安装包与图文教程见 GitHub 发布页</div>
""" + footer("v0.5.2")


def recap_body():
    return header("v0.5.0 + v0.5.1") + """
<div class="hero" style="text-align:left;margin-top:28px">
  <div class="eyebrow" style="font-size:20px">0.4.2 之后 · 前半程更新</div>
  <h1 style="font-size:84px;margin-top:12px;text-align:left">阅读体验，<span class="accent">一次补齐</span></h1>
</div>
<div class="f-grid">
  <div class="f-card"><div class="k">01 · PDF</div><h3>PDF 也能读了</h3><p>三种适配与横屏双页，裁白边、画面调节、主题目录都有。</p></div>
  <div class="f-card"><div class="k">02 · 字号</div><h3>五档界面字号</h3><p>小到大五档统一全页面，大字排版也不重叠。</p></div>
  <div class="f-card"><div class="k">03 · 交互</div><h3>九宫格点击区域</h3><p>正文九格逐格自定义动作，翻页、菜单、目录随心配。</p></div>
  <div class="f-card"><div class="k">04 · 书库</div><h3>导入自动归类</h3><p>导入时按第一级子目录自动归入分类。</p></div>
</div>
<div class="recap-strip">
  <div><div class="phone"><img src="%LIB%" alt="书库 PDF"></div><div class="shot-cap">书库 · PDF 与导入</div></div>
  <div><div class="phone"><img src="%CLICK%" alt="点击区域设置"></div><div class="shot-cap">九宫格点击区域</div></div>
  <div><div class="phone"><img src="%SEL%" alt="选区工具栏"></div><div class="shot-cap">选区「替换」</div></div>
</div>
<div class="recap-notes2">
  <div class="note"><b>正文选区「替换」</b>：选中文字即可新建或编辑替换规则，保存后立即生效。</div>
  <div class="note"><b>更新检测更直接</b>：默认跟随 GitHub Release 最新清单，新版本发布即可检测。</div>
</div>
<div class="tip">支持已越狱的 Kindle Paperwhite 3 及更新机型 · 安装包与图文教程见 GitHub 发布页</div>
""" + footer("v0.5.2")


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
    shots = {name.upper(): real_uri(os.path.join(SHOTS, name + ".png"))
             for name in ("feedback-list", "selection-replace", "click-regions",
                          "my-page", "library-pdf", "reader-page")}
    jobs = [
        ("xhs-052-cover", cover_body()),
        ("xhs-052-feedback", feedback_body()),
        ("xhs-052-recap", recap_body()),
    ]
    for name, body in jobs:
        html = page(body, grain)
        html = html.replace("%FB%", shots["FEEDBACK-LIST"])
        html = html.replace("%SEL%", shots["SELECTION-REPLACE"])
        html = html.replace("%CLICK%", shots["CLICK-REGIONS"])
        html = html.replace("%MY%", shots["MY-PAGE"])
        html = html.replace("%LIB%", shots["LIBRARY-PDF"])
        html = html.replace("%READER%", shots["READER-PAGE"])
        size, n = render(html, os.path.join(HERE, name + ".html"), os.path.join(HERE, name + ".png"))
        print(name, size, n)


if __name__ == "__main__":
    main()
