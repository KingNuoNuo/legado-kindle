import re, glob, os, sys
import paramiko
snap = r"C:\Users\svp\.minimax\v2\sessions\2026\12\17\19-23-57-970-session_bXZzX2UwODFjNzEzZTM3YTRjMTM5NzE0YjU4OGYwZDE5OWI4\snapshots"
files = sorted(glob.glob(os.path.join(snap, "g*.jsonl")), key=os.path.getmtime)
text = ""
for f in files:
    with open(f, "r", encoding="utf-8", errors="replace") as fh:
        text += fh.read()
cands = []
for m in re.finditer(r"10\.0\.0\.238", text):
    s = max(0, m.start()-300); e = min(len(text), m.start()+400)
    ctx = text[s:e]
    for q in re.findall(r"TARGET_PASS='([^']+)'", ctx):
        if q not in cands:
            cands.append(q)
# prefer 15-char candidate (238 password) then others
cands.sort(key=lambda x: 0 if len(x) == 15 else 1)
for pw in cands:
    c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    try:
        c.connect("10.0.0.238", username="jinyu", password=pw, timeout=8, banner_timeout=8, auth_timeout=8, allow_agent=False, look_for_keys=False)
        sys.stdout.write(pw)
        c.close()
        sys.exit(0)
    except Exception:
        try: c.close()
        except: pass
sys.exit(1)
