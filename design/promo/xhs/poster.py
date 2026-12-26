# -*- coding: utf-8 -*-
"""小红书宣传海报（1080x1440，2 倍出图 = 2160x2880）。

沿用 design/brand 的品牌体系：白底 / 墨 #111111 / 印泥红 #A8382A / 思源宋体。
换名字只改 SCHEME_KEY 一个变量。

用法：python design/promo/xhs/poster.py
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
sys.path.insert(0, os.path.join(REPO, "design", "brand"))
import build as B                                            # noqa: E402

SCHEME_KEY = "inkleaf"
CHROME = "C:/Program Files/Google/Chrome/Application/chrome.exe"

INK = B.INK
INK2 = B.INK2
INK3 = B.INK3
ACCENT = B.ACCENT
PAPER = "#FFFFFF"

SC = [s for s in B.SCHEMES if s["slug"] == SCHEME_KEY][0]
CN, EN, SLOGAN = SC["cn"], SC["en"], SC["slogan"]

SHELF = os.path.join(REPO, "design", "shelf-real-v2.png")
SETTINGS = os.path.join(REPO, "design", "real-device-settings.png")


def file_url(p):
    return "file:///" + p.replace(chr(92), "/")


def crop_html(src, cw, ch, x, y, box_w, box_h, border=True):
    """把大图裁一块放进固定尺寸的框。"""
    scale = box_w / cw
    w = 1272 * scale
    left = -x * scale
    top = -y * scale
    b = "1px solid rgba(17,17,17,.14)" if border else "none"
    return ('<div style="width:%dpx;height:%dpx;overflow:hidden;position:relative;'
            'background:#fff;border:%s"><img src="%s" style="position:absolute;'
            'left:%.1fpx;top:%.1fpx;width:%.1fpx"></div>'
            % (box_w, box_h, b, file_url(src), left, top, w))


def css():
    return """
*{box-sizing:border-box;margin:0;padding:0}
body{background:#EDEDEA;color:#111111;font-family:"Noto Serif SC",serif;-webkit-font-smoothing:antialiased}
.poster{width:1080px;height:1440px;background:#FFFFFF;padding:60px 64px 56px;position:relative;overflow:hidden;display:flex;flex-direction:column}
.row{display:flex;align-items:center}
.rule{height:1px;background:rgba(17,17,17,.16);flex:0 0 auto}
.kicker{font-family:"Noto Sans SC",sans-serif;font-size:14px;letter-spacing:.34em;color:#A8382A}
.title{font-size:92px;font-weight:300;letter-spacing:.04em;line-height:1.18}
.title .blk{display:inline-block;background:#A8382A;color:#FFFFFF;padding:2px 18px 10px;letter-spacing:.06em}
.sub{font-size:21px;font-weight:300;letter-spacing:.12em;color:#55554F}
.h2{font-size:48px;font-weight:300;letter-spacing:.06em;line-height:1.3}
.num{font-family:"Noto Sans SC",sans-serif;font-size:13px;letter-spacing:.2em;color:#A8382A}
.ft{font-size:24px;font-weight:600;letter-spacing:.08em}
.fd{font-size:16px;line-height:1.8;color:#55554F;margin-top:6px}
.cap{font-family:"Noto Sans SC",sans-serif;font-size:12px;letter-spacing:.12em;color:#8C8C86}
.tag{font-family:"Noto Sans SC",sans-serif;font-size:13px;color:#8C8C86;letter-spacing:.06em}
.qr{width:88px;height:88px;border:1px dashed rgba(17,17,17,.4);display:flex;align-items:center;justify-content:center;
    font-family:"Noto Sans SC",sans-serif;font-size:11px;color:#8C8C86;letter-spacing:.1em;text-align:center;line-height:1.5}
.mark{width:46px;height:46px;flex:0 0 46px}
.mark svg{width:100%;height:100%}
.lock svg{height:44px}
.cta{display:flex;align-items:center;gap:20px}
"""


def header(sh):
    mark = B.seal_svg(sh, CN, SCHEME_KEY, INK, ACCENT)
    lock = B.lockup_svg(sh, CN, EN, INK, INK3)
    return ('<div class="row" style="gap:16px;justify-content:space-between">'
            '<div class="row" style="gap:14px"><span class="mark">%s</span>%s</div>'
            '<div class="cap" style="letter-spacing:.34em">E-INK READER</div></div>'
            '<div class="rule" style="margin-top:22px"></div>' % (mark, lock))


def footer(two=False):
    qr = ('<div class="qr">二维码<br>占位</div>'
          '<div><div style="font-size:19px;font-weight:600;letter-spacing:.06em">扫码获取安装包</div>'
          '<div class="cap" style="margin-top:8px">PC 安装器一键部署 · 也可设备端手动安装</div></div>')
    qr = '<div class="cta">%s</div>' % qr
    tags = ('<div class="tag" style="text-align:right;line-height:1.9">'
            '#Kindle&nbsp;&nbsp;#电子墨水屏<br>#读书软件&nbsp;&nbsp;#墨水屏阅读器</div>')
    return ('<div class="rule" style="margin-top:auto"></div>'
            '<div class="row" style="justify-content:space-between;align-items:flex-end;margin-top:22px;gap:30px">'
            '<div class="cta">%s</div>%s</div>' % (qr, tags))


def cover_html(sh):
    shelf = crop_html(SHELF, 1200, 720, 40, 340, 864, 520)
    return """
<div class="row" style="gap:16px;justify-content:space-between">
  <div class="row" style="gap:14px"><span class="mark">%(mark)s</span>%(lock)s</div>
  <div class="cap" style="letter-spacing:.34em">E-INK READER</div>
</div>
<div class="rule" style="margin-top:22px"></div>

<div class="kicker" style="margin-top:44px">给 Kindle 墨水屏写的原生阅读器</div>
<div class="title" style="margin-top:20px">Kindle 上<br>终于能<br><span class="blk">搜书了</span></div>
<div style="position:absolute;right:64px;top:320px;writing-mode:vertical-rl;
     font-family:'Noto Sans SC',sans-serif;font-size:12px;letter-spacing:.46em;color:#8C8C86">
  NATIVE E-INK READER</div>

<div class="rule" style="margin-top:30px"></div>
<div class="row" style="justify-content:space-between;margin-top:20px">
  <div class="sub">书源聚合 · 离线缓存 · 笔记书摘</div>
  <div class="cap">16 级灰阶原生渲染</div>
</div>

<div style="margin-top:26px;display:flex;justify-content:center">%(shelf)s</div>
<div class="cap" style="text-align:center;margin-top:12px">真机截图 · 书架</div>

%(footer)s
""" % dict(mark=B.seal_svg(sh, CN, SCHEME_KEY, INK, ACCENT),
           lock=B.lockup_svg(sh, CN, EN, INK, INK3),
           shelf=shelf, footer=footer())


def features_html(sh):
    shelf = crop_html(SHELF, 1200, 1200, 40, 330, 466, 466)
    settings = crop_html(SETTINGS, 830, 830, 420, 250, 466, 466)
    feats = [
        ("01", "书源聚合", "导入书源后，发现、搜索、追更都在设备上完成；支持批量校验与搜索调试。"),
        ("02", "离线缓存", "整本排队下载，带限速与断点，地铁上也能读完一整本。"),
        ("03", "为墨水屏调的阅读体验", "刷新模式、暖光、字号行距自选，翻页不残影、字不发灰。"),
        ("04", "笔记书摘", "划词即记、随手导出；还能挂 OPDS 书库与拾页书库。"),
    ]
    rows = ""
    for n, t, d in feats:
        rows += ('<div class="rule"></div>'
                 '<div class="row" style="gap:26px;align-items:flex-start;padding:20px 0">'
                 '<div class="num" style="width:32px;padding-top:8px">%s</div>'
                 '<div><div class="ft">%s</div><div class="fd">%s</div></div></div>' % (n, t, d))
    return """
<div class="row" style="gap:16px;justify-content:space-between">
  <div class="row" style="gap:14px"><span class="mark">%(mark)s</span>%(lock)s</div>
  <div class="cap" style="letter-spacing:.34em">E-INK READER</div>
</div>
<div class="rule" style="margin-top:22px"></div>

<div class="kicker" style="margin-top:40px">不止能读</div>
<div class="h2" style="margin-top:16px">四个日常用得上的能力</div>

<div style="margin-top:24px">%(rows)s</div>

<div style="margin-top:26px;display:flex;gap:20px;justify-content:center">%(shelf)s%(settings)s</div>
<div class="cap" style="text-align:center;margin-top:12px">真机截图 · 书架 / 我的</div>

%(footer)s
""" % dict(mark=B.seal_svg(sh, CN, SCHEME_KEY, INK, ACCENT),
           lock=B.lockup_svg(sh, CN, EN, INK, INK3),
           rows=rows, shelf=shelf, settings=settings, footer=footer())


def page(sh, body):
    defs = "".join('<path id="%s" d="%s"/>' % (gid, d) for gid, d in sh.defs)
    return ('<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8">'
            '<title>xhs</title><style>%s</style></head><body>'
            '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
            'width="0" height="0" style="position:absolute"><defs>%s</defs></svg>'
            '<div class="poster">%s</div></body></html>' % (css(), defs, body))


def render(html, png):
    tmp = os.path.join(HERE, "_tmp.html")
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(html)
    if os.path.exists(png):
        os.remove(png)
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
                    "--force-device-scale-factor=2", "--screenshot=" + png,
                    "--window-size=1080,1440", "file:///" + tmp.replace(chr(92), "/")],
                   capture_output=True, timeout=300)
    os.remove(tmp)
    return os.path.exists(png)


def main():
    sh = B.Sheet()
    ok1 = render(page(sh, cover_html(sh)), os.path.join(HERE, "xhs-cover.png"))
    sh2 = B.Sheet()
    ok2 = render(page(sh2, features_html(sh2)), os.path.join(HERE, "xhs-features.png"))
    print("cover:", ok1, "features:", ok2)


if __name__ == "__main__":
    main()
