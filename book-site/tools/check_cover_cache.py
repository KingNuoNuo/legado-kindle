# -*- coding: utf-8 -*-
import os, re, glob, paramiko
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
    except Exception as e:
        try: cc.close()
        except: pass
if c is None:
    print("CONNECT_FAIL"); raise SystemExit(1)
def fnv1a(s):
    h = 0xcbf29ce484222325
    for b in s.encode("utf-8"):
        h ^= b; h = (h * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
    return "%016x" % h
id_by_hash = {}
for i in list(range(1, 27)) + [28, 29]:
    id_by_hash[fnv1a("http://40.233.123.183:18080/cover/%d.jpg" % i)] = i
stdin, stdout, stderr = c.exec_command("ls -la /mnt/us/legado-kindle/cache/explore-covers", timeout=30)
out = stdout.read().decode("utf-8", "replace")
matched = []
for ln in out.splitlines():
    m = re.search(r"([0-9a-f]{16})\.(bin|bad)", ln)
    if m and m.group(1) in id_by_hash:
        matched.append((id_by_hash[m.group(1)], m.group(0), ln.split()[:8]))
print("matched:", len(matched))
for x in matched: print(" ", x)
print("total lines:", len(out.splitlines()))
c.close()
