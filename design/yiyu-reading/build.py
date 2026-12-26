# -*- coding: utf-8 -*-
"""一隅阅读 · 品牌标志生成器

用法：python design/yiyu-reading/build.py
依赖：fontTools（字形转曲）、Pillow、本机 Chrome 无头渲染。

产物（全部为竖版 600x900 标志 + 512x512 图标）：
  logo.html / logo.png            600x900 主标志（纸色正片）
  logo-eink.html / logo-eink.png  600x900 电子墨水灰阶版（单通道纯灰阶、无纸纹）
  logo-dark.html / logo-dark.png  600x900 夜间反白版
  icon.html / icon.png            512x512 透明底应用图标（朱印「隅」）
  logo.svg / logo-eink.svg / logo-dark.svg / icon.svg   矢量版（纯路径、无字体依赖）
  brand.html / brand.png          品牌说明页
"""
import os
import subprocess

from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.boundsPen import BoundsPen
from fontTools.varLib import instancer
from PIL import Image

ROOT = os.path.dirname(os.path.abspath(__file__))
CHROME = r"C:/Program Files/Google/Chrome/Application/chrome.exe"
FONT_SERIF = r"C:/Windows/Fonts/NotoSerifSC-VF.ttf"
FONT_SANS = r"C:/Windows/Fonts/NotoSansSC-VF.ttf"

# 色彩系统（承接 design/brand）
INK = "#141311"
INK2 = "#4F4D47"
INK3 = "#85817A"
ACCENT = "#A8382A"
PAPER = "#F6F2E8"
CREAM = "#F8F4EA"

W, H = 600, 900          # 竖版画布：600 宽 × 900 高

# ---------------- 字形转曲 ----------------

class Face:
    def __init__(self, path, weight):
        self.weight = weight
        self.font = instancer.instantiateVariableFont(TTFont(path), {"wght": weight}, inplace=True)
        self.gs = self.font.getGlyphSet()
        self.cmap = self.font.getBestCmap()
        self.hmtx = self.font["hmtx"]
        self.upem = self.font["head"].unitsPerEm
        self._cache = {}

    def data(self, ch):
        if ch not in self._cache:
            name = self.cmap.get(ord(ch))
            if name is None:
                raise KeyError("missing glyph: %r" % ch)
            pen = SVGPathPen(self.gs)
            self.gs[name].draw(pen)
            bp = BoundsPen(self.gs)
            self.gs[name].draw(bp)
            self._cache[ch] = (pen.getCommands(), self.hmtx[name][0], bp.bounds or (0, 0, 0, 0))
        return self._cache[ch]


_face_cache = {}

def face(kind, weight):
    key = (kind, weight)
    if key not in _face_cache:
        _face_cache[key] = Face(FONT_SERIF if kind == "serif" else FONT_SANS, weight)
    return _face_cache[key]


def text_paths(f, text, size, tracking=0.0, color=INK):
    s = size / f.upem
    x = 0.0
    minx = miny = 1e9
    maxx = maxy = -1e9
    parts = []
    for i, ch in enumerate(text):
        if ch == " ":
            x += f.hmtx[f.cmap[ord(" ")]][0] * s + tracking
            continue
        d, adv, (x0, y0, x1, y1) = f.data(ch)
        parts.append('<path d="%s" transform="translate(%.2f,0) scale(%.6f,%.6f)" fill="%s"/>'
                     % (d, x, s, -s, color))
        minx = min(minx, x + x0 * s)
        maxx = max(maxx, x + x1 * s)
        miny = min(miny, -y1 * s)
        maxy = max(maxy, -y0 * s)
        x += adv * s + (tracking if i < len(text) - 1 else 0.0)
    return "".join(parts), (minx, miny, maxx, maxy), x


def place(f, text, size, tracking, color, cx=None, cy=None, left=None, baseline=None):
    paths, bb, _ = text_paths(f, text, size, tracking, color)
    if left is not None:
        dx = left - bb[0]
    elif cx is not None:
        dx = cx - (bb[0] + bb[2]) / 2.0
    else:
        dx = 0.0
    if baseline is not None:
        dy = baseline
    elif cy is not None:
        dy = cy - (bb[1] + bb[3]) / 2.0
    else:
        dy = 0.0
    box = (bb[0] + dx, bb[1] + dy, bb[2] + dx, bb[3] + dy)
    return '<g transform="translate(%.2f,%.2f)">%s</g>' % (dx, dy, paths), box


def char_run(f, text, size, x, baseline, tracking, color):
    s = size / f.upem
    parts = []
    boxes = []
    for ch in text:
        d, adv, (x0, y0, x1, y1) = f.data(ch)
        parts.append('<path d="%s" transform="translate(%.2f,%.2f) scale(%.6f,%.6f)" fill="%s"/>'
                     % (d, x, baseline, s, -s, color))
        boxes.append((x + x0 * s, baseline - y1 * s, x + x1 * s, baseline - y0 * s))
        x += adv * s + tracking
    return "".join(parts), boxes


def bbox_of(boxes):
    return (min(b[0] for b in boxes), min(b[1] for b in boxes),
            max(b[2] for b in boxes), max(b[3] for b in boxes))


# ---------------- 竖版标志主锁定 ----------------
# 竖版阅读顺序：上行「一隅」（重）→ 下行「阅读」（轻）+ 右侧朱印「隅」
WM_SIZE_1, WM_SIZE_2 = 212, 160      # 一隅 / 阅读
WM_TRACK_1, WM_TRACK_2 = 4, 14       # 字距
GAP_2_SEAL_MIN = 22                  # 「读」与朱印的最小间距（行二按整块右缘齐线补足）
SEAL_SIZE = 56
Y_EYEBROW = 118                      # 顶部英文小标中心
Y_CENTER_1 = 345                     # 「一隅」墨迹中心（上行视觉重心）
LINE_GAP = 46                        # 上行墨迹底 → 下行墨迹顶
RULE_GAP = 62                        # 下行墨迹底 → 短发丝线
SLOGAN_GAP = 56                      # 发丝线 → 标语中心
EYEBROW = "YIYU READING"
SLOGAN = "静守一隅，沉浸阅读"


def lockup_elements(theme):
    """返回 600x900 画布上的标志元素（不含背景与角标）。"""
    f1 = face("serif", 700)
    f2 = face("serif", 330)
    f4 = face("serif", 400)
    fs = face("sans", 500)

    # 先量墨迹宽度，令两行构成等宽的竖版字块
    _, bb1, _ = text_paths(f1, "一隅", WM_SIZE_1, WM_TRACK_1, theme["ink"])
    _, bb2, _ = text_paths(f2, "阅读", WM_SIZE_2, WM_TRACK_2, theme["ink"])
    w1 = bb1[2] - bb1[0]
    w2 = bb2[2] - bb2[0]
    group2 = w2 + GAP_2_SEAL_MIN + SEAL_SIZE
    block_w = max(w1, group2)
    left = (W - block_w) / 2.0

    # 上行「一隅」：墨迹中心落在 Y_CENTER_1，左缘齐块左
    b1 = Y_CENTER_1 - (bb1[1] + bb1[3]) / 2.0
    p1, boxes1 = char_run(f1, "一隅", WM_SIZE_1, left - bb1[0], b1, WM_TRACK_1, theme["ink"])
    abs1 = bbox_of(boxes1)

    # 下行「阅读」：左缘齐块左
    top2 = abs1[3] + LINE_GAP
    b2 = top2 - bb2[1]
    p2, boxes2 = char_run(f2, "阅读", WM_SIZE_2, left - bb2[0], b2, WM_TRACK_2, theme["ink"])
    abs2 = bbox_of(boxes2)

    # 朱印「隅」：右缘齐块右；印面顶与下行字顶基本平齐
    sx = left + block_w - SEAL_SIZE
    sy = top2 + 1.0

    parts = [p1, p2]
    parts.append(seal_svg(sx, sy, SEAL_SIZE, theme["seal"], theme["seal_text"], theme["seal_ring"], rx=5.6))
    g, _ = place(f1, "隅", 37.0, 0.0, theme["seal_text"],
                 cx=sx + SEAL_SIZE / 2.0 - 0.4, cy=sy + SEAL_SIZE / 2.0 + 1.4)
    parts.append(g)

    # 顶部英文小标
    en, _ = place(fs, EYEBROW, 11.5, 7.2, theme["ink3"], cx=W / 2.0, cy=Y_EYEBROW)
    parts.append(en)

    # 短发丝线 + 标语
    ry = abs2[3] + RULE_GAP
    parts.append('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="%s" stroke-opacity="0.38" stroke-width="1"/>'
                 % (W / 2.0 - 28, ry, W / 2.0 + 28, ry, theme["ink"]))
    sl, _ = place(f4, SLOGAN, 22, 8.5, theme["ink2"], cx=W / 2.0, cy=ry + SLOGAN_GAP)
    parts.append(sl)
    return "".join(parts)


def seal_svg(x, y, size, fill, text_color, ring_color, rx=5.6, ring=True):
    s = '<rect x="%.2f" y="%.2f" width="%d" height="%d" rx="%s" fill="%s"/>' % (x, y, size, size, rx, fill)
    if ring:
        inset = size * 3.6 / 56.0
        sw = max(1.0, size * 1.1 / 56.0)
        s += ('<rect x="%.2f" y="%.2f" width="%.2f" height="%.2f" rx="%s" fill="none" '
              'stroke="%s" stroke-opacity="0.62" stroke-width="%.2f"/>'
              % (x + inset, y + inset, size - 2 * inset, size - 2 * inset, max(rx - 2.0, 1.5), ring_color, sw))
    return s


def corners_svg(color, opacity=0.36, inset=24, arm=22, sw=1.2):
    c = []
    for sx, sy, x, y in [(1, 1, inset, inset), (1, -1, W - inset, inset),
                         (-1, 1, inset, H - inset), (-1, -1, W - inset, H - inset)]:
        c.append('<path d="M %d %d L %d %d M %d %d L %d %d" stroke="%s" stroke-width="%s" '
                 'stroke-opacity="%s" fill="none"/>' % (x + sx * arm, y, x, y, x, y, x, y + sy * arm,
                                                         color, sw, opacity))
    return "".join(c)


THEMES = {
    "color": dict(ink=INK, ink2=INK2, ink3=INK3, seal=ACCENT, seal_text=CREAM, seal_ring=CREAM,
                  corner=INK, corner_op=0.36, bg=PAPER),
    "eink": dict(ink="#111111", ink2="#494949", ink3="#868686", seal="#5A5A5A", seal_text="#FAFAFA",
                 seal_ring="#FAFAFA", corner="#111111", corner_op=0.34, bg="#F4F4F2"),
    "dark": dict(ink="#F3EEE2", ink2="#B9B3A6", ink3="#8E8A80", seal="#B5402F", seal_text=CREAM,
                 seal_ring=CREAM, corner="#F3EEE2", corner_op=0.26, bg="#111110"),
}


def defs_svg():
    return '''<defs>
<filter id="grain" x="0" y="0" width="100%" height="100%">
  <feTurbulence type="fractalNoise" baseFrequency="0.82" numOctaves="3" seed="11" result="n"/>
  <feColorMatrix in="n" type="matrix" values="0 0 0 0 0.08  0 0 0 0 0.07  0 0 0 0 0.05  0 0 0 0.55 0"/>
</filter>
<radialGradient id="vig" cx="50%" cy="46%" r="75%">
  <stop offset="0%" stop-color="#FFFDF8" stop-opacity="0.55"/>
  <stop offset="62%" stop-color="#F6F2E8" stop-opacity="0"/>
  <stop offset="100%" stop-color="#D9D2C0" stop-opacity="0.42"/>
</radialGradient>
<filter id="grainLight" x="0" y="0" width="100%" height="100%">
  <feTurbulence type="fractalNoise" baseFrequency="0.82" numOctaves="3" seed="11" result="n"/>
  <feColorMatrix in="n" type="matrix" values="0 0 0 0 0.95  0 0 0 0 0.92  0 0 0 0 0.84  0 0 0 0.45 0"/>
</filter>
</defs>'''


def bg_svg(kind):
    if kind == "color":
        return ('<rect width="%d" height="%d" fill="%s"/>'
                '<rect width="%d" height="%d" fill="url(#vig)"/>'
                '<rect width="%d" height="%d" filter="url(#grain)" opacity="0.30"/>' % (W, H, PAPER, W, H, W, H))
    if kind == "eink":
        return '<rect width="%d" height="%d" fill="%s"/>' % (W, H, THEMES["eink"]["bg"])
    if kind == "dark":
        return ('<rect width="%d" height="%d" fill="%s"/>'
                '<rect width="%d" height="%d" filter="url(#grainLight)" opacity="0.14"/>' % (W, H, "#111110", W, H))
    return ""


def logoSvg(kind):
    theme = THEMES[kind]
    content = lockup_elements(theme)
    body = bg_svg(kind) + corners_svg(theme["corner"], theme["corner_op"]) + content
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 %d %d">%s%s</svg>'
            % (W, H, W, H, defs_svg(), body))


def htmlPage(svg_text, title="一隅阅读", bg="#F6F2E8"):
    return ('<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8"><title>%s</title>'
            '<style>html,body{margin:0;padding:0;width:%dpx;height:%dpx;overflow:hidden;background:%s}'
            'svg{display:block}</style></head><body>%s</body></html>' % (title, W, H, bg, svg_text))


# ---------------- 应用图标 ----------------

def iconSvg(size=512):
    """朱印「隅」：与主标志同一枚印章，圆角方块 + 内圈发丝线。"""
    f1 = face("serif", 700)
    pad = size * 16.0 / 512.0
    inner = size - 2 * pad
    rx = size * 92.0 / 512.0
    parts = ['<rect x="%.2f" y="%.2f" width="%.2f" height="%.2f" rx="%.2f" fill="%s"/>'
             % (pad, pad, inner, inner, rx, ACCENT)]
    inset = size * 32.0 / 512.0
    parts.append('<rect x="%.2f" y="%.2f" width="%.2f" height="%.2f" rx="%.2f" fill="none" '
                 'stroke="%s" stroke-opacity="0.62" stroke-width="%.2f"/>'
                 % (pad + inset, pad + inset, inner - 2 * inset, inner - 2 * inset, rx * 0.78, CREAM, size * 6.2 / 512.0))
    g, _ = place(f1, "隅", size * 0.625, 0.0, CREAM,
                 cx=size / 2.0 - size * 0.004, cy=size / 2.0 + size * 0.024)
    parts.append(g)
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 %d %d">%s</svg>'
            % (size, size, size, size, "".join(parts)))


def iconHtml(size=512):
    svg = iconSvg(size)
    return ('<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8"><title>一隅阅读 icon</title>'
            '<style>html,body{margin:0;padding:0;width:%dpx;height:%dpx;overflow:hidden;background:transparent}'
            'svg{display:block}</style></head><body>%s</body></html>' % (size, size, svg))


# ---------------- 渲染 ----------------

def render(url_file, png_path, w, h, scale=2, transparent=False, final_w=None, final_h=None):
    big = png_path + ".raw.png"
    for p in (big, png_path):
        if os.path.exists(p):
            os.remove(p)
    cmd = [CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
           "--force-device-scale-factor=%s" % scale,
           "--screenshot=" + big, "--window-size=%d,%d" % (w, h)]
    if transparent:
        cmd.insert(3, "--default-background-color=00000000")
    cmd.append("file:///" + url_file.replace("\\", "/"))
    subprocess.run(cmd, capture_output=True, timeout=300)
    if not os.path.exists(big):
        return False
    if scale != 1:
        im = Image.open(big)
        tw = final_w or w
        th = final_h or h
        im = im.resize((tw, th), Image.LANCZOS)
        if transparent:
            im = im.convert("RGBA")
        im.save(png_path, optimize=True)
        os.remove(big)
    else:
        os.replace(big, png_path)
    return True


def write(name, text):
    p = os.path.join(ROOT, name)
    with open(p, "w", encoding="utf-8", newline="\n") as fp:
        fp.write(text)
    return p


def build_logo_variants():
    for kind, name in [("color", "logo"), ("eink", "logo-eink"), ("dark", "logo-dark")]:
        svg = logoSvg(kind)
        html = htmlPage(svg, "一隅阅读 · %s" % name, bg=THEMES[kind]["bg"])
        hp = write(name + ".html", html)
        ok = render(hp, os.path.join(ROOT, name + ".png"), W, H, scale=2, final_w=W, final_h=H)
        if ok and kind == "eink":
            # 电子墨水版输出为真灰阶 PNG（单通道 L），避免次像素渲染带色边
            p = os.path.join(ROOT, name + ".png")
            Image.open(p).convert("L").save(p, optimize=True)
        print(name, "ok" if ok else "FAILED")
        # 矢量版（纯路径、无字体依赖）
        svg_name = "logo.svg" if kind == "color" else name + ".svg"
        write(svg_name, '<?xml version="1.0" encoding="UTF-8"?>\n' + svg)


def build_icon():
    svg = iconSvg(512)
    hp = write("icon.html", iconHtml(512))
    ok = render(hp, os.path.join(ROOT, "icon.png"), 512, 512, scale=2, transparent=True,
                final_w=512, final_h=512)
    print("icon", "ok" if ok else "FAILED")
    write("icon.svg", svg)


# ---------------- 品牌说明页 ----------------

BRAND_SHEET = '''<!DOCTYPE html>
<html lang="zh-CN"><head><meta charset="utf-8"><title>一隅阅读 · 品牌标志</title>
<style>
*{box-sizing:border-box;margin:0;padding:0}
body{background:#FBF9F4;color:{{INK}};font-family:"Noto Serif SC",serif;-webkit-font-smoothing:antialiased}
.sheet{width:1100px;margin:0 auto;background:#FBF9F4;padding:54px 64px 46px;overflow:hidden}
.eyebrow{font-family:"Noto Sans SC",sans-serif;font-size:11px;letter-spacing:.38em;color:{{INK3}};text-transform:uppercase}
.head{display:flex;align-items:flex-end;justify-content:space-between;border-bottom:1px solid rgba(20,19,17,.14);padding-bottom:24px}
h1{font-size:58px;font-weight:600;letter-spacing:.08em;line-height:1.08;margin-top:12px}
h1 small{font-family:"Noto Sans SC",sans-serif;font-size:11.5px;font-weight:500;letter-spacing:.48em;color:{{INK3}};margin-left:22px;vertical-align:.55em}
.headright{text-align:right;font-size:14px;color:{{INK2}};line-height:2}
.headright b{color:{{INK}};font-weight:600}
.lead{font-size:15.5px;line-height:2.05;color:{{INK2}};margin-top:22px;max-width:900px}
.lead b{color:{{INK}};font-weight:600}
.sec{margin-top:34px}
.sec-title{font-family:"Noto Sans SC",sans-serif;font-size:11px;letter-spacing:.32em;color:{{INK3}};margin-bottom:14px;text-transform:uppercase}
.hero-wrap{display:flex;gap:46px;align-items:flex-start}
.hero{flex:0 0 432px;border:1px solid rgba(20,19,17,.12);line-height:0;background:#F6F2E8}
.hero img{width:432px;height:648px;display:block}
.side{flex:1;padding-top:2px}
.side h3{font-size:20px;font-weight:600;letter-spacing:.05em;margin:0 0 6px}
.side h3:not(:first-child){margin-top:20px}
.side p{font-size:13.5px;line-height:1.95;color:{{INK2}}}
.side p b{color:{{INK}};font-weight:600}
.swatches{display:flex;gap:10px;margin-top:22px}
.sw{flex:1}
.sw .chip{height:42px;border-radius:3px;border:1px solid rgba(20,19,17,.10)}
.sw .nm{font-size:11.5px;margin-top:6px;font-weight:600}
.sw .hex{font-family:"Noto Sans SC",sans-serif;font-size:9.5px;letter-spacing:.04em;color:{{INK3}};margin-top:1px}
.caption{font-family:"Noto Sans SC",sans-serif;font-size:10.5px;letter-spacing:.12em;color:{{INK3}};margin-top:14px;line-height:1.8}
.row3{display:flex;gap:18px;align-items:flex-start}
.var{width:300px;flex:0 0 300px}
.card{border:1px solid rgba(20,19,17,.12);background:#fff;line-height:0}
.card img{width:300px;height:450px;display:block}
.cardcap{font-family:"Noto Sans SC",sans-serif;font-size:11px;letter-spacing:.1em;color:{{INK3}};margin-top:7px;line-height:1.75}
.iconcol{flex:1;padding-left:10px}
.iconrow{display:flex;align-items:flex-end;gap:14px;margin-top:4px}
.ic{background:#fff;border:1px dashed rgba(20,19,17,.14);display:flex;align-items:center;justify-content:center}
.notes{list-style:none;margin-top:22px}
.notes li{font-size:13.5px;line-height:1.95;color:{{INK2}};padding-left:15px;position:relative;margin-bottom:8px}
.notes li:before{content:"";position:absolute;left:0;top:.95em;width:6px;height:1px;background:{{ACCENT}}}
.notes li b{color:{{INK}};font-weight:600}
.footer{margin-top:34px;padding-top:14px;border-top:1px solid rgba(20,19,17,.14);font-family:"Noto Sans SC",sans-serif;font-size:10.5px;letter-spacing:.22em;color:{{INK3}};display:flex;justify-content:space-between}
</style></head><body><div class="sheet">
  <div class="head">
    <div>
      <div class="eyebrow">Brand Identity · 2026</div>
      <h1>一隅阅读<small>YIYU READING</small></h1>
    </div>
    <div class="headright"><b>标志规范</b><br>主标志 600 × 900（竖版）<br>字标 + 朱印落款</div>
  </div>
  <div class="lead">
    中文名称本身就是标志：竖版里<b>「一隅」用重字重</b>压住上方，<b>「阅读」用轻字重</b>承接，留出呼吸；
    四角只留细线直角，像纸页的裁切标记，也像一间书房的四壁。唯一的一抹颜色是一枚<b>朱砂落款印「隅」</b>——
    既是整块字标的句点，也是可以独立使用的 APP 图标。承接「静守一隅，沉浸阅读」。
  </div>

  <div class="sec">
    <div class="sec-title">主标志 · Primary · 600 × 900</div>
    <div class="hero-wrap">
      <div class="hero"><img src="logo.svg" width="432" height="648" alt="一隅阅读 主标志 600x900"></div>
      <div class="side">
        <h3>一隅 / 阅读</h3>
        <p>上行「一隅」思源宋体 700 / 212px，下行「阅读」330 / 160px。<br>一重一轻，一收一放；重的是安身的一角，轻的是读进去的时光。</p>
        <h3>朱印 · 隅</h3>
        <p>印泥红 <b>#A8382A</b>，整幅唯一彩色，只出现一次。印面 56px，内嵌一圈纸色发丝线；与上行右缘、下行右缘对齐，像一枚真正的落款印。</p>
        <h3>角标 · 四隅</h3>
        <p>四角细线直角不是装饰边框，而是裁切线，也是「隅」的字义。1.2px 墨色线，36% 不透明度，安静地框住画面。</p>
        <h3>字体与间距</h3>
        <p>中文：思源宋体 Noto Serif SC（开源可商用），字距 4 / 14px。英文小标：Noto Sans SC 500 / 11.5px，字距 0.63em；标语 22px，字距 0.39em。</p>
        <div class="swatches">{{SWATCHES}}</div>
        <div class="caption">logo.png / logo.html / logo.svg · 600 × 900</div>
      </div>
    </div>
  </div>

  <div class="sec">
    <div class="sec-title">变体与应用图标 · Variants &amp; Icon</div>
    <div class="row3">
      <div class="var">
        <div class="card"><img src="logo-eink.svg" width="300" height="450" alt="电子墨水灰阶版"></div>
        <div class="cardcap">电子墨水灰阶版 · logo-eink.png / .svg<br>单通道纯灰阶、去纸纹，16 级灰阶下仍保留印章形状</div>
      </div>
      <div class="var">
        <div class="card"><img src="logo-dark.svg" width="300" height="450" alt="夜间反白版"></div>
        <div class="cardcap">夜间反白版 · logo-dark.png / .svg<br>墨底纸字，朱印提亮，用于夜间模式与深色物料</div>
      </div>
      <div class="iconcol">
        <div class="iconrow">{{ICONS}}</div>
        <div class="cardcap" style="margin-top:14px">应用图标 · icon.png / icon.svg<br>512 × 512 透明底，朱印「隅」；28px 仍可辨认字形，极小时内圈发丝线自然弱化，不影响读字。</div>
        <ul class="notes">
          <li><b>留白</b>：主标志四周至少 40px；图标四周至少 16px。</li>
          <li><b>禁区</b>：不得拉伸变形、不得改字重或替换字体、不得给字标加描边与阴影。</li>
          <li><b>颜色</b>：朱砂红不可改为其他色；灰阶场景直接使用 logo-eink.png。</li>
          <li><b>小尺寸</b>：宽度 &lt; 240px 时优先单用朱印图标，不与全称挤在一起。</li>
          <li><b>深色</b>：夜间物料使用 logo-dark.png，不直接反相主标志。</li>
        </ul>
      </div>
    </div>
  </div>

  <div class="footer"><span>一隅阅读 · 品牌标志</span><span>静守一隅，沉浸阅读</span></div>
</div></body></html>'''


def build_brand_sheet():
    swatches = [("墨", INK, "#141311"), ("次级", INK2, "#4F4D47"), ("弱", INK3, "#85817A"),
                ("印泥红", ACCENT, "#A8382A"), ("纸", PAPER, "#F6F2E8")]
    sw_html = "".join(
        '<div class="sw"><div class="chip" style="background:%s"></div><div class="nm">%s</div>'
        '<div class="hex">%s</div></div>' % (c, n, hx) for n, c, hx in swatches)
    icons_html = "".join(
        '<div class="ic" style="width:%dpx;height:%dpx"><img src="icon.svg" width="%d" height="%d"></div>'
        % (s, s, s, s) for s in (128, 72, 44, 28))
    sheet = (BRAND_SHEET.replace("{{INK3}}", INK3).replace("{{INK2}}", INK2)
             .replace("{{INK}}", INK).replace("{{ACCENT}}", ACCENT)
             .replace("{{SWATCHES}}", sw_html).replace("{{ICONS}}", icons_html))
    hp = write("brand.html", sheet)
    # 先按 3000px 高画布渲染，再按页脚内容底边裁出精确高度（底边留 46px）
    big = os.path.join(ROOT, "_brand_raw.png")
    if os.path.exists(big):
        os.remove(big)
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
                    "--force-device-scale-factor=2", "--screenshot=" + big,
                    "--window-size=1100,3000", "file:///" + hp.replace("\\", "/")],
                   capture_output=True, timeout=300)
    if not os.path.exists(big):
        print("brand FAILED")
        return
    im = Image.open(big).convert("RGB")
    bg = (251, 249, 244)
    px = im.load()
    w, h = im.size
    last = 0
    for y in range(h - 1, -1, -1):
        row_same = True
        for x in range(0, w, 3):
            if px[x, y] != bg:
                row_same = False
                break
        if not row_same:
            last = y
            break
    crop_h = last + 1 + 46 * 2
    im = im.crop((0, 0, w, crop_h))
    im.save(os.path.join(ROOT, "brand.png"), optimize=True)
    os.remove(big)
    print("brand ok", im.size)


def main():
    build_logo_variants()
    build_icon()
    build_brand_sheet()


if __name__ == "__main__":
    main()
