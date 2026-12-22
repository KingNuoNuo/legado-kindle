import os, re
d = r'D:\deepseek\legado-kindle\tools\qq_js'
for n in ['C2-TMpwy.js','B2zed64s.js']:
    print(n, open(os.path.join(d,n), encoding='utf-8', errors='replace').read()[:400])
js = open(os.path.join(d,'PbphJxG0.js'), encoding='utf-8', errors='replace').read()
i = js.find('BatchFetchDownloadFiles')
print('...around BatchFetchDownloadFiles...')
print(js[max(0,i-1500):i+2500])