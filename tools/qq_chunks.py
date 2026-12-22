import re
js = open(r'D:\deepseek\legado-kindle\tools\qq_main.js', encoding='utf-8', errors='replace').read()
names = sorted(set(re.findall(r'\./([A-Za-z0-9_\-]+\.js)', js)))
print('imported chunks:', names)
# find route definitions
for m in re.finditer(r'path:"([^"]+)",component:[^}]{0,160}', js):
    print('route', m.group(0)[:220])