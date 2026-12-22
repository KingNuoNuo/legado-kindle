import re
fp = r'D:\deepseek\legado-kindle\tools\qq_js\PbphJxG0.js'
js = open(fp, encoding='utf-8', errors='replace').read()
for name in ['vr','dr','_r','Sr','Er','fr']:
    for m in list(re.finditer(r'(?:const |,|;)\s*'+re.escape(name)+r'\s*=', js))[:3]:
        print('##', name, '@', m.start())
        print(js[m.start():m.start()+900].replace('\n',' '))
        print()
# find _r definition directly: search 'function _r' or '_r='
for m in re.finditer(r'_r\s*=', js):
    print('_r@', m.start(), js[m.start():m.start()+1500])