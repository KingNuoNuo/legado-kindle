import re
p = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-legado'
data = open(p,'rb').read()
chars = '⚙🔍📁🗑⭐☰✎🔖⬇📖📋⋯…‹›→≡✓✕☁🔋🔊🌙☀🔔📌🗂📝✏🔗⚡⏸▶◀'
for ch in chars:
    b = ch.encode('utf-8')
    c = data.count(b)
    if c: print(repr(ch), hex(ord(ch)), c)
# also single chars used as icons: '‹' '›' etc context
for ch in ['‹','›','→','≡']:
    b=ch.encode('utf-8')
    for m in re.finditer(re.escape(b), data):
        print('CTX', repr(ch), repr(data[m.start()-30:m.start()+40]))
        break
