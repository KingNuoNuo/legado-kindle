import re
for f in [r'D:\deepseek\legado-kindle\stock-jars\libeinkViewer.so.1.0', r'D:\deepseek\legado-kindle\stock-jars\libpowerutil.so.1.0']:
    d=open(f,'rb').read()
    print('====',f,len(d))
    strs=[m.group().decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{4,}', d)]
    seen=set()
    for s in strs:
        if s in seen: continue
        seen.add(s)
        if re.search(r'(?i)eink|refresh|waveform|gc16|gl16|du\b|reagl|power|screen|update|battery|sleep|wake', s):
            print(' ',s[:160])
