import re, os
fp = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-worker'
data = open(fp,'rb').read()
for m in re.finditer(rb'webView|webview|WEBVIEW|WebView', data):
    i=m.start()
    seg=data[max(0,i-300):i+400]
    txt=seg.decode('utf-8','replace')
    txt=''.join(c if (32<=ord(c)<127 or c in '\n\t' or ord(c)>127) else '.' for c in txt)
    print('@@@', i, m.group(0).decode('latin1'))
    print(txt[:700])
    print('------')