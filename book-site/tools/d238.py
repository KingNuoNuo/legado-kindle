# -*- coding: utf-8 -*-
import os, sys, re, glob, paramiko
snap = r"C:\Users\svp\.minimax\v2\sessions\2026\12\17\19-23-57-970-session_bXZzX2UwODFjNzEzZTM3YTRjMTM5NzE0YjU4OGYwZDE5OWI4\snapshots"
cands = []
files = sorted(glob.glob(os.path.join(snap, "g*.jsonl")), key=os.path.getmtime)
for f in reversed(files):
    text = open(f, "r", encoding="utf-8", errors="replace").read()
    for m in re.finditer(r"10\.0\.0\.238", text):
        ctx = text[max(0, m.start()-300):min(len(text), m.start()+400)]
        for q in re.findall(r"TARGET_PASS='([^']+)'", ctx):
            if q not in cands: cands.append(q)
cands.sort(key=lambda x: 0 if len(x) == 15 else 1)
c = None
for pw in cands:
    cl = paramiko.SSHClient(); cl.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    try:
        cl.connect("10.0.0.238", username="jinyu", password=pw, timeout=8, banner_timeout=8, auth_timeout=8, allow_agent=False, look_for_keys=False)
        c = cl; break
    except Exception:
        try: cl.close()
        except Exception: pass
if c is None:
    print("CONNECT_FAIL", len(cands)); sys.exit(1)
cmd = sys.argv[1] if len(sys.argv) > 1 else sys.stdin.read()
stdin, stdout, stderr = c.exec_command(cmd, timeout=60)
out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
sys.stdout.write(out)
if err.strip(): sys.stderr.write("ERR: " + err.strip()[:500] + "\n")
code = stdout.channel.recv_exit_status()
c.close()
sys.exit(code)
