import re
p = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-worker'
d = open(p,'rb').read()
for kw in [b'kindle-mobi', b'EPUB navigation', b'fixed-page', b'FB2', b'DOCX', b'RTF', b'libmobi', b'calibre']:
    print('====', kw.decode(), d.count(kw))
    for m in list(re.finditer(re.escape(kw), d))[:2]:
        i=m.start(); seg=d[max(0,i-220):i+320]
        runs=re.findall(rb'[\x20-\x7e]{4,}', seg)
        print(' | '.join(x.decode('ascii','replace') for x in runs)[:700])
