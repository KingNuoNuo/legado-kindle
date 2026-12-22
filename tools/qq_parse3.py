import re
h = open(r'D:\deepseek\legado-kindle\tools\qqfile_page.html', encoding='utf-8', errors='replace').read()
print('len', len(h))
i = h.find('multimedia.qfile.qq.com')
print('first url at', i)
seg = h[max(0,i-2500):i+1200]
print(seg)
print('==== all http urls in file (unique) ====')
urls = re.findall(r'https?://[^"\\\s<>]+', h)
seen=set()
for u in urls:
    u=u[:300]
    if any(k in u for k in ['cdn-go','w3.org','qq.com/q/','qpic','gtimg','res.wx']): continue
    if u in seen: continue
    seen.add(u); print(u[:300])