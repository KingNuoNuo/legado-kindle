import tarfile, os
p = r'D:\deepseek\legado-kindle\dist\kpm\legado-kindle_0.2.5_kindlehf.kpkg'
t = tarfile.open(p)
for m in t.getmembers(): print(m.size, m.name)
print('---dist tree---')
for dp, dn, fn in os.walk(r'D:\deepseek\legado-kindle\dist'):
    if any(x in dp for x in ['kpm-repo']): 
        if dp.count(os.sep) > 8: continue
    for f in fn:
        fp=os.path.join(dp,f)
        if 'legado-kindle_0.2.5' in fp or 'kpm-repo' in fp and f.endswith(('.json','.kpkg')):
            print(os.path.relpath(fp, r'D:\deepseek\legado-kindle\dist'), os.path.getsize(fp))