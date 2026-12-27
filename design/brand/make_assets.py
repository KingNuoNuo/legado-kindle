# -*- coding: utf-8 -*-
"""把 design/brand 的字牌落成设备与安装器真正在用的图标资产。

每个方案一套：
  export/<slug>/icon-600x900.png   Kindle 桌面图标（MRPI/KUAL 包图标源图）
  export/<slug>/icon.bin           200x300 YDR1 灰度 raw（icon.png 的 1/3 孪生）
  export/<slug>/icon-book.bin      352x220 YDR1 灰度 raw（App 内「我的」页书页标，176x110 显示）
  export/<slug>/pc/icon.png        256x256
  export/<slug>/pc/128x128.png     128x128
  export/<slug>/pc/32x32.png       32x32
  export/<slug>/pc/icon.ico        16/32/48/64/128/256 六档

用法：
  python design/brand/make_assets.py --all              # 六套全部导出到 export/
  python design/brand/make_assets.py --slug inkleaf      # 只导一套
  python design/brand/make_assets.py --slug inkleaf --install   # 同时装进仓库真实路径

YDR1 格式：b"YDR1" + u32le(width) + u32le(height) + w*h 灰度字节（行优先）
"""
import argparse
import os
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import build as B                                            # noqa: E402

from PIL import Image                                        # noqa: E402

CHROME = "C:/Program Files/Google/Chrome/Application/chrome.exe"
INK = B.INK
INK2 = B.INK2
INK3 = B.INK3
ACCENT = B.ACCENT
PAPER = "#FFFFFF"

EXPORT = os.path.join(HERE, "export")
KPM_ASSETS = os.path.join(REPO, "legado-kindle-rs", "kpm", "legado-kindle", "assets")
PC_ICONS = os.path.join(REPO, "pc-installer", "src-tauri", "icons")


def ydr1(img):
    g = img.convert("L")
    w, h = g.size
    return b"YDR1" + struct.pack("<II", w, h) + g.tobytes()


def with_defs(svg, sh):
    """把字形路径内联进 <defs>，独立 SVG 才能解析 <use>。"""
    defs = "".join('<path id="%s" d="%s"/>' % (gid, d) for gid, d in sh.defs)
    return svg.replace(">", "><defs>" + defs + "</defs>", 1)


def render_svg(svg, path, w, h, scale=1, transparent=False):
    tmp = os.path.join(HERE, "_tmp_svg.html")
    with open(tmp, "w", encoding="utf-8") as f:
        f.write('<!DOCTYPE html><html><head><meta charset="utf-8"><style>'
                'html,body{margin:0;padding:0;background:%s}</style></head><body>%s</body></html>'
                % ("transparent" if transparent else "#FFFFFF", svg))
    if os.path.exists(path):
        os.remove(path)
    cmd = [CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars"]
    if transparent:
        cmd.append("--default-background-color=00000000")
    cmd += ["--force-device-scale-factor=%d" % scale, "--screenshot=" + path,
            "--window-size=%d,%d" % (w, h), "file:///" + tmp.replace(chr(92), "/")]
    subprocess.run(cmd, capture_output=True, timeout=300)
    os.remove(tmp)
    return os.path.exists(path)


def launcher_svg(sh, sc):
    """600x900 桌面图标：白底 + 细书框 + 字牌 + 英文。"""
    cn, en, slug = sc["cn"], sc["en"], sc["slug"]
    wgt = sc.get("weight", 600)
    seal = B.seal_svg(sh, cn, slug, INK, ACCENT, size=420, weight=wgt)
    seal = seal.replace("<svg ", '<svg x="90" y="196" ', 1)
    _, ew = sh.run(B.LAT_FACE, en.upper(), 34, 0, 0, INK3, tracking=9)
    en_svg, _ = sh.run(B.LAT_FACE, en.upper(), 34, 300 - ew / 2.0, 742, INK3, tracking=9)
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
           'width="600" height="900" viewBox="0 0 600 900">'
           '<rect width="600" height="900" fill="#FFFFFF"/>'
           '<rect x="26" y="26" width="548" height="848" fill="none" stroke="#D8D2C4" stroke-width="2"/>'
           '%s%s'
           '<rect x="170" y="676" width="260" height="1" fill="#D8D2C4"/>'
           '</svg>' % (seal, en_svg))
    return with_defs(svg, sh)


def bookmark_svg(sh, sc):
    """352x220 App 内书页标：横排字标。"""
    cn, en, slug = sc["cn"], sc["en"], sc["slug"]
    lock = B.lockup_svg(sh, cn, en, INK, INK3)
    lock = lock.replace("<svg ", '<svg x="26" y="78" ', 1)
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
           'width="352" height="220" viewBox="0 0 352 220">'
           '<rect width="352" height="220" fill="#FFFFFF"/>%s</svg>' % lock)
    return with_defs(svg, sh)


def pc_svg(sh, sc):
    """512x512 PC 安装器图标：墨底方角 + 纸色字牌 + 朱点。"""
    cn, en, slug = sc["cn"], sc["en"], sc["slug"]
    wgt = sc.get("weight", 600)
    seal = B.seal_svg(sh, cn, slug, "#F2F2F0", ACCENT, size=300, weight=wgt)
    seal = seal.replace("<svg ", '<svg x="106" y="106" ', 1)
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
           'width="512" height="512" viewBox="0 0 512 512">'
           '<rect width="512" height="512" rx="96" fill="#171614"/>%s</svg>' % seal)
    return with_defs(svg, sh)


def size_check(sc, out):
    """实际显示尺寸检验：启动器图标、App 内书页标、PC 安装器图标。"""
    icon = os.path.join(out, "icon-600x900.png").replace(chr(92), "/")
    book = os.path.join(out, "icon-book-352x220.png").replace(chr(92), "/")
    pc = os.path.join(out, "pc", "icon-256.png").replace(chr(92), "/")
    if not os.path.exists(pc):
        with Image.open(os.path.join(out, "pc", "icon.png")) as im:
            im.save(pc)
    cells = ""
    for px in (100, 140, 180, 240):
        cells += ('<div style="text-align:center"><img src="file:///%s" style="width:%dpx">'
                  '<div class="cap">%dpx 宽</div></div>' % (icon, px, px))
    pcc = ""
    for px in (16, 32, 48, 64):
        pcc += ('<div style="text-align:center"><img src="file:///%s" style="width:%dpx">'
                '<div class="cap">%dpx</div></div>' % (pc, px, px))
    html = ('<!DOCTYPE html><html><head><meta charset="utf-8"><style>'
            'body{background:#FFFFFF;font-family:"Noto Sans SC",sans-serif;margin:0;padding:40px}'
            '.cap{font-size:11px;color:#8C8C86;margin-top:8px;letter-spacing:.1em}'
            'h3{font-size:12px;letter-spacing:.3em;color:#8C8C86;font-weight:400;margin:28px 0 14px}'
            '.row{display:flex;gap:30px;align-items:flex-end}</style></head><body>'
            '<h3>KINDLE 启动器图标（源图 600x900，按显示宽度缩放）</h3>'
            '<div class="row">%s</div>'
            '<h3>APP 内「我的」页书页标（YDR1 352x220，实际显示 176x110）</h3>'
            '<img src="file:///%s" style="width:352px;outline:1px solid #DDD">'
            '<img src="file:///%s" style="width:176px;outline:1px solid #DDD;margin-left:16px">'
            '<h3>PC 安装器图标（256 源图）</h3>'
            '<div class="row">%s</div>'
            '</body></html>' % (cells, book, book, pcc))
    tmp = os.path.join(HERE, "_tmp_check.html")
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(html)
    png = os.path.join(out, "size-check.png")
    if os.path.exists(png):
        os.remove(png)
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
                    "--force-device-scale-factor=2", "--screenshot=" + png,
                    "--window-size=900,1220", "file:///" + tmp.replace(chr(92), "/")],
                   capture_output=True, timeout=180)
    os.remove(tmp)
    return os.path.exists(png)


def build_one(sc, install=False):
    slug = sc["slug"]
    out = os.path.join(EXPORT, slug)
    pcdir = os.path.join(out, "pc")
    os.makedirs(pcdir, exist_ok=True)

    sh = B.Sheet()
    icon_png = os.path.join(out, "icon-600x900.png")
    render_svg(launcher_svg(sh, sc), icon_png, 600, 900)

    with Image.open(icon_png) as im:
        bin200 = ydr1(im.resize((200, 300), Image.LANCZOS))
    with open(os.path.join(out, "icon.bin"), "wb") as f:
        f.write(bin200)

    sh2 = B.Sheet()
    book_png = os.path.join(out, "icon-book-352x220.png")
    render_svg(bookmark_svg(sh2, sc), book_png, 352, 220)
    with Image.open(book_png) as im:
        book_bin = ydr1(im)
    with open(os.path.join(out, "icon-book.bin"), "wb") as f:
        f.write(book_bin)

    sh3 = B.Sheet()
    pc_png = os.path.join(pcdir, "icon-512.png")
    render_svg(pc_svg(sh3, sc), pc_png, 512, 512, transparent=True)
    with Image.open(pc_png) as im:
        im = im.convert("RGBA")
        im.resize((256, 256), Image.LANCZOS).save(os.path.join(pcdir, "icon.png"))
        im.resize((128, 128), Image.LANCZOS).save(os.path.join(pcdir, "128x128.png"))
        im.resize((32, 32), Image.LANCZOS).save(os.path.join(pcdir, "32x32.png"))
        im.save(os.path.join(pcdir, "icon.ico"),
                sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])

    size_check(sc, out)
    print("exported", slug)
    if install:
        import shutil
        shutil.copyfile(icon_png, os.path.join(KPM_ASSETS, "icon.png"))
        shutil.copyfile(os.path.join(out, "icon.bin"), os.path.join(KPM_ASSETS, "icon.bin"))
        shutil.copyfile(os.path.join(out, "icon-book.bin"),
                        os.path.join(KPM_ASSETS, "icon-book.bin"))
        for name in ("icon.png", "128x128.png", "32x32.png", "icon.ico"):
            shutil.copyfile(os.path.join(pcdir, name), os.path.join(PC_ICONS, name))
        print("installed into", KPM_ASSETS, "and", PC_ICONS)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--slug", default="inkleaf")
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--install", action="store_true")
    args = ap.parse_args()
    os.makedirs(EXPORT, exist_ok=True)
    targets = B.SCHEMES if args.all else [s for s in B.SCHEMES if s["slug"] == args.slug]
    if not targets:
        print("unknown slug", args.slug)
        return
    for sc in targets:
        build_one(sc, install=args.install and not args.all)


if __name__ == "__main__":
    main()
