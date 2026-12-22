
# -*- coding: utf-8 -*-
from PIL import ImageFont
UI = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/fonts/AlibabaPuHuiTi-3-55-Regular.ttf"
TT = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/fonts/LXGWWenKai-Regular.ttf"
SR = r"C:/Windows/Fonts/georgia.ttf"
try:
    from fontTools.ttLib import TTFont
    def cov(path, chars):
        f = TTFont(path, fontNumber=0)
        cmap = f.getBestCmap()
        return [c for c in chars if ord(c) not in cmap]
    allc = set("阅读历史次小时分日均个在读书籍切换年份本月共万字章第·—‹›《》｜/0123456789:–")
    for name, p in [("UI",UI),("TITLE",TT),("SERIF",SR)]:
        print(name, "missing:", cov(p, allc))
except Exception as e:
    print("fontTools err", e)
def w(path, size, s):
    return ImageFont.truetype(path, size).getlength(s)
print("year 2026 @126:", w(SR,126,"2026"))
print("stat1 '42 小时 18 分' @36:", w(UI,36,"42 小时 18 分"))
print("stat2 '128 次' @36:", w(UI,36,"128 次"))
print("stat3 '23 本' @36:", w(UI,36,"23 本"))
print("month right '本月 13 次 · 6 小时 36 分 · 4 本书' @22:", w(UI,22,"本月 13 次 · 6 小时 36 分 · 4 本书"))
print("title '夜航西飞' @30:", w(TT,30,"夜航西飞"))
print("chap '第 1 章 · 地方政府的权力' @22:", w(UI,22,"第 1 章 · 地方政府的权力"))
print("time '21:04–21:38' @24:", w(UI,24,"21:04–21:38"))
print("dur '34 分钟' @26:", w(UI,26,"34 分钟"))
print("chars '约 1.2 万字' @20:", w(UI,20,"约 1.2 万字"))
print("day 18 @60:", w(SR,60,"18"))
print("weekday '周五 · 1h28m' @18:", w(UI,18,"周五 · 1h28m"))
print("month '12' @62:", w(SR,62,"12"))
print("header title '阅读历史' @44:", w(UI,44,"阅读历史"))
