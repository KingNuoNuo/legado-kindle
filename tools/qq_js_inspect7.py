import re
fp = r'D:\deepseek\legado-kindle\tools\qq_js\DAeKAFOq.js'
js = open(fp, encoding='utf-8', errors='replace').read()
for pat in [r'\bme\s*=', r'\bie\s*=']:
    for m in list(re.finditer(pat, js))[:8]:
        print('PAT', pat, '@', m.start(), '::', js[max(0,m.start()-150):m.start()+600].replace('\n',' '))
        print('---')
# also from other chunk import aliases: find where DAeKAFOq imports 'me' or 'ie' from PbphJxG0? list import statement
print(js[:1200])