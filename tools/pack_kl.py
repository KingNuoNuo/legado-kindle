
# -*- coding: utf-8 -*-
import os, tarfile, time
src = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1"
out = r"D:/deepseek/legado-kindle/dist/kindle-legado-0.7.1-install.tar.gz"
roots = ["kindle-legado", "fonts", "extensions", "documents"]
def skip(rel):
    parts = rel.replace("\\", "/").split("/")
    if any(p == "__MACOSX" for p in parts): return True
    if parts[-1] == ".DS_Store": return True
    if parts[-1].lower().endswith(".md"): return True
    return False
def add(tf, path, arc):
    st = os.stat(path)
    ti = tarfile.TarInfo(arc)
    ti.mtime = int(st.st_mtime)
    if os.path.isdir(path):
        ti.type = tarfile.DIRTYPE; ti.mode = 0o755; ti.size = 0
        tf.addfile(ti)
        for name in sorted(os.listdir(path)):
            sub = os.path.join(path, name)
            subarc = arc + "/" + name
            if skip(subarc): continue
            add(tf, sub, subarc)
    else:
        mode = 0o644
        low = arc.lower()
        if low.endswith(".sh") or "/bin/" in low: mode = 0o755
        if arc.startswith("kindle-legado/bin/"): mode = 0o755
        if arc.startswith("documents/") and low.endswith(".sh"): mode = 0o755
        ti.type = tarfile.REGTYPE; ti.mode = mode; ti.size = st.st_size
        with open(path, "rb") as f:
            tf.addfile(ti, f)
with tarfile.open(out, "w:gz", compresslevel=6) as tf:
    for r in roots:
        add(tf, os.path.join(src, r), r)
print("written", out, round(os.path.getsize(out)/1024/1024, 1), "MB")
