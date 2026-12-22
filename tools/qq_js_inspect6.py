import re
fp = r'D:\deepseek\legado-kindle\tools\qq_js\DAeKAFOq.js'
js = open(fp, encoding='utf-8', errors='replace').read()
for m in re.finditer(r'\bsn\s*=', js):
    print('@', m.start(), '::', js[max(0,m.start()-200):m.start()+700].replace('\n',' '))
    print('---')
for m in re.finditer(r'const rn=|function rn\(|\brn=', js):
    print('rn @', m.start(), '::', js[max(0,m.start()-100):m.start()+500].replace('\n',' '))