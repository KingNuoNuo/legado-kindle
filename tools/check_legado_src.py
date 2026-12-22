import re
p = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-legado'
data = open(p,'rb').read()
strs = [m.group().decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{4,}', data)]
srcs = [s for s in strs if re.search(r'\.(c|h|cc|cpp|rs):', s)]
print('src-like count', len(srcs))
for s in srcs[:120]: print('  SRC', s[:160])
# lines containing .c or .h standalone
files = sorted(set(s for s in strs if re.fullmatch(r'[a-z0-9_/-]+\.(c|h|cc|cpp)', s)))
print('files:', files[:200])
# unicode symbol strings
u = [m.group().decode('utf-8','ignore') for m in re.finditer(rb'(?:[\xe2-\xe3][\x80-\xbf]{2}|[\xe2][\x80-\xbf][\xe2][\x80-\xbf]{2}?){1,4}', data)]
print('utf8 candidates', len(u))
import collections
c = collections.Counter(u)
for s,n in c.most_common(80):
    if any(ord(ch) > 0x2000 and ord(ch) < 0x3000 or ord(ch)>0x1F000 for ch in s):
        print('SYM', repr(s), n)
