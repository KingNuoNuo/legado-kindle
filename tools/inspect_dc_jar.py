import zipfile, re
p=r'D:\deepseek\legado-kindle\stock-jars\displaycontroller.jar'
z=zipfile.ZipFile(p)
names=z.namelist()
print('entries',len(names))
cls=[n for n in names if n.endswith('.class')]
for n in cls:
    if re.search(r'(?i)eink|refresh|display|waveform|update', n): print(n)
print('--- strings in class files ---')
hits={}
for n in cls:
    b=z.read(n)
    for kw in [b'GC16',b'GL16',b'GC16_FAST',b'REAGL',b'DU',b'waveform',b'Waveform',b'refresh',b'Refresh',b'fullRefresh',b'clean',b'ghost',b'updateMode',b'update_mode']:
        if kw in b:
            hits.setdefault(kw.decode(),[]).append(n.split('/')[-1])
for k,v in hits.items(): print(k, len(v), v[:8])
