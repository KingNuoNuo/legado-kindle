import re
fp = r'D:\deepseek\legado-kindle\tools\qq_js\DAeKAFOq.js'
js = open(fp, encoding='utf-8', errors='replace').read()
i = js.find('const ln=async')
print('---- ln region ----')
print(js[i:i+3600])
for kw in ['GetDownloadUrl','batch_download','BatchDownload','download/get','GetFileDownload','getDownload','/api/']:
    for m in list(re.finditer(kw, js, re.I))[:3]:
        print('KW', kw, '@', m.start(), '::', js[max(0,m.start()-150):m.start()+250].replace('\n',' '))