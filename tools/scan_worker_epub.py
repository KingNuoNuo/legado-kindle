import re
p = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-worker'
d = open(p,'rb').read()
for kw in [b'rbook', b'epub.js', b'kindle_epub', b'kindle_local_books', b'kindle_android_epub', b'fixed EPUB', b'EPUB']:
    print('====', kw.decode())
    for m in list(re.finditer(re.escape(kw), d))[:3]:
        i=m.start()
        seg=d[max(0,i-250):i+350]
        runs=re.findall(rb'[\x20-\x7e]{4,}', seg)
        print(' | '.join(x.decode('ascii','replace') for x in runs)[:800])
