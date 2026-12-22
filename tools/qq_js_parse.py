import re
js = open(r'D:\deepseek\legado-kindle\tools\qq_main.js', encoding='utf-8', errors='replace').read()
print('js len', len(js))
pats = [r'/api/[A-Za-z0-9_/\-\.]+', r'https?://[A-Za-z0-9\.\-]*qfile[A-Za-z0-9_/\.\-\?=&]*', r'get_[a-z_]+', r'download[A-Za-z_]*']
for p in pats:
    hits = sorted(set(re.findall(p, js)))
    print('PAT', p, len(hits))
    for h in hits[:80]: print('  ', h[:200])