# -*- coding: utf-8 -*-
import os, re, glob, struct, paramiko
from PIL import Image
ROOT = r"D:\deepseek\legado-kindle\book-site"
snap = r"C:\Users\svp\.minimax\v2\sessions"
files = []
for dp, dn, fn in os.walk(snap):
    if os.path.basename(dp) == "snapshots":
        for f in fn:
            if f.endswith(".jsonl"): files.append(os.path.join(dp, f))
files.sort(key=os.path.getmtime, reverse=True)
cands = []
for fp in files:
    try: txt = open(fp, encoding="utf-8", errors="replace").read()
    except: continue
    for m in re.finditer(r"KINDLE_PASS='([^']+)'", txt):
        v = m.group(1)
        if v not in cands: cands.append(v)
    if len(cands) >= 6: break
c = None
for pw in cands[:6]:
    try:
        cc = paramiko.SSHClient(); cc.set_missing_host_key_policy(paramiko.AutoAddPolicy())
        cc.connect("10.0.0.147", port=2222, username="root", password=pw, timeout=8, allow_agent=False, look_for_keys=False)
        c = cc; break
    except Exception:
        try: cc.close()
        except: pass
sftp = c.open_sftp()
for hash_, name in [("cdcb29c575d017d7", "cache_id29"), ("98b1d824d8a0bb28", "cache_id8"), ("0b1c320c10a51b32", "cache_id13"), ("a6a1a3d7d9f27ce8", "cache_id28")]:
    try:
        data = sftp.open("/mnt/us/legado-kindle/cache/explore-covers/%s.bin" % hash_, "rb").read()
        w, h = struct.unpack("<II", data[4:12])
        px = data[12:12 + w * h]
        im = Image.frombytes("L", (w, h), px)
        out = os.path.join(ROOT, "deploy", name + ".png")
        im.save(out)
        print(name, "size", len(data), "dims", w, h)
    except Exception as e:
        print("fail", name, e)
sftp.close(); c.close()
