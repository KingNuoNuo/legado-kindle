import os, time, string
now=time.time()
exts=('.zip','.rar','.7z','.tar','.gz','.tgz','.bz2','.xz')
skip=('Windows','Program Files','Program Files (x86)','ProgramData','$Recycle.Bin','System Volume Information','node_modules','.git','target','AppData')
for drive in string.ascii_uppercase:
    root=drive+':\\'
    if not os.path.isdir(root): continue
    for dp, dn, fn in os.walk(root):
        if dp[len(root):].count(os.sep) > 5: dn[:]=[]; continue
        dn[:]=[d for d in dn if d not in skip and not d.startswith('.')]
        for f in fn:
            if f.lower().endswith(exts):
                fp=os.path.join(dp,f)
                try: mt=os.path.getmtime(fp); sz=os.path.getsize(fp)
                except OSError: continue
                if now-mt < 90*60:
                    print(time.strftime('%H:%M:%S', time.localtime(mt)), '%10d'%sz, fp)