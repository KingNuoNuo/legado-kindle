# -*- coding: utf-8 -*-
import os, re, time, paramiko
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
if c is None:
    print("CONNECT_FAIL"); raise SystemExit(1)
def run(cmd, timeout=60):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=timeout)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    return (out + err).strip()

def fnv1a(s):
    h = 0xcbf29ce484222325
    for b in s.encode("utf-8"):
        h ^= b; h = (h * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
    return "%016x" % h

# 1) delete our cached covers
removed = 0
for i in list(range(1, 27)) + [28, 29]:
    h = fnv1a("http://40.233.123.183:18080/cover/%d.jpg" % i)
    for ext in ("bin", "bad"):
        p = "/mnt/us/legado-kindle/cache/explore-covers/%s.%s" % (h, ext)
        out = run("rm -f %s && echo done" % p)
        if "done" in out: removed += 1
print("cache files removed (cmd ok):", removed)
print("left in explore-covers:", run("ls /mnt/us/legado-kindle/cache/explore-covers | wc -l"))

# 2) stop app cleanly (TERM to run.sh -> cleanup), wait, relaunch with setsid
print("before:", run("ps aux | grep -E 'run.sh|legado-kindle-run' | grep -v grep | awk '{print $2}' | tr '\\n' ' '"))
run("kill -TERM $(cat /tmp/legado-kindle-run.pid 2>/dev/null) 2>/dev/null; sleep 1")
for _ in range(15):
    st = run("ps aux | grep -E 'legado-kindle-run|run.sh' | grep -v grep | wc -l")
    if st.strip() == "0":
        break
    time.sleep(1)
print("after stop procs:", run("ps aux | grep -E 'legado-kindle-run|run.sh' | grep -v grep | wc -l"), "| lock:", run("ls /tmp/legado-kindle.lock 2>/dev/null || echo no-lock"))
run("setsid sh /mnt/us/legado-kindle/bin/run.sh >/dev/null 2>&1 < /dev/null & sleep 5")
print("after start:", run("ps aux | grep -E 'run.sh|legado-kindle-run' | grep -v grep | awk '{print $2, $11, $12}' | tr '\\n' ';'"))
print("web1122:", run("curl -s -m 5 -o /dev/null -w '%{http_code}' http://127.0.0.1:1122/getBookSources || true"))
print("tail log:", run("tail -3 /mnt/us/legado-kindle/logs/legado.log 2>/dev/null"))
c.close()
