# -*- coding: utf-8 -*-
"""legado-kindle 品牌重塑：字牌式标志（矢量路径）+ 黑白画册版式。

名字与标语沿用定稿六款：
  A 拾页 PICKPAGE / B 素页 PLAINPAGE / C 一隅 CORNER
  D 墨笺 INKNOTE / E 濡墨 DAMPINK / F 墨叶 INKLEAF

输出（源稿与预览同名）：
  overview.html / overview.png
  scheme-a..f.html / scheme-a..f.png
  svg/<name>.svg        字牌标志（纯路径，无字体依赖）
  icons/<name>.png      透明底 PNG

用法：python design/brand/build.py
"""
import os
import subprocess

from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.boundsPen import BoundsPen
from fontTools.varLib import instancer

ROOT = os.path.dirname(os.path.abspath(__file__))
CHROME = "C:/Program Files/Google/Chrome/Application/chrome.exe"
FONT_PATH = "C:/Windows/Fonts/NotoSerifSC-VF.ttf"

INK = "#111111"
INK2 = "#55554F"
INK3 = "#8C8C86"
ACCENT = "#A8382A"
PAPER = "#FFFFFF"
BLACK = "#0B0B0B"

CN = 600
CN_LIGHT = 300
LATIN = 400


class Face:
    def __init__(self, weight):
        self.weight = weight
        self.font = instancer.instantiateVariableFont(TTFont(FONT_PATH),
                                                       {"wght": weight}, inplace=True)
        self.gs = self.font.getGlyphSet()
        self.cmap = self.font.getBestCmap()
        self.hmtx = self.font["hmtx"]
        self.upem = self.font["head"].unitsPerEm

    def data(self, ch):
        name = self.cmap.get(ord(ch))
        if name is None:
            return None, 0, (0, 0, 0, 0)
        pen = SVGPathPen(self.gs)
        self.gs[name].draw(pen)
        bp = BoundsPen(self.gs)
        self.gs[name].draw(bp)
        return pen.getCommands(), self.hmtx[name][0], (bp.bounds or (0, 0, 0, 0))


CN_FACE = Face(CN)
CN_MID = Face(400)
LAT_FACE = Face(LATIN)


class Sheet:
    def __init__(self):
        self.defs = []
        self.index = {}

    def glyph(self, face, ch):
        key = (face.weight, ch)
        if key not in self.index:
            d, adv, bounds = face.data(ch)
            gid = "g%d" % len(self.index)
            self.index[key] = (gid, adv, bounds, d)
            self.defs.append((gid, d))
        return self.index[key]

    def use(self, face, ch, size, cx, cy, color, opacity=None):
        gid, adv, (x0, y0, x1, y1), _ = self.glyph(face, ch)
        s = size / face.upem
        x = cx - (x0 + x1) / 2.0 * s
        y = cy + (y0 + y1) / 2.0 * s
        op = ' opacity="%s"' % opacity if opacity else ""
        return ('<use href="#%s" xlink:href="#%s" transform="translate(%.2f,%.2f) '
                'scale(%.6f,%.6f)" fill="%s"%s/>' % (gid, gid, x, y, s, -s, color, op))

    def run(self, face, text, size, x, baseline, color, tracking=0.0):
        s = size / face.upem
        out = []
        pen = x
        for ch in text:
            gid, adv, (x0, y0, x1, y1), _ = self.glyph(face, ch)
            out.append('<use href="#%s" xlink:href="#%s" transform="translate(%.2f,%.2f) '
                       'scale(%.6f,%.6f)" fill="%s"/>'
                       % (gid, gid, pen, baseline, s, -s, color))
            pen += adv * s + tracking
        return "".join(out), pen - x - tracking


def deco_for(key, color, accent):
    """统一的品牌器件：一枚朱砂句读点 / 一道朱批 / 三点墨渗，位置随名字气质而定。"""
    if key == "pickpage":          # 拾：字旁一枚被标记的印
        return '<circle cx="97" cy="68" r="4.2" fill="%s"/>' % accent
    if key == "plainpage":         # 素：全案唯一无彩
        return ""
    if key == "corner":            # 隅：一字末端的那一点
        return '<circle cx="95" cy="27" r="4.2" fill="%s"/>' % accent
    if key == "inknote":           # 笺：中间一道朱批
        return '<line x1="32" y1="58" x2="88" y2="58" stroke="%s" stroke-width="2.4"/>' % accent
    if key == "dampink":           # 濡：底部渗开的三点
        return ('<circle cx="40" cy="100" r="3.4" fill="%s"/>'
                '<circle cx="40" cy="108" r="2.1" fill="%s" opacity=".72"/>'
                '<circle cx="40" cy="113.5" r="1.2" fill="%s" opacity=".45"/>'
                % (color, color, color))
    if key == "inkleaf":           # 叶：梢头一点
        return '<circle cx="96" cy="20" r="4.6" fill="%s"/>' % accent
    return ""


def seal_svg(sh, cn, slug, color, accent, size=120, ch_size=42, weight=600):
    face = CN_FACE if weight >= 600 else CN_MID
    c1 = sh.use(face, cn[0], ch_size, 60, 34, color)
    c2 = sh.use(face, cn[1], ch_size, 60, 82, color)
    deco = deco_for(slug, color, accent)
    return ('<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
            'viewBox="0 0 120 120" width="%d" height="%d">%s%s%s</svg>'
            % (size, size, c1, c2, deco))


def lockup_svg(sh, cn, en, color, sub_color):
    cn_svg = "".join(sh.use(CN_FACE, ch, 40, 24 + i * 42, 40, color) for i, ch in enumerate(cn))
    en_svg, _ = sh.run(LAT_FACE, en.upper(), 12, 118, 34, sub_color, tracking=3.6)
    return ('<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
            'viewBox="0 0 300 64" width="300" height="64">%s%s</svg>' % (cn_svg, en_svg))


SCHEMES = [
    dict(key="a", slug="pickpage", letter="A", cn="拾页", en="PICKPAGE", slogan="拾取好书，一页一页",
         tone="轻盈 · 明快 · 有收集感",
         meaning="从书海里一页页拾起来。名字里已经有一个动作：找、翻、攒。",
         pros=["口语化，不用解释", "「拾」对应书源聚合与搜索的叙事",
               "标志只是两个字，不靠图形取胜，永远不过时"],
         cons=["与本仓库书库站「拾页」同名，两个产品会撞", "气质偏轻快，缺一点沉淀"],
         risk="已被 book-site 占用，若 APP 也要用，需把书库站一并并入同一品牌或改名",
         deco="提起的一角"),
    dict(key="b", slug="plainpage", letter="B", cn="素页", en="PLAINPAGE", slogan="素雅纯净，无感阅读",
         weight=400,
         tone="极简 · 克制 · 无感",
         meaning="素是素纸，是不着色。界面不抢戏，阅读不被打断——这正是 E-ink 的长项。",
         pros=["「无感阅读」是 E-ink 该兑现的承诺", "全案唯一无彩标志，朱砂可全留给界面",
               "纯字牌，最不容易过时"],
         cons=["信息量最低，单独看辨识度弱", "英文 PLAINPAGE 略偏素页网既视感"],
         risk="素、页都是高频字，商标显著性弱，需靠字标锁定",
         deco="无装饰，唯一无彩"),
    dict(key="c", slug="corner", letter="C", cn="一隅", en="CORNER", slogan="静守一隅，沉浸阅读",
         tone="安静 · 私人 · 有边界",
         meaning="给自己留一隅安静的地方。角落是私人的、有边界的，与沉浸是同一件事。",
         pros=["两字名最好记", "标志只有一个角，克制到极点", "与「静守」调性完全一致"],
         cons=["「隅」对部分用户偏生僻，需要一次释义", "英文 CORNER 是通用词，独占性弱"],
         risk="CORNER 为高频通用词，商标与域名可用性需单独检索",
         deco="一个 hairline 直角"),
    dict(key="d", slug="inknote", letter="D", cn="墨笺", en="INKNOTE", slogan="水墨书签，字里行间",
         tone="文艺 · 人文 · 有墨气",
         meaning="笺是夹在书里的字条。随手写下的那一行就是笺——正好接住选区笔记与书摘。",
         pros=["与笔记、书摘功能天然对应，功能入口可复用同一套图形",
               "INKNOTE 三个音节好记", "一条朱批是全案最直接的人味"],
         cons=["「笺」字偏冷，需要场景带入", "字牌在 24px 下需简化"],
         risk="墨笺 / 信笺在文具文创类目已较多使用",
         deco="一道朱批细线"),
    dict(key="e", slug="dampink", letter="E", cn="濡墨", en="DAMPINK", slogan="墨透纸背，字润心田",
         tone="温润 · 有手感 · 微微的湿",
         meaning="墨落纸上会洇开，渗进纸背。那个润，是阅读时身体与文字之间的距离感。",
         pros=["最有手作温度，最像一个被人用过的产品", "渗开的三点是自然的微距细节",
               "DAMPINK 英文有画面感"],
         cons=["检索量最小", "笔意细节在极小尺寸下会消失"],
         risk="濡墨属生僻词组，商标显著性弱，适合做气质款",
         deco="底部渗开的三点"),
    dict(key="f", slug="inkleaf", letter="F", cn="墨叶", en="INKLEAF", slogan="墨香叶脉，极简电纸书",
         tone="轻盈 · 现代 · 像一件硬件",
         meaning="叶脉是纸的骨架，也是翻过一页之后的余味。墨与叶，是书与自然的交界处。",
         pros=["六案里最像一件产品而不像文创", "INKLEAF 英文独立、可用性感觉强",
               "梢头一点朱，既有东方味又不喧宾夺主"],
         cons=["叶是书页之外的意象，与「读」需要一句点破",
               "叶类图形在阅读类目已有若干使用，需以字标限定"],
         risk="叶类图形在阅读类目已有若干使用，需以字标限定",
         deco="梢头一点朱"),
]


def css():
    return """
*{box-sizing:border-box;margin:0;padding:0}
body{background:#FFFFFF;color:#111111;font-family:"Noto Serif SC",serif;-webkit-font-smoothing:antialiased}
.sheet{width:1100px;margin:0 auto;padding:66px 72px 56px;background:#fff;position:relative;overflow:hidden}
.eyebrow{font-family:"Noto Sans SC",sans-serif;font-size:11px;letter-spacing:.36em;color:#8C8C86;text-transform:uppercase}
.enline{font-family:"Noto Sans SC",sans-serif;font-size:10.5px;letter-spacing:.46em;color:#8C8C86;margin-top:10px}
h1{font-size:112px;font-weight:300;letter-spacing:.1em;line-height:1;margin:18px 0 0}
h1 .en{font-size:13px;font-weight:400;letter-spacing:.46em;color:#8C8C86;margin-left:28px;vertical-align:.9em;display:inline-block;text-transform:uppercase}
.slogan{font-size:21px;font-weight:300;letter-spacing:.18em;margin-top:22px}
.meaning{font-size:14px;line-height:2.0;color:#55554F;max-width:620px;margin-top:14px}
.rule{height:1px;background:rgba(17,17,17,.14);margin:38px 0}
.sec{display:flex;gap:56px;align-items:flex-start}
.sec-title{font-family:"Noto Sans SC",sans-serif;font-size:10.5px;letter-spacing:.34em;color:#8C8C86;margin-bottom:22px;text-transform:uppercase}
.block{flex:1}
.hero-mark{width:280px;height:280px;display:flex;align-items:center;justify-content:center}
.hero-mark svg{width:250px;height:250px}
.darkbox{background:#0B0B0B;width:320px;height:320px;display:flex;align-items:center;justify-content:center}
.darkbox svg{width:250px;height:250px}
.cap{font-family:"Noto Sans SC",sans-serif;font-size:11px;letter-spacing:.16em;color:#8C8C86;margin-top:14px;line-height:1.9}
.lockup{display:flex;align-items:center;gap:44px;margin-top:6px}
.lockup svg{height:64px}
.sizes{display:flex;align-items:flex-end;gap:34px}
.ic{background:#FFFFFF;outline:1px solid rgba(17,17,17,.12);display:flex;align-items:center;justify-content:center}
.ic.dark{background:#0B0B0B;outline:none}
.swatch{display:inline-block;width:52px;height:52px;margin-right:12px;vertical-align:middle}
.note{font-size:13.5px;line-height:2.0;color:#55554F}
.note b{color:#111;font-weight:600}
ul{list-style:none}
li{font-size:13.5px;line-height:1.95;color:#55554F;margin-bottom:8px}
li b{color:#111;font-weight:600}
.splash{width:250px;height:334px;background:#fff;display:flex;flex-direction:column;align-items:center;justify-content:center;border:1px solid rgba(17,17,17,.12)}
.splash.dark{background:#0B0B0B;border-color:#0B0B0B}
.splash svg{width:92px;height:92px;margin-bottom:22px}
.splash .nm{font-size:30px;font-weight:600;letter-spacing:.22em}
.splash .nm.big{font-size:46px;font-weight:300;letter-spacing:.2em;margin-bottom:16px}
.splash .en2{font-family:"Noto Sans SC",sans-serif;font-size:9.5px;letter-spacing:.5em;color:#8C8C86;margin-top:14px;text-transform:uppercase}
.splash .sl{font-size:12px;letter-spacing:.2em;color:#55554F;margin-top:26px}
.splash.dark .nm{color:#F2F2F0}
.splash.dark .sl{color:#9A9A94}
.bar{display:flex;align-items:center;gap:14px;padding:14px 18px;border-bottom:1px solid rgba(17,17,17,.12)}
.bar svg{width:26px;height:26px}
.bar .nm{font-size:19px;font-weight:600;letter-spacing:.12em}
.bar .en2{font-family:"Noto Sans SC",sans-serif;font-size:9px;letter-spacing:.34em;color:#8C8C86;margin-left:auto}
.row{display:flex;align-items:center;gap:12px;padding:11px 18px;border-bottom:1px solid rgba(17,17,17,.07)}
.row .cov{width:36px;height:46px;border:1px solid rgba(17,17,17,.25);display:flex;align-items:center;justify-content:center}
.row .cov svg{width:26px;height:26px}
.row .t{font-size:13px;font-weight:600}
.row .a{font-family:"Noto Sans SC",sans-serif;font-size:10.5px;color:#8C8C86;margin-top:3px}
.row .p{margin-left:auto;font-family:"Noto Sans SC",sans-serif;font-size:10.5px;color:#8C8C86}
.frame{border:1px solid rgba(17,17,17,.12);display:inline-block}
.footer{margin-top:40px;padding-top:16px;border-top:1px solid rgba(17,17,17,.14);font-family:"Noto Sans SC",sans-serif;font-size:10.5px;letter-spacing:.24em;color:#8C8C86;display:flex;justify-content:space-between}
"""


def page(sh, body, h):
    defs = "".join('<path id="%s" d="%s"/>' % (gid, d) for gid, d in sh.defs)
    return ('<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8">'
            '<title>brand</title><style>%s</style></head><body>'
            '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
            'width="0" height="0" style="position:absolute"><defs>%s</defs></svg>'
            '<div class="sheet" style="height:%dpx">%s</div></body></html>' % (css(), defs, h, body))


def scheme_body(sc, sh):
    key, cn, en = sc["slug"], sc["cn"], sc["en"]
    wgt = sc.get("weight", 600)
    light = seal_svg(sh, cn, key, INK, ACCENT, weight=wgt)
    dark = seal_svg(sh, cn, key, "#F2F2F0", ACCENT, weight=wgt)
    lock = lockup_svg(sh, cn, en, INK, INK3)
    lock_d = lockup_svg(sh, cn, en, "#F2F2F0", "#8C8C86")

    sizes = []
    for px in (24, 48, 96, 192):
        sizes.append('<div class="ic" style="width:%dpx;height:%dpx">%s</div>'
                     % (px, px, seal_svg(sh, cn, key, INK, ACCENT, size=px, ch_size=42, weight=wgt)))
    sizes.append('<div class="ic dark" style="width:96px;height:96px">%s</div>'
                 % seal_svg(sh, cn, key, "#F2F2F0", ACCENT, size=96, ch_size=42, weight=wgt))

    pros = "".join("<li>· %s</li>" % p for p in sc["pros"])
    cons = "".join("<li>· %s</li>" % c for c in sc["cons"])

    rows = ""
    for t, a, p, pr in [("百年孤独", "加西亚·马尔克斯", 7, 34),
                        ("小径分岔的花园", "博尔赫斯", 3, 12),
                        ("夜航西飞", "柏瑞尔·马卡姆", 11, 58)]:
        rows += ('<div class="row"><div class="cov"></div>'
                 '<div><div class="t">%s</div><div class="a">%s · 读到第 %d 章</div></div>'
                 '<div class="p">%d%%</div></div>'
                 % (t, a, p, pr))

    return """
<div class="eyebrow">方案 %(letter)s · %(tone)s</div>
<h1>%(cn)s<span class="en">%(en)s</span></h1>
<div class="slogan">%(slogan)s</div>
<div class="meaning">%(meaning)s</div>

<div class="rule"></div>
<div class="sec">
  <div class="block">
    <div class="sec-title">主标志 · 正片 / 墨底反白</div>
    <div style="display:flex;gap:40px;align-items:flex-start">
      <div><div class="hero-mark">%(light)s</div><div class="cap">正片 · 墨</div></div>
      <div><div class="darkbox">%(dark)s</div><div class="cap">反白 · 墨底 / 夜间</div></div>
    </div>
  </div>
  <div class="block" style="flex:.9">
    <div class="sec-title">字标锁定</div>
    <div class="lockup">%(lock)s</div>
    <div class="cap">中文 40px / 600，英文 12px / 400 全大写字距 3.6</div>
    <div style="height:26px"></div>
    <div style="background:#0B0B0B;padding:22px 26px;display:inline-block">%(lockd)s</div>
    <div class="cap">反白版用于墨底</div>
    <div style="height:22px"></div>
    <div class="note">标志只有<b>两个字</b>和<b>一处细节</b>（%(deco)s）。没有插画式图形，缩到 24px 也不会糊。</div>
  </div>
</div>

<div class="rule"></div>
<div class="sec">
  <div class="block" style="flex:1.25">
    <div class="sec-title">应用图标 · 尺寸检验</div>
    <div class="sizes">%(sizes)s</div>
    <div class="cap">正片（24 / 48 / 96 / 192）与墨底反白。24px 为极限尺寸，只在 E-ink 灰阶上做提示用；应用图标建议 ≥ 48px。</div>
  </div>
  <div class="block" style="flex:1">
    <div class="sec-title">规范</div>
    <div>
      <span class="swatch" style="background:#111111"></span>
      <span class="swatch" style="background:#55554F"></span>
      <span class="swatch" style="background:#8C8C86"></span>
      <span class="swatch" style="background:#A8382A"></span>
      <span class="swatch" style="background:#FFFFFF;outline:1px solid rgba(17,17,17,.18)"></span>
    </div>
    <div class="cap">墨 #111111 · 次级 #55554F · 弱 #8C8C86 · 印泥红 #A8382A · 白 #FFFFFF</div>
    <div class="note" style="margin-top:18px">
      中文主字标：思源宋体 Noto Serif SC / 600；展示大字 300；英文 400 全大写。<br>
      印泥红是<b>全案唯一的彩色</b>，整屏只出现一次。<br>
      字标已转曲为矢量路径，SVG 内无字体依赖，设备端可直接缩放使用。
    </div>
  </div>
</div>

<div class="rule"></div>
<div class="sec">
  <div class="block" style="flex:1">
    <div class="sec-title">落地 · 启动页</div>
    <div style="display:flex;gap:20px">
      <div class="splash"><div class="nm big">%(cn)s</div><div class="en2">%(en)s</div>
        <div class="sl">%(slogan)s</div></div>
      <div class="splash dark"><div class="nm big">%(cn)s</div><div class="en2">%(en)s</div>
        <div class="sl">%(slogan)s</div></div>
    </div>
    <div class="cap">与现有水墨插画启动页（晓窗 / 远山 / 藏书票）并存：插画页做加载态，之后露出字牌。</div>
  </div>
  <div class="block" style="flex:1.1">
    <div class="sec-title">落地 · 书架顶栏与列表图标</div>
    <div class="frame" style="width:100%%">
      <div class="bar">%(light)s<span class="nm">%(cn)s</span><span class="en2">E-INK READER</span></div>
    </div>
    <div class="frame" style="width:100%%;margin-top:14px">%(rows)s</div>
    <div class="cap">顶栏沿用现有 60×60 徽标位；列表内不重复品牌标记，只留书封缩略——高级感来自不滥用标志。</div>
  </div>
</div>

<div class="rule"></div>
<div class="sec">
  <div class="block">
    <div class="sec-title">优势</div><ul>%(pros)s</ul>
  </div>
  <div class="block">
    <div class="sec-title">注意</div><ul>%(cons)s</ul>
  </div>
  <div class="block">
    <div class="sec-title">命名风险</div>
    <div class="note">%(risk)s</div>
  </div>
</div>
<div class="footer"><span>DESIGN / BRAND · 方案 %(letter)s</span><span>%(cn)s · %(en)s</span></div>
""" % dict(letter=sc["letter"], cn=cn, en=en, slogan=sc["slogan"], tone=sc["tone"],
           meaning=sc["meaning"], light=light, dark=dark, lock=lock, lockd=lock_d,
           sizes="".join(sizes), pros=pros, cons=cons, risk=sc["risk"],
           rows=rows, deco=sc["deco"])


def overview_body(sh):
    blocks = []
    for sc in SCHEMES:
        light = seal_svg(sh, sc["cn"], sc["slug"], INK, ACCENT, weight=sc.get("weight", 600))
        lock = lockup_svg(sh, sc["cn"], sc["en"], INK, INK3)
        blocks.append('<div class="sec" style="border-top:1px solid rgba(17,17,17,.14);'
                      'padding:28px 0 30px">'
                      '<div class="block" style="flex:0 0 190px">'
                      '<div style="display:flex;justify-content:center">%s</div></div>'
                      '<div class="block">'
                      '<div class="eyebrow">方案 %s · %s</div>'
                      '<div style="font-size:44px;font-weight:300;letter-spacing:.12em;margin-top:12px">%s</div>'
                      '<div class="enline">%s</div>'
                      '<div style="font-size:15px;font-weight:300;letter-spacing:.14em;margin-top:14px">%s</div>'
                      '<div style="margin-top:16px">%s</div>'
                      '<div class="note" style="margin-top:14px;font-size:12.5px">%s</div>'
                      '</div></div>'
                      % (light, sc["letter"], sc["tone"], sc["cn"], sc["en"],
                         sc["slogan"], lock, sc["meaning"]))
    return """
<div class="eyebrow">legado-kindle · 品牌重塑</div>
<h1>六案对照<span class="en">BRAND RETHINK</span></h1>
<div class="slogan">字牌 · 东方书卷 · 一点印泥红</div>
<div class="meaning">名字与标语沿用定稿。标志不再画图标：中文字本身就是标志，两字竖排成一枚字牌，只加一处细节。画面统一为黑白 + 印泥红，靠字号、留白与一根发丝线撑起高级感。</div>
<div class="rule"></div>
%(blocks)s
<div class="rule"></div>
<div class="sec">
  <div class="block" style="flex:1.15">
    <div class="sec-title">建议</div>
    <div class="note">
      主推 <b>F 墨叶 · INKLEAF</b>：字牌干净、英文独立，最像一个能长期用的产品品牌；<br>
      <b>B 素页 · PLAINPAGE</b> 作气质副线——唯一无彩标志，可用于夜间 / 专注模式；<br>
      <b>D 墨笺 · INKNOTE</b> 留给功能品牌：承接选区笔记与书摘；<br>
      <b>C 一隅</b> 气质最好但英文独占性弱，<b>E 濡墨</b> 最手作但检索最弱；<br>
      <b>A 拾页 PICKPAGE</b> 与本仓库书库站（book-site，18080）同名，两边品牌会撞。
    </div>
  </div>
  <div class="block" style="flex:1">
    <div class="sec-title">色彩与字体</div>
    <div>
      <span class="swatch" style="background:#111111"></span>
      <span class="swatch" style="background:#55554F"></span>
      <span class="swatch" style="background:#8C8C86"></span>
      <span class="swatch" style="background:#A8382A"></span>
      <span class="swatch" style="background:#FFFFFF;outline:1px solid rgba(17,17,17,.18)"></span>
    </div>
    <div class="cap">墨 #111111 · 次级 #55554F · 弱 #8C8C86 · 印泥红 #A8382A · 白</div>
    <div class="note" style="margin-top:16px">中文：思源宋体（展示 300 / 字标 600）；英文：同族拉丁 400 全大写。字标已转曲，SVG 无字体依赖。</div>
  </div>
</div>
<div class="footer"><span>DESIGN / BRAND</span><span>legado-kindle · 2026</span></div>
""" % dict(blocks="".join(blocks))


def render(html_path, png_path, w, h):
    url = "file:///" + html_path.replace(chr(92), "/")
    cmd = [CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
           "--force-device-scale-factor=2", "--screenshot=" + png_path,
           "--window-size=%d,%d" % (w, h), url]
    subprocess.run(cmd, capture_output=True, timeout=300)
    return os.path.exists(png_path)


def export_png(svg_text, path, size):
    tmp = os.path.join(ROOT, "_tmp_icon.html")
    with open(tmp, "w", encoding="utf-8") as f:
        f.write('<!DOCTYPE html><html><head><meta charset="utf-8"><style>'
                'html,body{margin:0;padding:0;background:transparent}</style></head><body>'
                + svg_text.replace('width="120" height="120"',
                                   'width="%d" height="%d"' % (size, size))
                + '</body></html>')
    if os.path.exists(path):
        os.remove(path)
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
                    "--default-background-color=00000000", "--screenshot=" + path,
                    "--window-size=%d,%d" % (size, size),
                    "file:///" + tmp.replace(chr(92), "/")], capture_output=True, timeout=180)
    os.remove(tmp)
    return os.path.exists(path)


def main():
    os.makedirs(os.path.join(ROOT, "svg"), exist_ok=True)
    os.makedirs(os.path.join(ROOT, "icons"), exist_ok=True)

    for sc in SCHEMES:
        sh = Sheet()
        body = scheme_body(sc, sh)
        with open(os.path.join(ROOT, "scheme-%s.html" % sc["key"]), "w", encoding="utf-8") as f:
            f.write(page(sh, body, 2380))
        solo = Sheet()
        svg = seal_svg(solo, sc["cn"], sc["slug"], INK, ACCENT, weight=sc.get("weight", 600))
        defs = "".join('<path id="%s" d="%s"/>' % (gid, d) for gid, d in solo.defs)
        svg_full = svg.replace(">", '><defs>' + defs + '</defs>', 1)
        with open(os.path.join(ROOT, "svg", "%s.svg" % sc["slug"]), "w", encoding="utf-8") as f:
            f.write(svg_full)
        export_png(svg_full, os.path.join(ROOT, "icons", "%s.png" % sc["slug"]), 512)
        mono_sheet = Sheet()
        mono = seal_svg(mono_sheet, sc["cn"], sc["slug"], INK, INK, weight=sc.get("weight", 600))
        mdefs = "".join('<path id="%s" d="%s"/>' % (gid, d) for gid, d in mono_sheet.defs)
        mono_full = mono.replace(">", '><defs>' + mdefs + '</defs>', 1)
        with open(os.path.join(ROOT, "svg", "%s-mono.svg" % sc["slug"]), "w", encoding="utf-8") as f:
            f.write(mono_full)
        export_png(mono_full, os.path.join(ROOT, "icons", "%s-mono.png" % sc["slug"]), 512)
        print("OK   scheme-%s" % sc["key"])

    sh = Sheet()
    with open(os.path.join(ROOT, "overview.html"), "w", encoding="utf-8") as f:
        f.write(page(sh, overview_body(sh), 2280))

    jobs = [(os.path.join(ROOT, "overview.html"), os.path.join(ROOT, "overview.png"), 1100, 2280)]
    for sc in SCHEMES:
        jobs.append((os.path.join(ROOT, "scheme-%s.html" % sc["key"]),
                     os.path.join(ROOT, "scheme-%s.png" % sc["key"]), 1100, 2380))
    for html, png, w, h in jobs:
        print(("OK   " if render(html, png, w, h) else "FAIL ") + os.path.basename(png))


if __name__ == "__main__":
    main()
