import re
fp = r'D:\deepseek\legado-kindle\tools\qq_js\PbphJxG0.js'
js = open(fp, encoding='utf-8', errors='replace').read()
for kw in ['SCENE_TYPE_OTHER_EXTERNAL','SCENE_TYPE_WE_CHAT']:
    for m in list(re.finditer(kw, js))[:2]:
        print('##',kw,'@',m.start(),'::',js[max(0,m.start()-500):m.start()+200])
for m in list(re.finditer(r'(?:const |,|;)\s*ur\s*=', js))[:4]:
    print('ur@', m.start(), '::', js[m.start():m.start()+700])
for m in list(re.finditer(r'function ur\(|\bur\s*=\s*\(', js))[:4]:
    print('ur fn@', m.start(), '::', js[m.start():m.start()+700])
# HmacSHA1 import hr
print(js[:600])