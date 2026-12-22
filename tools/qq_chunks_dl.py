import os, urllib.request, re
base='https://qq-web.cdn-go.cn/monorepo/e40aec4c/qfile.qq.com_transfer/n-assets/'
out=r'D:\deepseek\legado-kindle\tools\qq_js'
os.makedirs(out, exist_ok=True)
names = ['C2-TMpwy.js','B2zed64s.js','BYakB1Ec.js','DAeKAFOq.js','DDf6StEY.js','DN6EZ0h9.js','DSueS3kb.js','C_gV0XoO.js','CDfvE138.js','C4JeyiO1.js','BmSMu5oz.js','ByPuiNOm.js','DsJ0lqXR.js','PbphJxG0.js','N0jLUVNQ.js','z5PB3lAV.js']
hdrs={'User-Agent':'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36'}
for n in names:
    fp=os.path.join(out,n)
    if not os.path.exists(fp):
        try:
            req=urllib.request.Request(base+n, headers=hdrs)
            data=urllib.request.urlopen(req, timeout=30).read()
            open(fp,'wb').write(data)
        except Exception as e:
            print('fail', n, e); continue
    js=open(fp,encoding='utf-8',errors='replace').read()
    if re.search(r'[Dd]ownload|get_?url|GetDownload|trpc|/api', js):
        hits=set(re.findall(r'/api/[A-Za-z0-9_/\-\.]+', js)) | set(re.findall(r'[Gg]et[A-Z][A-Za-z]+', js))
        print('##', n, len(js), 'hits:', list(hits)[:40])