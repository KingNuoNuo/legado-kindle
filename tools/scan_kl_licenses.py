import zipfile, os, re
zp = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1.zip'
if os.path.isfile(zp):
    z = zipfile.ZipFile(zp)
    names = z.namelist()
    print('zip entries', len(names))
    for n in names:
        if re.search(r'licen|MANIFEST|NOTICE|README|COPYING|source|third', n, re.I):
            print(' ', n, z.getinfo(n).file_size)
    for n in names:
        if n.endswith('MANIFEST.json'):
            d = z.read(n).decode('utf-8','replace')
            print('MANIFEST head:', d[:1000])
            break
# search kindle-legado dir for license files
root = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1'
for dp, dn, fn in os.walk(root):
    if '__MACOSX' in dp: continue
    for f in fn:
        if re.search(r'licen|notice|manifest', f, re.I):
            print('LOCAL', os.path.relpath(os.path.join(dp,f), root))
