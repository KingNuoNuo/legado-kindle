import re, os
root = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1'
bins = [r'kindle-legado\bin\kindlehf\kindle-legado', r'kindle-legado\bin\kindlehf\kindle-pages', r'kindle-legado\bin\kindlehf\kindle-worker']
for rel in bins:
    p = os.path.join(root, rel)
    data = open(p,'rb').read()
    print('====', rel, len(data))
    for sig,name in [(b'\x89PNG\r\n\x1a\n','PNG'),(b'<svg','SVG'),(b'\xff\xd8\xff','JPG'),(b'RIFF','RIFF')]:
        print(' ', name, data.count(sig))
    for kw in [b'icon', b'Icon', b'glyph', b'symbol', b'.ttf', b'.otf', b'WenKai', b'PuHui', b'Alibaba', b'Emoji', b'Noto', b'FreeType', b'FT_', b'stb_truetype', b'harfbuzz', b'hb_', b'font', b'Font', b'draw_']:
        c = data.count(kw)
        if c: print(' ', kw.decode('latin1'), c)
    strs = set()
    for m in re.finditer(rb'[A-Za-z0-9_./-]*(?:WenKai|PuHui|Noto|Emoji|fonts/)[A-Za-z0-9_./-]*', data):
        s = m.group().decode('latin1')
        if len(s) > 4: strs.add(s[:160])
    for s in sorted(strs)[:40]: print('   STR', s)
