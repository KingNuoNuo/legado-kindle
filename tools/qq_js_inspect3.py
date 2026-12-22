import os, re
fp = r'D:\deepseek\legado-kindle\tools\qq_js\N0jLUVNQ.js'
js = open(fp, encoding='utf-8', errors='replace').read()
print('len', len(js))
for kw in ['BatchDownload','BatchFetchDownloadFiles','GetDevURLByCache','GetFileMetas','downloadUrl','download_url','rkey','weixin.qq.com','mqq','QQ','openInQQ','batch_download']:
    idx = [m.start() for m in re.finditer(kw, js, re.I)]
    print('KW', kw, len(idx))
    for i in idx[:3]: print('   ', js[max(0,i-160):i+220].replace('\n',' '))