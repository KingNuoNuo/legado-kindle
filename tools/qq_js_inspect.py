import os, re
d = r'D:\deepseek\legado-kindle\tools\qq_js'
for n in sorted(os.listdir(d)):
    js = open(os.path.join(d,n), encoding='utf-8', errors='replace').read()
    if n in ('C2-TMpwy.js','B2zed64s.js'):
        print('##', n, 'len', len(js))
        for kw in ['Download','download','GetDownload','GetFileMetas','getDownloadUrl','GetFilesetIDByCode','GetDevURLByCache','trpc','batch']:
            idx = [m.start() for m in re.finditer(kw, js)]
            if idx: print('  ', kw, len(idx), '::', js[max(0,idx[0]-100):idx[0]+160].replace('\n',' '))
    for kw in ['getDownloadUrl','GetDevURLByCache','GetFileMetas']:
        for m in re.finditer(kw, js):
            print('CTX', n, kw, '::', js[max(0,m.start()-200):m.start()+300].replace('\n',' ')[:480])