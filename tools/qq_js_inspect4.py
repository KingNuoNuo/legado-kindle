import re
d = r'D:\deepseek\legado-kindle\tools\qq_js'
for n in ['N0jLUVNQ.js','PbphJxG0.js','DAeKAFOq.js','C_gV0XoO.js']:
    js = open(d+'\\'+n, encoding='utf-8', errors='replace').read()
    for kw in ['BatchDownload','download_limit_status','downloadLimitStatus','ONLY_QQ','GetDevURLByCache','GenerateDevID','BatchFetchDownloadFiles']:
        for m in list(re.finditer(kw, js))[:4]:
            print('##', n, kw, '@', m.start())
            print(js[max(0,m.start()-300):m.start()+400].replace('\n',' ')[:700])
            print()