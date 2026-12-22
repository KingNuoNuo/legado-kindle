import re
js = open(r'D:\deepseek\legado-kindle\tools\qq_main.js', encoding='utf-8', errors='replace').read()
print('trpc hits', len(re.findall(r'trpc', js)))
for m in re.finditer(r'trpc[A-Za-z0-9_/\.\-]{3,80}', js): print(' ', m.group(0))
chunks = sorted(set(re.findall(r'[A-Za-z0-9_\-]+\.js', re.findall(r'[A-Za-z0-9_\-]+-[A-Za-z0-9_\-]+\.js', js) and js or js)))
print('chunk candidates', len(chunks))
for c in chunks[:60]: print(' ', c)
for kw in ['mcdn','qfile','flash','Flash','rkey','download']:
    idx=[m.start() for m in re.finditer(kw, js)]
    print(kw, len(idx), [js[max(0,i-60):i+80] for i in idx[:3]])