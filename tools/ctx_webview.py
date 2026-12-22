import re, os
base = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
def ctx(f, kw, before=300, after=500, maxn=6):
    data=open(os.path.join(base,f),'rb').read()
    print('=====', f, '::', kw)
    for i,m in enumerate(re.finditer(re.escape(kw.encode()), data)):
        if i>=maxn: break
        seg=data[max(0,m.start()-before):m.end()+after]
        txt=''.join(chr(c) if 32<=c<127 or c in (10,9) else '.' for c in seg)
        print('--- @', m.start()); print(txt)
ctx('kindle-legado', 'WebView', 400, 600, 5)
ctx('kindle-legado', 'searchWebView', 300, 500, 2)
ctx('kindle-worker', 'the book source requires a WebView', 500, 500, 2)
ctx('kindle-worker', 'webViewGetSource', 400, 600, 3)
ctx('kindle-worker', 'java.webView', 500, 500, 4)