# -*- coding: utf-8 -*-
"""一隅阅读 · 小红书宣传海报生成脚本（1242×1660，3:4）

原料：raw/poster-art-4x3-cat.png（sn-image-generate 生成、sn-image-edit 调猫）
      raw/poster-art-4x3.png（首次生成原始稿，留档）
前期由 sn-image-base 生成无字主插画；文字由本脚本以思源宋体/思源黑体精确排版，
经 Chrome 无头 2× 渲染后缩到 1242×1660。

用法：python design/yiyu-reading/poster/build_poster.py
"""
import base64, io, os, random, subprocess
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
RAW = os.path.join(HERE, "raw")
CHROME = r"C:/Program Files/Google/Chrome/Application/chrome.exe"
W, H = 1242, 1660


def trim_border(im):
    """裁掉生成图自带的奶油色外边框。"""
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


def prep_art():
    src = Image.open(os.path.join(RAW, "poster-art-4x3-cat.png"))
    im = trim_border(src)
    w, h = im.size
    # 居中裁成 4:3
    tw, th = w, int(round(w * 3 / 4))
    if th > h:
        th, tw = h, int(round(h * 4 / 3))
    x0, y0 = (w - tw) // 2, (h - th) // 2
    im = im.crop((x0, y0, x0 + tw, y0 + th))
    card = im.resize((1600, 1200), Image.LANCZOS)
    card.save(os.path.join(RAW, "poster-art-card.png"), optimize=True)
    buf = io.BytesIO()
    card.save(buf, "JPEG", quality=95, subsampling=1, optimize=True)
    return "data:image/jpeg;base64," + base64.b64encode(buf.getvalue()).decode(), im.size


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


HTML = r"""<!DOCTYPE html>
<html lang="zh-CN"><head><meta charset="utf-8"><title>一隅阅读 · 小红书宣传海报</title>
<style>
*{margin:0;padding:0;box-sizing:border-box;}
html,body{width:1242px;height:1660px;overflow:hidden;}
body{background:#F8EDD9;color:#1F3A30;font-family:"Noto Serif SC",serif;-webkit-font-smoothing:antialiased;text-rendering:geometricPrecision;}
.poster{position:relative;width:1242px;height:1660px;padding:58px 84px 48px;display:flex;flex-direction:column;overflow:hidden;
  background:
    radial-gradient(1100px 700px at 84% 6%, rgba(224,161,40,.22), rgba(224,161,40,0) 62%),
    radial-gradient(900px 620px at 10% 97%, rgba(196,90,56,.10), rgba(196,90,56,0) 65%),
    linear-gradient(180deg,#FAF0DE 0%,#F7EAD4 100%);}
.grain{position:absolute;inset:0;z-index:9;pointer-events:none;background-image:url("%GRAIN%");background-size:160px 160px;opacity:.7;mix-blend-mode:multiply;}

.header{position:relative;z-index:1;display:flex;justify-content:space-between;align-items:center;height:64px;}
.brand{display:flex;align-items:center;gap:20px;}
.wm{display:flex;align-items:baseline;gap:11px;font-family:"Noto Serif SC",serif;line-height:1;letter-spacing:.04em;color:#1F3A30;}
.wm .w1{font-weight:700;font-size:45px;}
.wm .w2{font-weight:340;font-size:45px;}
.brand-en{font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:12px;letter-spacing:.46em;color:#8C7B64;padding-top:9px;}
.pill{font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:20px;letter-spacing:.14em;color:#F8EDD9;background:#1F3A30;border-radius:999px;padding:13px 27px 14px 29px;}

.hero{position:relative;z-index:1;margin-top:42px;text-align:center;}
.eyebrow{display:inline-flex;align-items:center;gap:18px;font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:22px;letter-spacing:.28em;color:#B55337;padding-left:.28em;}
.eyebrow::before,.eyebrow::after{content:"";width:38px;height:1.5px;background:#B55337;opacity:.75;}
h1{margin-top:24px;font-family:"Noto Serif SC",serif;font-weight:700;font-size:126px;line-height:1.13;letter-spacing:.02em;color:#1F3A30;}
h1 .accent{color:#C45A38;}
.subline{margin-top:22px;font-family:"Noto Serif SC",serif;font-weight:500;font-size:30px;line-height:1.4;letter-spacing:.3em;color:#6D5942;padding-left:.3em;}

.card{position:relative;z-index:1;margin:32px auto 0;width:1074px;height:760px;border-radius:34px;overflow:hidden;box-shadow:0 0 0 2px rgba(31,58,48,.12);background:#E7DAC3;}
.card img{display:block;width:100%;height:100%;object-fit:cover;object-position:center 58%;}

.features{position:relative;z-index:1;margin-top:32px;display:grid;grid-template-columns:repeat(3,1fr);gap:30px;}
.feat{border-top:2px solid rgba(31,58,48,.20);padding-top:15px;display:grid;grid-template-columns:38px 1fr;column-gap:4px;}
.feat .num{font-family:"Noto Serif SC",serif;font-weight:700;font-size:17px;letter-spacing:.08em;color:#C45A38;padding-top:9px;}
.feat h3{font-family:"Noto Serif SC",serif;font-weight:700;font-size:29px;letter-spacing:.06em;color:#1F3A30;line-height:1.25;}
.feat p{grid-column:2;margin-top:6px;font-family:"Noto Sans SC",sans-serif;font-weight:400;font-size:18.5px;line-height:1.6;letter-spacing:.02em;color:#786650;white-space:pre-line;}

.footer{margin-top:auto;padding-top:18px;border-top:1px solid rgba(31,58,48,.16);display:flex;justify-content:space-between;align-items:center;}
.footer .sl{font-family:"Noto Serif SC",serif;font-weight:500;font-size:24px;letter-spacing:.24em;color:#6D5942;}
.footer .meta{font-family:"Noto Sans SC",sans-serif;font-weight:500;font-size:14px;letter-spacing:.26em;color:#8E7C66;}
</style></head>
<body><div class="poster">
  <div class="grain"></div>
  <div class="header">
    <div class="brand">
      <div class="wm"><span class="w1">一隅</span><span class="w2">阅读</span></div>
      <div class="brand-en">YIYU READING</div>
    </div>
    <div class="pill">KINDLE 原生墨水屏</div>
  </div>

  <div class="hero">
    <div class="eyebrow">给 Kindle 用户的中文阅读器</div>
    <h1>把 Kindle<br>变成你的<span class="accent">书房</span></h1>
    <div class="subline">静守一隅，沉浸阅读</div>
  </div>

  <div class="card"><img src="%ART%" alt="一隅阅读 · 阅读角插画"></div>

  <div class="features">
    <div class="feat">
      <div class="num">01</div>
      <h3>多格式阅读</h3>
      <p>EPUB · TXT · MOBI · AZW3
封面、插图与排版完整保留</p>
    </div>
    <div class="feat">
      <div class="num">02</div>
      <h3>云端书库</h3>
      <p>飞牛书库 · OPDS 书库
BookOrbit · 书架与阅读统计</p>
    </div>
    <div class="feat">
      <div class="num">03</div>
      <h3>Wi-Fi 传书</h3>
      <p>电脑浏览器直传
本地备份与恢复</p>
    </div>
  </div>

  <div class="footer">
    <div class="sl">一隅阅读</div>
    <div class="meta">YIYU READING · v0.3.140</div>
  </div>
</div></body></html>
"""


def main():
    art_uri, art_size = prep_art()
    grain = grain_uri()
    html = HTML.replace("%ART%", art_uri).replace("%GRAIN%", grain)
    html_path = os.path.join(HERE, "poster-xiaohongshu.html")
    with open(html_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(html)

    raw_png = os.path.join(RAW, "_tmp_poster_raw.png")
    out_png = os.path.join(HERE, "poster-xiaohongshu.png")
    for p in (raw_png, out_png):
        if os.path.exists(p):
            os.remove(p)
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
                    "--force-device-scale-factor=2",
                    "--screenshot=" + raw_png,
                    "--window-size=%d,%d" % (W, H),
                    "file:///" + html_path.replace("\\", "/")],
                   capture_output=True, timeout=180)
    im = Image.open(raw_png).convert("RGB")
    if im.size != (W, H):
        im = im.resize((W, H), Image.LANCZOS)
    im.save(out_png, optimize=True)
    os.remove(raw_png)
    print("art crop size", art_size, "-> card 4:3 1600x1200")
    print("saved", out_png, im.size, os.path.getsize(out_png))


if __name__ == "__main__":
    main()
