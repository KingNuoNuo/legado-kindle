import os, re
root=r'D:\deepseek\legado-kindle\kindle-legado-0.7.1'
targets=[r'kindle-legado\bin\kindlehf\kindle-legado', r'kindle-legado\bin\kindlehf\screen-refresh', r'kindle-legado\bin\kindlehf\fb-session', r'kindle-legado\bin\kindle-session.sh', r'kindle-legado\start.sh', r'kindle-legado\bin\power-session.sh']
kws=[b'refresh',b'Refresh',b'waveform',b'Waveform',b'GC16',b'GL16',b'GLD16',b'DU',b'A2',b'flash',b'Flash',b'ghost',b'ghost',b'full',b'partial',b'mxcfb',b'MTK',b'ioctl',b'update_mode',b'auto',b'quality',b'speed',b'clean',b'clear',b'black',b'white',b'period',b'every']
for rel in targets:
    p=os.path.join(root,rel)
    if not os.path.exists(p): continue
    d=open(p,'rb').read()
    print('=====', rel, len(d))
    if rel.endswith('.sh'):
        txt=d.decode('utf-8','replace')
        for i,line in enumerate(txt.splitlines(),1):
            if re.search(r'(?i)refresh|waveform|gc16|gl16|ghost|flash|partial|full|sleep|resume|wake', line):
                print(i, line[:180])
        continue
    for kw in kws:
        c=d.count(kw)
        if c: print(kw.decode('latin1'), c)
    # extract strings containing refresh-related words
    strs=[m.group().decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{4,}', d)]
    seen=set()
    for s in strs:
        if re.search(r'(?i)refresh|waveform|gc16|gl16|du4|a2|ghost|flash|mxcfb|update', s) and s not in seen:
            seen.add(s); print('  STR', s[:160])
            if len(seen)>80: break
