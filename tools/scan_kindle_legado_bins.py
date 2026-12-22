import os, re, collections
root = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
files = ['kindle-legado','kindle-worker','kindle-mobi','kindle-pages','screen-refresh','device-info']
for f in files:
    p = os.path.join(root, f)
    d = open(p,'rb').read()
    print('=====', f, len(d), d[:4])
    # cargo registry crate paths
    crates = collections.Counter(m.decode('ascii','replace') for m in re.findall(rb'/cargo/registry/src/[^/]+/([A-Za-z0-9_.-]+)/', d))
    print(' cargo crates:', ', '.join(f'{k}:{v}' for k,v in crates.most_common(40)))
    # local source paths src/...
    paths = collections.Counter(m.decode('ascii','replace') for m in re.findall(rb'(?:src|core|crates)/[A-Za-z0-9_./-]+\.rs', d))
    print(' local paths:', ', '.join(list(paths)[:40]))
    for kw in [b'epub', b'EPUB', b'jsoup', b'epublib', b'mobi', b'MOBI', b'palm', b'umd', b'UMD', b'pdf', b'PDF', b'chardetng', b'encoding_rs', b'zip', b'quick-xml', b'html5ever', b'kuchiki', b'scraper', b'regex', b'mobi_parser']:
        c = d.count(kw)
        if c: print('  kw', kw.decode(), c)
