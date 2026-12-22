import re, os
root = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1'
p = os.path.join(root, r'kindle-legado\bin\kindlehf\kindle-legado')
data = open(p,'rb').read()
# extract printable ascii strings len>=4
strs = [(m.start(), m.group().decode('latin1')) for m in re.finditer(rb'[\x20-\x7e]{4,}', data)]
print('total strings', len(strs))
kws = ['icon','Icon','glyph','symbol','draw','menu','Menu','shelf','Shelf','font','Font','.ttf','.otf','.png','assets','launch','cover']
for i,(off,s) in enumerate(strs):
    if any(k in s for k in ['icon','Icon','glyph','symbol','.png','.ttf','.otf','assets']):
        print(hex(off), repr(s[:160]))
