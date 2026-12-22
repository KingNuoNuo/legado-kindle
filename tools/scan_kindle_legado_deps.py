import os, re, collections
root = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1'
# list release root/docs
for dp, dn, fn in os.walk(root):
    if '__MACOSX' in dp: continue
    for f in fn:
        if f.lower().endswith(('.md','.txt','.json','.lua','.toml')):
            print('DOC', os.path.relpath(os.path.join(dp,f), root), os.path.getsize(os.path.join(dp,f)))
for f in ['kindle-worker','kindle-pages','kindle-mobi','kindle-legado']:
    p = os.path.join(root, 'kindle-legado', 'bin', 'kindlehf', f)
    d = open(p,'rb').read()
    crates = collections.Counter()
    for m in re.finditer(rb'registry/([a-z0-9_-]+)-([0-9][0-9A-Za-z.+_-]*?)/(?:src|Cargo)', d):
        crates[m.group(1).decode()] += 1
    print('====', f, 'crates', len(crates))
    print(', '.join(k for k,_ in crates.most_common()))
    # look for github/open source names
    for kw in [b'mupdf', b'MuPDF', b'libmobi', b'kindle-mobi', b'rbook', b'epublib', b'calibre', b'fb2', b'libreoffice', b'libxml', b'epub.js', b'foliate', b'koreader', b'KOReader', b'crengine', b'CoolReader', b'legado', b'Legado']:
        c = d.count(kw)
        if c: print('  kw', kw.decode(), c)
