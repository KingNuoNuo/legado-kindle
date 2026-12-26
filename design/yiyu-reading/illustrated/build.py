# -*- coding: utf-8 -*-
"""一隅阅读 · 带图画版 logo 生成脚本

原料：raw/gen-full-3.png（版画窗边阅读角 + 字标，sn-image-generate 生成）
      raw/gen-mark-2.png（极简版画标志，用作应用图标）
本脚本只做确定性的后期处理：品牌三色映射、缩放、灰阶化、图标裁切与圆角。
用法：python design/yiyu-reading/illustrated/build.py
"""
import os
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.abspath(__file__))
RAW = os.path.join(ROOT, "raw")

# 品牌输出色：墨 #141311 / 印泥红 #A8382A / 纸 #F6F2E8
INK_OUT = (20, 19, 17)
RED_OUT = (168, 56, 42)
PAPER_OUT = (246, 242, 232)

# 原图测得的锚点（按 R/G/B 分通道）：墨 / 朱红 / 纸
FULL_ANCHORS = dict(
    ink=(35, 28, 24), red=(187, 84, 58), paper=(247, 210, 176),
)
MARK_ANCHORS = dict(
    ink=(10, 5, 7), red=(197, 49, 19), paper=(255, 244, 223),
)


def make_lut(x0, y0, x1, y1, x2, y2):
    """三点分段线性 LUT：in 锚点 (x0,x1,x2) -> out 锚点 (y0,y1,y2)。"""
    lut = []
    for v in range(256):
        if v <= x0:
            y = y0
        elif v >= x2:
            y = y2
        elif v <= x1:
            t = (v - x0) / float(x1 - x0) if x1 != x0 else 1.0
            y = y0 + t * (y1 - y0)
        else:
            t = (v - x1) / float(x2 - x1) if x2 != x1 else 0.0
            y = y1 + t * (y2 - y1)
        lut.append(int(round(max(0, min(255, y)))))
    return lut


def grade(img, anchors):
    """把墨/红/纸三色精确映射到品牌色，中间调随分段线性曲线过渡。"""
    chans = img.convert("RGB").split()
    out = []
    for c in range(3):
        x0, x1, x2 = anchors["ink"][c], anchors["red"][c], anchors["paper"][c]
        y0, y1, y2 = INK_OUT[c], RED_OUT[c], PAPER_OUT[c]
        out.append(chans[c].point(make_lut(x0, y0, x1, y1, x2, y2)))
    return Image.merge("RGB", out)


def build_logo():
    raw = Image.open(os.path.join(RAW, "gen-full-3.png"))
    graded = grade(raw, FULL_ANCHORS)
    logo = graded.resize((600, 900), Image.LANCZOS)
    logo.save(os.path.join(ROOT, "logo.png"), optimize=True)
    # 电子墨水灰阶版：单通道 L，纸/墨拉伸到更干净的 244/16 两级
    gray = logo.convert("L")
    # 纸底 luminance≈242、墨≈19：线性轻微展开，朱印落到约 88（16 级灰阶下仍清晰）
    gray = gray.point(lambda v: int(round(max(0, min(255, (v - 19) * (244 - 16) / (242.0 - 19.0) + 16)))))
    gray.save(os.path.join(ROOT, "logo-eink.png"), optimize=True)
    print("logo.png", logo.size, "| logo-eink.png", gray.size, gray.mode)


def build_icon():
    raw = Image.open(os.path.join(RAW, "gen-mark-2.png"))
    graded = grade(raw, MARK_ANCHORS)
    # 内容包围盒（距纸底差异 > 40），四边留 44px 呼吸
    bg = Image.new("RGB", graded.size, MARK_ANCHORS["paper"])
    from PIL import ImageChops
    diff = ImageChops.difference(graded, bg).convert("L").point(lambda v: 255 if v > 40 else 0)
    x0, y0, x1, y1 = diff.getbbox()
    m = 44
    crop = graded.crop((x0 - m, y0 - m, x1 + m, y1 + m))
    # 在 512 方画布内等比放入，上下留 34px
    S = 512
    inner_h = S - 68
    scale = inner_h / float(crop.size[1])
    nw = int(round(crop.size[0] * scale))
    nh = inner_h
    mark = crop.resize((nw, nh), Image.LANCZOS)
    canvas = Image.new("RGBA", (S, S), PAPER_OUT + (255,))
    canvas.paste(mark, ((S - nw) // 2, 34))
    # 圆角蒙版（4x 超采样抗锯齿）
    ss = 4
    mask = Image.new("L", (S * ss, S * ss), 0)
    d = ImageDraw.Draw(mask)
    d.rounded_rectangle((0, 0, S * ss - 1, S * ss - 1), radius=72 * ss, fill=255)
    mask = mask.resize((S, S), Image.LANCZOS)
    canvas.putalpha(mask)
    canvas.save(os.path.join(ROOT, "icon.png"), optimize=True)
    print("icon.png", canvas.size, canvas.mode, "crop", crop.size, "mark", (nw, nh), "bbox", (x0, y0, x1, y1))


if __name__ == "__main__":
    os.makedirs(RAW, exist_ok=True)
    build_logo()
    build_icon()
