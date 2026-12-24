# -*- coding: utf-8 -*-
import os, sys, json, shutil, re
sys.path.insert(0, r"D:\deepseek\legado-kindle\book-site\.venv\Lib\site-packages")
path = r"C:\Users\svp\Desktop\中国经典古典名著套装（共20册）.azw3"
print("exists:", os.path.exists(path), "size:", os.path.getsize(path) if os.path.exists(path) else 0)
with open(path, "rb") as f:
    head = f.read(80)
print("magic:", head[:32], "BOOKMOBI:", head[60:68])
import mobi
d, out = mobi.extract(path)
print("extracted:", out)
for root, dirs, files in os.walk(d):
    rel = os.path.relpath(root, d)
    if rel.count(os.sep) < 3:
        print("DIR", rel, "files:", len(files), [f for f in files[:8]])
if out.endswith(".epub"):
    import zipfile
    z = zipfile.ZipFile(out)
    names = z.namelist()
    print("epub entries:", len(names))
    for n in names[:60]:
        print("  ", n)
    opf = [n for n in names if n.lower().endswith(".opf")]
    if opf:
        print("OPF:", opf[0])
        txt = z.read(opf[0]).decode("utf-8", "replace")
        print(txt[:3000])
else:
    h = open(out, encoding="utf-8", errors="replace").read()
    print("html len:", len(h))
    print(re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", h))[:1500])
# keep extracted dir for further inspection
open(r"D:\deepseek\legado-kindle\book-site\.tools\azw3_extract_dir.txt", "w", encoding="utf-8").write(d)
