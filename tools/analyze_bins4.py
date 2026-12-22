import re, os
base = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
def getstrs(fp, minlen=6):
    data=open(fp,'rb').read()
    return data, [m.group(0).decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{%d,}'%minlen, data)]
for f in ['kindle-legado','kindle-worker','kindle-pages']:
    data, strs = getstrs(os.path.join(base,f))
    print('#########', f)
    # compiler comment section
    m = re.search(rb'GCC: [^\x00]{0,120}', data)
    print('gcc comment:', m.group(0).decode('latin1') if m else None)
    print('cxx markers:', {'GLIBCXX': data.count(b'GLIBCXX'), '__cxa': data.count(b'__cxa'), '_ZSt': data.count(b'_ZSt'), 'rust_begin': data.count(b'rust_begin_unwind'), 'rquickjs': data.count(b'rquickjs')})
    pats = [r'\.rs$', r'\.c$', r'\.cc$', r'\.cpp$', r'\.h$']
    srcs = sorted(set(s for s in strs if any(re.search(p, s) for p in pats) and ('/' in s)))
    print('source-like paths', len(srcs))
    for s in srcs[:25]: print('   ', s[:150])
    if f=='kindle-worker':
        for kw in ['kindle-worker','kindle_worker','JAVA','java.','webView','WebView','fetch','rhino','jsoup','undecodable','Base64','java/','rquickjs','quickjs-ng','quick-js']:
            ms=[s for s in strs if kw in s]
            print('  KW', kw, len(ms), [x[:100] for x in ms[:4]])
    if f=='kindle-legado':
        for kw in ['worker','Worker','/app/','kindle-legado','socket','epoll','ioctl','FBIO','mxcfb','htx','font','Font','chapter','Chapter','layout','render','rpc','surface','Surface','app_','ui_','touch','Tess','cedict','opencc','sqlite']:
            ms=[s for s in strs if kw in s]
            print('  KW', kw, len(ms), [x[:110] for x in ms[:4]])