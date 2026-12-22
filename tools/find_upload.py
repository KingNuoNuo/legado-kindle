import os, time
roots = [
    r'C:\Users\svp\.minimax\v2\sessions\2026\12\18\13-34-47-145-session_bXZzX2M4MjM0MjkxYTdmNTQ1MWQ4OTcxYWMzYmJiMjRhMTVi',
    r'C:\Users\svp\.minimax\v2\sessions\2026\12\18\13-00-06-876-session_bXZzX2MwZDA2ZjM5YmI2NzQzOTliZDc5NDMyYzViMWUyMTUy',
    r'D:\deepseek\legado-kindle',
]
print('NOW', time.strftime('%H:%M:%S'))
for root in roots:
    print('##', root)
    hits = []
    if not os.path.isdir(root): print('  (missing)'); continue
    for dp, dn, fn in os.walk(root):
        dn[:] = [d for d in dn if d not in ('.git','target','node_modules','third_party','legado-core')]
        for f in fn:
            fp = os.path.join(dp, f)
            try: mt = os.path.getmtime(fp); sz = os.path.getsize(fp)
            except OSError: continue
            if f.lower().endswith(('.zip','.rar','.7z','.tar','.gz','.tgz','.bz2','.xz','.kpkg','.apk')):
                hits.append((mt, sz, os.path.relpath(fp, root)))
    hits.sort(reverse=True)
    for mt, sz, rel in hits[:25]:
        print(' ', time.strftime('%m-%d %H:%M:%S', time.localtime(mt)), '%10d' % sz, rel)
# also scan user profile upload-ish dirs for recent big archives
import glob
for pat in [r'C:\Users\svp\.minimax\**\*.*', ]:
    pass
up = r'C:\Users\svp\.minimax'
cands = []
for dp, dn, fn in os.walk(up):
    dn[:] = [d for d in dn if d not in ('node_modules','.git')]
    # skip heavy dirs
    for f in fn:
        if f.lower().endswith(('.zip','.rar','.7z','.tar','.gz','.tgz')):
            fp = os.path.join(dp, f)
            try: mt = os.path.getmtime(fp); sz = os.path.getsize(fp)
            except OSError: continue
            if time.time() - mt < 3*3600:
                cands.append((mt, sz, fp))
cands.sort(reverse=True)
print('## recent archives under .minimax (3h)')
for mt, sz, fp in cands[:20]:
    print(' ', time.strftime('%H:%M:%S', time.localtime(mt)), '%10d' % sz, fp)