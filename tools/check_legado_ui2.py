import re, os
p = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-legado'
data = open(p,'rb').read()
# ELF section names
for kw in [b'.symtab', b'.strtab', b'.debug', b'.rodata']:
    print(kw, data.count(kw))
# find all 'icon' / 'Icon' occurrences with surrounding context
for m in re.finditer(rb'[ -~]{0,60}(?:icon|Icon|ICON)[ -~]{0,60}', data):
    print('ICONCTX', repr(m.group().decode('latin1')))
print('----- UI-looking strings')
strs = [m.group().decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{3,}', data)]
interesting = [s for s in strs if re.search(r'(?i)\b(nav|tab|toolbar|draw|render|widget|canvas|button|glyph|icon|bitmap|image|round|rect|circle|stroke|line_to|move_to|curve|bezier|font_(load|draw|size)|freetype|ft_|stb|svg|png|jpeg|libpng|zlib)\b', s) and len(s) < 80]
for s in interesting[:200]:
    print('  ', s)
