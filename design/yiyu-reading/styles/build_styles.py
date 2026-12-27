# -*- coding: utf-8 -*-
"""一隅阅读 · 四种插画风格 logo 生成脚本（600×900 竖版）

原料：raw/s1-cozy-flat.png、raw/s2-lineart.png、raw/s3-guofeng.png、raw/s4-midcentury.png
      （均由 sn-image-base / sn-image-generate 生成，sensenova-u1.6-lite，2k，1:1）
后期：裁切与圆角 → 与思源宋体 Noto Serif SC 字标合成 → 600×900 PNG；
      由彩色稿转单通道灰阶 logo-*-eink.png；最后渲染 overview.png 总览。
用法：python design/yiyu-reading/styles/build_styles.py
"""
import os, base64, subprocess, importlib.util
from PIL import Image, ImageDraw, ImageOps

HERE = os.path.dirname(os.path.abspath(__file__))
BASE = os.path.dirname(HERE)  # design/yiyu-reading
RAW = os.path.join(HERE, "raw")

spec = importlib.util.spec_from_file_location("yb", os.path.join(BASE, "build.py"))
yb = importlib.util.module_from_spec(spec); spec.loader.exec_module(yb)
CHROME = yb.CHROME
f700, f330, f400, f500 = yb.face("serif", 700), yb.face("serif", 330), yb.face("serif", 400), yb.face("serif", 500)

W, H = 600, 900
ILLU_BOX = 504
ILLU_X = (W - ILLU_BOX) // 2
ILLU_Y = 66
WC_Y, EN_Y, RULE_Y, SL_Y = 665, 721, 744, 777
WM1, WM2 = 96, 76
WM_T1, WM_T2 = 4, 8
WM_GAP = 28
EN_TEXT, EN_SIZE, EN_TRACK = "YIYU READING", 12, 6.4
SL_TEXT, SL_SIZE, SL_TRACK = "静守一隅，沉浸阅读", 20, 6.5

STYLES = {
    "cozy": dict(
        src="s1-cozy-flat.png", letter="A", name="暖橘绘本", en="COZY STORYBOOK",
        desc="灯下银渐层伏在摊开的书上，茶杯、绿植与圆窗新月；奶油暖橘色调，最治愈、最亲切。",
        palette=["#FEF6EA", "#F2B98D", "#C66946", "#7D927C", "#442E25", "#C4C9CC"],
        bg=(254, 246, 234), ink=(68, 46, 37), sub=(139, 113, 96), accent=(198, 105, 70),
        crop=(119, 262, 1932, 1771), fit="width", radius=26,
    ),
    "lineart": dict(
        src="s2-lineart.png", letter="B", name="奶油线描", en="CREAM LINE ART",
        desc="细棕线描的扶手椅阅读角：搭毯、落地灯、窗帘、地毯上蜷睡着一只银渐层与茶；留白充足，安静克制。",
        palette=["#FEF8EC", "#F3D9C0", "#BE704C", "#8FA8B4", "#42342A", "#C4C9CC"],
        bg=(254, 248, 236), ink=(66, 52, 42), sub=(139, 122, 107), accent=(190, 112, 76),
        crop=(398, 400, 1656, 1658), fit="width", radius=24,
    ),
    "guofeng": dict(
        src="s3-guofeng.png", letter="C", name="东方淡彩", en="LIGHT GUOFENG",
        desc="月洞门内远山、暖日与朱红灯笼，案上摊开的书、青瓷与梅枝；宣纸留白，诗意通透。",
        palette=["#FDF7EB", "#BCD3D8", "#C35A44", "#F2CFA0", "#34424A"],
        bg=(253, 247, 235), ink=(52, 66, 74), sub=(108, 124, 131), accent=(195, 90, 68),
        crop=(463, 228, 1776, 1816), fit="height", radius=0,
    ),
    "midcentury": dict(
        src="s4-midcentury.png", letter="D", name="中古色块", en="MID-CENTURY POSTER",
        desc="墨绿拱窗里姜黄扶手椅上坐着闭着眼侧身看书的小女孩，窗外是深蓝夜色与一弯新月，弧线落地灯亮着暖光，脚边蜷睡着一只银渐层；复古海报味。",
        palette=["#FEF0DB", "#1F3A30", "#E0A128", "#C45A38", "#8EA5B6", "#C4C9CC"],
        bg=(254, 240, 219), ink=(31, 58, 48), sub=(112, 94, 72), accent=(196, 90, 56),
        crop=(113, 110, 1935, 1932), fit="width", radius=22,
    ),
}
ORDER = ["cozy", "lineart", "guofeng", "midcentury"]


def rgb(c):
    return "rgb(%d,%d,%d)" % c


def rounded(img, radius):
    w, h = img.size
    ss = 4
    mask = Image.new("L", (w * ss, h * ss), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, w * ss - 1, h * ss - 1), radius=radius * ss, fill=255)
    mask = mask.resize((w, h), Image.LANCZOS)
    out = img.convert("RGBA")
    out.putalpha(mask)
    return out


def prep_art(key, st):
    src = Image.open(os.path.join(RAW, st["src"])).convert("RGB")
    cr = src.crop(st["crop"])
    cw, ch = cr.size
    if st["fit"] == "width":
        dw = ILLU_BOX
        dh = int(round(ch * dw / float(cw)))
    else:
        dh = ILLU_BOX
        dw = int(round(cw * dh / float(ch)))
    big = cr.resize((dw * 2, dh * 2), Image.LANCZOS)
    if st["radius"]:
        big = rounded(big, st["radius"] * 2)
    return big, dw, dh


def build_logo(key, st):
    art_big, dw, dh = prep_art(key, st)
    x = (W - dw) // 2
    y = ILLU_Y + (ILLU_BOX - dh) // 2
    # 字标：一隅 700 / 96，阅读 330 / 76，同一基线，整体墨迹居中于 WC_Y
    _, bb1, _ = yb.text_paths(f700, "一隅", WM1, WM_T1, "#000000")
    _, bb2, _ = yb.text_paths(f330, "阅读", WM2, WM_T2, "#000000")
    w1, w2 = bb1[2] - bb1[0], bb2[2] - bb2[0]
    total = w1 + WM_GAP + w2
    left = (W - total) / 2.0
    top, bot = min(bb1[1], bb2[1]), max(bb1[3], bb2[3])
    base = WC_Y - (top + bot) / 2.0
    ink = rgb(st["ink"])
    p1, _ = yb.char_run(f700, "一隅", WM1, left - bb1[0], base, WM_T1, ink)
    p2, _ = yb.char_run(f330, "阅读", WM2, left + w1 + WM_GAP - bb2[0], base, WM_T2, ink)
    en, _ = yb.place(f500, EN_TEXT, EN_SIZE, EN_TRACK, rgb(st["sub"]), cx=W / 2.0, cy=EN_Y)
    rule = ('<line x1="%.1f" y1="%d" x2="%.1f" y2="%d" stroke="%s" stroke-width="1.2" stroke-linecap="round"/>'
            % (W / 2 - 22, RULE_Y, W / 2 + 22, RULE_Y, rgb(st["accent"])))
    sl, _ = yb.place(f400, SL_TEXT, SL_SIZE, SL_TRACK, rgb(st["sub"]), cx=W / 2.0, cy=SL_Y)
    # 2x 画布输出，内嵌 2x 插画
    import io
    buf = io.BytesIO()
    art_big.save(buf, format="PNG", optimize=True)
    b64 = base64.b64encode(buf.getvalue()).decode()
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" width="600" height="900" viewBox="0 0 600 900">'
           '<rect width="600" height="900" fill="%s"/>'
           '<image href="data:image/png;base64,%s" x="%d" y="%d" width="%d" height="%d"/>'
           '%s%s%s%s%s</svg>' % (rgb(st["bg"]), b64, x, y, dw, dh, p1, p2, en, rule, sl))
    html = ('<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8"><title>一隅阅读 · %s</title>'
            '<style>html,body{margin:0;padding:0;width:600px;height:900px;overflow:hidden;background:%s}'
            'svg{display:block}</style></head><body>%s</body></html>' % (key, rgb(st["bg"]), svg))
    hp = os.path.join(HERE, "_tmp_%s.html" % key)
    open(hp, "w", encoding="utf-8").write(html)
    raw = os.path.join(HERE, "_raw_%s.png" % key)
    out = os.path.join(HERE, "logo-%s.png" % key)
    for p in (raw, out):
        if os.path.exists(p):
            os.remove(p)
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=2",
                    "--screenshot=" + raw, "--window-size=600,900", "file:///" + hp.replace("\\", "/")],
                   capture_output=True, timeout=180)
    Image.open(raw).convert("RGB").resize((W, H), Image.LANCZOS).save(out, optimize=True)
    os.remove(raw); os.remove(hp)
    # 单通道灰阶版（轻微展开对比，适配 16 级灰阶）
    eink = ImageOps.autocontrast(Image.open(out).convert("L"), cutoff=(0.5, 0.5))
    eink.save(os.path.join(HERE, "logo-%s-eink.png" % key), optimize=True)
    print("logo-%s.png" % key, "art", (x, y, dw, dh), "wordmark", round(total, 1), "| eink", eink.mode, eink.size)


OVERVIEW = '''<!DOCTYPE html>
<html lang="zh-CN"><head><meta charset="utf-8"><title>一隅阅读 · 四种插画风格</title>
<style>
*{box-sizing:border-box;margin:0;padding:0}
body{background:#F5F0E6;color:#2B2622;font-family:"Noto Serif SC",serif;-webkit-font-smoothing:antialiased}
.sheet{width:1400px;margin:0 auto;background:#F5F0E6;padding:54px 64px 42px;overflow:hidden}
.eyebrow{font-size:10.5px;letter-spacing:.38em;color:#8C8277}
.head{display:flex;align-items:flex-end;justify-content:space-between;border-bottom:1px solid rgba(43,38,34,.16);padding-bottom:22px}
h1{font-size:46px;font-weight:600;letter-spacing:.07em;line-height:1.15;margin-top:12px}
.head small{display:inline-block;font-size:11px;font-weight:500;letter-spacing:.46em;color:#8C8277;margin-left:18px;vertical-align:.5em}
.headright{text-align:right;font-size:13px;line-height:1.95;color:#6F665C}
.headright b{color:#2B2622;font-weight:600}
.lead{font-size:14.5px;line-height:1.95;color:#6F665C;margin-top:18px;max-width:1150px}
.lead b{color:#2B2622;font-weight:600}
.grid{display:flex;gap:24px;margin-top:26px}
.col{width:300px;flex:0 0 300px}
.shot{border:1px solid rgba(43,38,34,.12);line-height:0;background:#FEF8EE}
.shot img{width:300px;height:450px;display:block}
.meta{margin-top:12px;display:flex;align-items:baseline;gap:8px}
.letter{font-size:11px;letter-spacing:.08em;color:#A26850;font-weight:600}
.nm{font-size:21px;font-weight:600;letter-spacing:.06em}
.en{font-size:9.5px;letter-spacing:.22em;color:#8C8277;margin-left:auto}
.desc{font-size:12.5px;line-height:1.85;color:#6F665C;margin-top:7px;min-height:70px}
.file{font-size:10.5px;letter-spacing:.06em;color:#8C8277;margin-top:6px}
.dots{display:flex;gap:6px;margin-top:9px}
.dot{width:18px;height:18px;border-radius:50%;border:1px solid rgba(43,38,34,.12)}
.footer{margin-top:34px;padding-top:13px;border-top:1px solid rgba(43,38,34,.16);font-size:10.5px;letter-spacing:.2em;color:#8C8277;display:flex;justify-content:space-between}
</style></head><body><div class="sheet">
  <div class="head">
    <div>
      <div class="eyebrow">BRAND IDENTITY · ILLUSTRATED LOGO STUDIES</div>
      <h1>一隅阅读 · 四种插画风格<small>YIYU READING</small></h1>
    </div>
    <div class="headright"><b>600 × 900 竖版</b><br>统一思源宋体字标<br>另附单通道灰阶版</div>
  </div>
  <div class="lead">
    四版共用同一套字标：中文 <b>思源宋体 Noto Serif SC</b>（「一隅」700 / 96px，「阅读」330 / 76px），英文小标与标语同族；
    仅插画气质与配色不同——治愈绘本、奶油线描、东方淡彩、中古海报，供选型。
  </div>
  <div class="grid">{{CARDS}}</div>
  <div class="footer"><span>一隅阅读 · 插画 logo 风格稿 · 设计稿未落地</span><span>静守一隅，沉浸阅读</span></div>
</div></body></html>'''


def build_overview():
    cards = []
    for k in ORDER:
        st = STYLES[k]
        dots = "".join('<span class="dot" style="background:%s"></span>' % c for c in st["palette"])
        cards.append(
            '<div class="col"><div class="shot"><img src="logo-%s.png" width="300" height="450" alt="%s"></div>'
            '<div class="meta"><span class="letter">%s</span><span class="nm">%s</span><span class="en">%s</span></div>'
            '<div class="desc">%s</div>'
            '<div class="file">logo-%s.png / -eink.png</div>'
            '<div class="dots">%s</div></div>'
            % (k, st["name"], st["letter"], st["name"], st["en"], st["desc"], k, dots))
    html = OVERVIEW.replace("{{CARDS}}", "".join(cards))
    hp = os.path.join(HERE, "overview.html")
    open(hp, "w", encoding="utf-8").write(html)
    raw = os.path.join(HERE, "_raw_overview.png")
    if os.path.exists(raw):
        os.remove(raw)
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=2",
                    "--screenshot=" + raw, "--window-size=1400,1600", "file:///" + hp.replace("\\", "/")],
                   capture_output=True, timeout=180)
    im = Image.open(raw).convert("RGB")
    bg = (245, 240, 230)
    px = im.load(); w, h = im.size
    last = 0
    for y in range(h - 1, -1, -1):
        same = True
        for x in range(0, w, 4):
            if px[x, y] != bg:
                same = False; break
        if not same:
            last = y; break
    crop_h = last + 1 + 42 * 2
    im.crop((0, 0, w, crop_h)).save(os.path.join(HERE, "overview.png"), optimize=True)
    os.remove(raw)
    print("overview.png", (w, crop_h))


def main():
    for k in ORDER:
        build_logo(k, STYLES[k])
    build_overview()


if __name__ == "__main__":
    main()
