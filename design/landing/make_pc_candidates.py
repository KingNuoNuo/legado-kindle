# -*- coding: utf-8 -*-
"""生成 PC 安装器图标候选（不写入生产路径，只出预览与候选文件）。

用法：python design/landing/make_pc_candidates.py
产出：design/landing/pc-candidates/{arch,seal,legacy}/icon-256.png、icon-32.png、compare.png
"""
import os

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))
YIYU = os.path.join(REPO, "design", "yiyu-reading")
PC = os.path.join(REPO, "pc-installer", "src-tauri", "icons")
OUT = os.path.join(HERE, "pc-candidates")
ARCH_RAW = os.path.join(YIYU, "styles", "raw", "s4-midcentury.png")
ARCH_CROP = (113, 110, 1935, 1932)
SEAL = os.path.join(YIYU, "icon.png")

FONT_CANDIDATES = (r"C:\Windows\Fonts\NotoSerifSC-VF.ttf", r"C:\Windows\Fonts\simhei.ttf",
                    r"C:\Windows\Fonts\msyh.ttc")


def font(size):
    for p in FONT_CANDIDATES:
        if os.path.exists(p):
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                pass
    return ImageFont.load_default()


def arch():
    with Image.open(ARCH_RAW) as im:
        return im.convert("RGB").crop(ARCH_CROP).convert("RGBA")


def seal():
    with Image.open(SEAL) as im:
        return im.convert("RGBA")


def legacy():
    with Image.open(os.path.join(PC, "icon.png")) as im:
        return im.convert("RGBA")


def main():
    os.makedirs(OUT, exist_ok=True)
    variants = [("arch", "插画方版", "中古色块 · 拱窗+马尾辫女孩+夜", arch()),
                ("seal", "朱印「隅」", "小尺寸辨识度更高", seal()),
                ("legacy", "现状（深色书本标）", "品牌那一轮没覆盖到", legacy())]
    for key, _, _, im in variants:
        d = os.path.join(OUT, key)
        os.makedirs(d, exist_ok=True)
        im.resize((256, 256), Image.LANCZOS).save(os.path.join(d, "icon-256.png"))
        im.resize((32, 32), Image.LANCZOS).save(os.path.join(d, "icon-32.png"))

    # 对比总览
    f_title, f_small = font(20), font(15)
    W, H = 320, 430
    sheet = Image.new("RGB", (W * len(variants), H), "#FFFFFF")
    d = ImageDraw.Draw(sheet)
    for i, (key, name, note, im) in enumerate(variants):
        big = im.resize((256, 256), Image.LANCZOS)
        sheet.paste(big, (i * W + 32, 14), big)
        small = im.resize((32, 32), Image.LANCZOS)
        sheet.paste(small, (i * W + 32, 286), small)
        d.text((i * W + 80, 290), "32px", font=f_small, fill="#666666")
        d.text((i * W + 20, 330), name, font=f_title, fill="#111111")
        d.text((i * W + 20, 360), note, font=f_small, fill="#666666")
    sheet.save(os.path.join(OUT, "compare.png"))
    print("candidates ->", OUT.replace(REPO + os.sep, ""))
    print("compare.png", sheet.size)


if __name__ == "__main__":
    main()