import re
for p in [r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\power-session.sh', r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindle-session.sh']:
    try: d=open(p,encoding='utf-8',errors='replace').read()
    except Exception as e: print(e); continue
    print('====',p)
    for m in re.finditer('frontlight|flIntensity|flMaxIntensity|lipc-set-prop', d, re.I):
        i=m.start(); print(d[max(0,i-200):i+300]); print('---')
        break
    # print all lines containing front
    for ln in d.splitlines():
        if re.search('front|flIntensity|flMax', ln, re.I): print('LINE:', ln[:220])
