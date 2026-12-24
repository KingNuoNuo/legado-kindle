import os, sys
sys.path.insert(0, r'D:\deepseek\legado-kindle\tools\pydeps')
from fontTools import subset
from fontTools.ttLib import TTFont
import glob
import unicodedata as _ud

src = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\AlibabaPuHuiTi-3-55-Regular.ttf'
outs = [
    r'D:\deepseek\legado-kindle\legado-kindle-rs\kpm\legado-kindle\assets\ui-font.ttf',
    r'D:\deepseek\legado-kindle\yuedu-eink-rs\kpm\yuedu-eink\assets\ui-font.ttf',
]
# 两个项目的源码都参与字符收集，保证同一份字体覆盖两边界面文案
src_roots = [
    r'D:\deepseek\legado-kindle\legado-kindle-rs\src',
    r'D:\deepseek\legado-kindle\yuedu-eink-rs\src',
]
text = ''
src_glob = []
for root in src_roots:
    src_glob += sorted(glob.glob(os.path.join(root, '*.rs')))
    src_glob += sorted(glob.glob(os.path.join(root, '**', '*.rs'), recursive=True))
for p in sorted(set(src_glob)):
    text += open(p, encoding='utf-8-sig').read()
chars = set(text) | set(chr(c) for c in range(0x20, 0x7f))
chars |= set('，。、；：？！“”‘’（）《》【】「」『』…·—－％％＋－×÷‹›→←↑↓℃')
# 收全 GB2312 常用简体汉字（6763 字），避免界面动态中文缺字
for _hi in range(0xB0, 0xF8):
    for _lo in range(0xA1, 0xFF):
        try:
            chars.add(bytes([_hi, _lo]).decode('gb2312'))
        except UnicodeDecodeError:
            pass
# 去掉控制字符和 BOM 等不可见字符
chars = {c for c in chars if ord(c) >= 0x20 and _ud.category(c)[0] != 'C'}
s = ''.join(sorted(chars))
print('chars:', len(s))
opts = subset.Options()
opts.name_IDs = ['*']
opts.name_legacy = True
opts.name_languages = ['*']
opts.notdef_outline = True
opts.recommended_glyphs = True
font = TTFont(src)
ss = subset.Subsetter(options=opts)
ss.populate(text=s)
ss.subset(font)
# 只写一次，其余路径复制同一份字节，确保各项目 ui-font.ttf 完全一致
import shutil
os.makedirs(os.path.dirname(outs[0]), exist_ok=True)
font.save(outs[0])
for out in outs[1:]:
    os.makedirs(os.path.dirname(out), exist_ok=True)
    shutil.copyfile(outs[0], out)
for out in outs:
    print('saved', out, os.path.getsize(out), 'bytes')
    # verify cmap coverage
    f2 = TTFont(out)
    cmap = f2.getBestCmap()
    missing = [c for c in s if ord(c) not in cmap and c not in ' \u3000']
    print('  glyphs:', len(f2.getGlyphOrder()), 'missing:', len(missing), ''.join(missing[:40]))
    f2.close()
