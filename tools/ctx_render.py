import re, os
base = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
for f in ['kindle-legado','kindle-worker','kindle-pages']:
    d=open(os.path.join(base,f),'rb').read()
    print('####', f)
    for kw in [b'kindle-pages', b'kindle-mobi', b'kindle-worker', b'pages', b'fixed_page', b'mobi', b'--render', b'stdin', b'--fixed', b'raster', b'mupdf', b'libmupdf', b'FreeType', b'freetype', b'harfbuzz', b'fribidi', b'libunibreak', b'sheenbidi', b'raqm', b'fontconfig', b'CIDFont', b'Adobe', b'Source Han']:
        c=d.count(kw)
        if c: print('  ', kw.decode(), c)
# contexts for font engine in main
m=open(os.path.join(base,'kindle-legado'),'rb').read().decode('latin1')
for kw in ['FreeType','freetype','truetype','hinting-engine','hinting']:
    for mm in list(re.finditer(re.escape(kw), m))[:3]:
        print('MAIN', kw, '@', mm.start(), '::', ''.join(c if 32<=ord(c)<127 else '.' for c in m[max(0,mm.start()-120):mm.start()+180]))
# worker mupdf/pdf
w=open(os.path.join(base,'kindle-worker'),'rb').read().decode('latin1')
for kw in ['kindle-pages','mupdf','MuPDF','pdf']:
    idx=[mm.start() for mm in re.finditer(kw, w)]
    print('WORKER', kw, len(idx), [w[max(0,i-60):i+100].replace('\n',' ')[:160] for i in idx[:2]])