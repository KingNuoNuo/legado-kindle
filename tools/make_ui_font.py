import os, sys
sys.path.insert(0, r'D:\deepseek\legado-kindle\tools\pydeps')
from fontTools import subset
from fontTools.ttLib import TTFont

src = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\AlibabaPuHuiTi-3-55-Regular.ttf'
out = r'D:\deepseek\legado-kindle\legado-kindle-rs\kpm\legado-kindle\assets\ui-font.ttf'
os.makedirs(os.path.dirname(out), exist_ok=True)
import glob
text = ''
for p in sorted(glob.glob(r'D:\deepseek\legado-kindle\legado-kindle-rs\src\*.rs')):
    text += open(p, encoding='utf-8').read()
chars = set(text) | set(chr(c) for c in range(0x20, 0x7f))
chars |= set('，。、；：？！“”‘’（）《》【】「」『』…·—－％％＋－×÷‹›→←↑↓℃')
# 去掉控制字符
chars = {c for c in chars if ord(c) >= 0x20}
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
font.save(out)
print('saved', out, os.path.getsize(out), 'bytes')
# verify cmap coverage
f2 = TTFont(out)
cmap = f2.getBestCmap()
missing = [c for c in s if ord(c) not in cmap and c not in ' \u3000']
print('glyphs:', len(f2.getGlyphOrder()), 'missing:', len(missing), ''.join(missing[:40]))
