import os, time
now=time.time()
print('NOW', time.strftime('%H:%M:%S'))
skip = ('\\Windows\\','\\Program Files','\\ProgramData','\\$Recycle.Bin','\\System Volume Information','\\node_modules\\','\\.git\\','\\target\\','\\legado-core\\','\\third_party\\','\\v2\\sessions')
for base in [r'C:\Users\svp', r'D:\deepseek\legado-kindle', r'C:\Users\svp\.minimax']:
    for dp, dn, fn in os.walk(base):
        dn[:] = [d for d in dn if d not in ('node_modules','target','.git','third_party','legado-core','Cache','Code Cache','GPUCache','DawnCache')]
        if any(s in dp for s in skip[5:]): continue
        for f in fn:
            fp = os.path.join(dp,f)
            try:
                mt=os.path.getmtime(fp); sz=os.path.getsize(fp)
            except OSError: continue
            if now-mt < 25*60 and sz > 20000:
                print(time.strftime('%H:%M:%S', time.localtime(mt)), '%10d'%sz, fp)
print('## .minimax v2 top dirs')
v2=r'C:\Users\svp\.minimax\v2'
if os.path.isdir(v2):
    for d in sorted(os.listdir(v2)): print(' ', d)