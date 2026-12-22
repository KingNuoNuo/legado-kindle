import re
fp = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-legado'
data=open(fp,'rb').read()
for kw in [b'kindle-worker', b'kindle-pages', b'kindle-mobi', b'pages', b'Pages', b'fixed', b'Fixed', b'fork', b'posix_spawn', b'execv', b'popen', b'socketpair', b'pipe', b'stdin', b'stdout', b'json', b'JSON', b'--', b'usage:']:
    idx=[m.start() for m in re.finditer(re.escape(kw), data)]
    print('KW', kw.decode(), len(idx))
    for i in idx[:4]:
        seg=data[max(0,i-120):i+200]
        txt=''.join(chr(c) if 32<=c<127 else '.' for c in seg)
        print('   ', txt[:320])