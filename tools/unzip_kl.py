import zipfile, os
src = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1.zip'
dst = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1'
os.makedirs(dst, exist_ok=True)
z = zipfile.ZipFile(src)
def fixname(info):
    n = info.filename
    if not (info.flag_bits & 0x800):
        try: n = n.encode('cp437').decode('gbk')
        except Exception:
            try: n = n.encode('cp437').decode('utf-8')
            except Exception: pass
    return n
for info in z.infolist():
    name = fixname(info)
    target = os.path.join(dst, name)
    if name.endswith('/'):
        os.makedirs(target, exist_ok=True); continue
    os.makedirs(os.path.dirname(target), exist_ok=True)
    with open(target, 'wb') as f: f.write(z.read(info))
print('extracted to', dst)
for dp, dn, fn in os.walk(dst):
    dn.sort();
    rel = os.path.relpath(dp, dst)
    if '__MACOSX' in rel: continue
    print('DIR', rel, 'files:', len(fn))
    for f in sorted(fn)[:25]:
        fp = os.path.join(dp, f)
        print('   ', os.path.getsize(fp), f)