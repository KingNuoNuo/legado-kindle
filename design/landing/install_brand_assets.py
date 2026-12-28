# -*- coding: utf-8 -*-
"""把「一隅阅读」现役品牌资产装进设备与安装器真正在用的图标资产。

现役标志（唯一源）
  design/yiyu-reading/styles/logo-midcentury-eink.png
  中古色块插画灰阶版：墨绿拱窗 + 姜黄扶手椅 + 脚边银渐层猫 + 「一隅阅读」字标，600x900。

产物
  legado-kindle-rs/kpm/legado-kindle/assets/icon.png      600x900  Kindle 启动器图标（图标管理器/书架可见）
  legado-kindle-rs/kpm/legado-kindle/assets/icon.bin       200x300  YDR1 灰度 raw，icon.png 的 1/3 灰度孪生
  legado-kindle-rs/kpm/legado-kindle/assets/icon-book.bin  352x220  YDR1 灰度 raw，App 内「我的」页书页标
                                                              —— 仓库原有摊开书本图，无设计源，**不重生成**
  pc-installer/src-tauri/icons/{icon.png,128x128.png,32x32.png,icon.ico}
                                                              PC 安装器图标，默认不动；--pc arch / --pc seal 才换

YDR1：b"YDR1" + u32le(宽) + u32le(高) + 宽x高 灰度字节（行优先），与 legado-ipc 的 encode_raw 一致。

用法
  python design/landing/install_brand_assets.py             # 安装设备端资产（启动器图标 + icon.bin）
  python design/landing/install_brand_assets.py --check     # 只核对现役资产，不写文件
  python design/landing/install_brand_assets.py --pc arch   # 顺带把 PC 安装器图标换成插画方版
  python design/landing/install_brand_assets.py --pc seal   # 顺带把 PC 安装器图标换成朱印「隅」
"""
import hashlib
import os
import shutil
import struct
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))
YIYU = os.path.join(REPO, "design", "yiyu-reading")
KPM = os.path.join(REPO, "legado-kindle-rs", "kpm", "legado-kindle", "assets")
PC = os.path.join(REPO, "pc-installer", "src-tauri", "icons")

# 现役标志：中古色块插画灰阶版（拱窗 + 扶手椅 + 猫 + 字标）
LAUNCHER_SRC = os.path.join(YIYU, "styles", "logo-midcentury-eink.png")
SEAL_SRC = os.path.join(YIYU, "icon.png")                                   # 朱印「隅」512x512
ARCH_RAW = os.path.join(YIYU, "styles", "raw", "s4-midcentury.png")          # 中古色块原图 2048x2048
ARCH_CROP = (113, 110, 1935, 1932)                                           # 与 build_styles.py 同款裁切

ICON_PNG = os.path.join(KPM, "icon.png")
ICON_BIN = os.path.join(KPM, "icon.bin")
ICON_BOOK_BIN = os.path.join(KPM, "icon-book.bin")
PC_FILES = ["icon.png", "128x128.png", "32x32.png", "icon.ico"]
ICO_SIZES = [(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]


def ydr1(img):
    g = img.convert("L")
    w, h = g.size
    return b"YDR1" + struct.pack("<II", w, h) + g.tobytes()


def md5_bytes(b):
    return hashlib.md5(b).hexdigest()


def md5(path):
    with open(path, "rb") as f:
        return hashlib.md5(f.read()).hexdigest()


def decode_ydr1(path):
    with open(path, "rb") as f:
        d = f.read()
    assert d[:4] == b"YDR1", path
    w, h = struct.unpack("<II", d[4:12])
    return Image.frombytes("L", (w, h), d[12:12 + w * h])


def launcher_icon_bytes():
    with open(LAUNCHER_SRC, "rb") as f:
        return f.read()


def launcher_bin_bytes():
    with Image.open(LAUNCHER_SRC) as im:
        return ydr1(im.convert("L").resize((200, 300), Image.LANCZOS))


def arch_square():
    """插画方版：原图按 build_styles.py 的裁切取正方形，用于 PC 图标。"""
    with Image.open(ARCH_RAW) as im:
        return im.convert("RGB").crop(ARCH_CROP)


def seal_square():
    with Image.open(SEAL_SRC) as im:
        return im.convert("RGBA")


def install_device():
    if not os.path.exists(LAUNCHER_SRC):
        print("缺少现役标志：", LAUNCHER_SRC)
        return False
    with open(ICON_PNG, "wb") as f:
        f.write(launcher_icon_bytes())
    with open(ICON_BIN, "wb") as f:
        f.write(launcher_bin_bytes())
    if not os.path.exists(ICON_BOOK_BIN):
        print("警告：缺少 icon-book.bin（App 内「我的」页书页标），本脚本不生成它")
    return True


def install_pc(variant):
    if variant == "none":
        return True
    if variant == "seal":
        base = seal_square()
    elif variant == "arch":
        base = arch_square().convert("RGBA")
    else:
        print("未知 PC 图标版本：", variant)
        return False
    base.resize((256, 256), Image.LANCZOS).save(os.path.join(PC, "icon.png"))
    base.resize((128, 128), Image.LANCZOS).save(os.path.join(PC, "128x128.png"))
    base.resize((32, 32), Image.LANCZOS).save(os.path.join(PC, "32x32.png"))
    base.save(os.path.join(PC, "icon.ico"), sizes=ICO_SIZES)
    return True


def check():
    rows = []
    want_png = launcher_icon_bytes()
    want_bin = launcher_bin_bytes()
    rows.append(("assets/icon.png", ICON_PNG, want_png))
    rows.append(("assets/icon.bin", ICON_BIN, want_bin))
    rows.append(("assets/icon-book.bin", ICON_BOOK_BIN, None))
    ok = True
    for label, path, want in rows:
        if not os.path.exists(path):
            print("  %-22s MISSING" % label)
            ok = False
            continue
        cur = open(path, "rb").read()
        if want is None:
            print("  %-22s %8d B  md5 %s  (保留项，不校验内容)" % (label, len(cur), md5_bytes(cur)[:8]))
            continue
        same = cur == want
        ok = ok and same
        print("  %-22s %8d B  md5 %s  %s" % (label, len(cur), md5_bytes(cur)[:8],
                                            "OK" if same else "与现役标志不一致"))
    print("")
    print("PC 安装器图标：")
    for name in PC_FILES:
        p = os.path.join(PC, name)
        if os.path.exists(p):
            print("  %-22s %8d B  md5 %s" % (name, os.path.getsize(p), md5(p)[:8]))
        else:
            print("  %-22s MISSING" % name)
            ok = False
    return ok


def preview():
    """落地自检：把装好的资产反解出来看一眼。"""
    out = os.path.join(HERE, "preview")
    os.makedirs(out, exist_ok=True)
    if os.path.exists(ICON_BOOK_BIN):
        decode_ydr1(ICON_BOOK_BIN).save(os.path.join(out, "icon-book-352x220.png"))
    if os.path.exists(ICON_BIN):
        decode_ydr1(ICON_BIN).save(os.path.join(out, "icon-launcher-200x300.png"))
    if os.path.exists(ICON_PNG):
        with Image.open(ICON_PNG) as im:
            im.convert("L").save(os.path.join(out, "icon-launcher-eink.png"))
            im.convert("L").resize((180, 270), Image.LANCZOS).save(
                os.path.join(out, "icon-launcher-180.png"))
    for name in ("32x32.png", "icon.png"):
        p = os.path.join(PC, name)
        if os.path.exists(p):
            with Image.open(p) as im:
                im.convert("RGBA").resize((256, 256), Image.NEAREST).save(
                    os.path.join(out, "pc-%s-zoom.png" % name.split(".")[0]))
                if name == "icon.png":
                    im.convert("RGBA").save(os.path.join(out, "pc-256.png"))
    print("preview ->", out.replace(REPO + os.sep, ""))


def main(argv):
    args = [a for a in argv[1:] if a != "--check"]
    pc = "none"
    for a in args:
        if a.startswith("--pc"):
            pc = a.split("=", 1)[1] if "=" in a else "arch"
    if "--check" in argv:
        ok = check()
        preview()
        return 0 if ok else 2
    if not install_device():
        return 1
    if not install_pc(pc):
        return 1
    print("installed:")
    for p in [ICON_PNG, ICON_BIN, ICON_BOOK_BIN] + [os.path.join(PC, n) for n in PC_FILES]:
        if os.path.exists(p):
            print("  %-58s %8d B  md5 %s" % (p.replace(REPO + os.sep, ""),
                                             os.path.getsize(p), md5(p)[:8]))
    preview()
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))