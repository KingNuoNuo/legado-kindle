# -*- coding: utf-8 -*-
"""把「一隅阅读」现役品牌资产装进设备真正在用的图标资产。

现役标志（唯一源）
  design/yiyu-reading/styles/logo-midcentury-eink.png
  中古色块插画灰阶版：墨绿拱窗 + 姜黄扶手椅 + 脚边银渐层猫 + 「一隅阅读」字标，600x900。

产物
  legado-kindle-rs/kpm/legado-kindle/assets/icon.png      600x900  Kindle 启动器图标（图标管理器/书架可见）
  legado-kindle-rs/kpm/legado-kindle/assets/icon.bin       200x300  YDR1 灰度 raw，icon.png 的 1/3 灰度孪生
  legado-kindle-rs/kpm/legado-kindle/assets/icon-book.bin  352x220  YDR1 灰度 raw，App 内「我的」页书页标
                                                              —— 仓库原有摊开书本图，无设计源，**不重生成**

YDR1：b"YDR1" + u32le(宽) + u32le(高) + 宽x高 灰度字节（行优先），与 legado-ipc 的 encode_raw 一致。

用法
  python design/landing/install_brand_assets.py             # 安装设备端资产（启动器图标 + icon.bin）
  python design/landing/install_brand_assets.py --check     # 只核对现役资产，不写文件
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

# 现役标志：中古色块插画灰阶版（拱窗 + 扶手椅 + 猫 + 字标）
LAUNCHER_SRC = os.path.join(YIYU, "styles", "logo-midcentury-eink.png")
ICON_PNG = os.path.join(KPM, "icon.png")
ICON_BIN = os.path.join(KPM, "icon.bin")
ICON_BOOK_BIN = os.path.join(KPM, "icon-book.bin")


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
    print("preview ->", out.replace(REPO + os.sep, ""))


def main(argv):
    if "--check" in argv:
        ok = check()
        preview()
        return 0 if ok else 2
    if not install_device():
        return 1
    print("installed:")
    for p in [ICON_PNG, ICON_BIN, ICON_BOOK_BIN]:
        if os.path.exists(p):
            print("  %-58s %8d B  md5 %s" % (p.replace(REPO + os.sep, ""),
                                             os.path.getsize(p), md5(p)[:8]))
    preview()
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))