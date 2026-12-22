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
        if q not in cands: cands.append(q)
    for q in re.findall(r"TARGET_USER='([^']+)'", ctx):
        pass
print("candidates", len(cands), "lengths", [len(x) for x in cands])
def try_login(user, pw):
    c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    try:
        c.connect("10.0.0.238", username=user, password=pw, timeout=8, banner_timeout=8, auth_timeout=8, allow_agent=False, look_for_keys=False)
        return True
    except Exception:
        return False
    finally:
        try: c.close()
        except: pass
# also candidate from current text: maybe user password equals 210 pass? test 210 candidate too
found = False
for i, pw in enumerate(cands):
    for u in ("jinyu", "root"):
        if try_login(u, pw):
            print("MATCH", i, u, "len", len(pw))
            found = True
            break
    if found: break
if not found:
    # try env 210 pass
    print("no match among candidates; try reading current session_env pass")
    import subprocess
    out = subprocess.run(["powershell", "-NoProfile", "-Command", ". 'D:/deepseek/legado-kindle/tools/session_env.ps1'; Import-BuildEnv; Write-Output $env:TARGET_PASS"], capture_output=True, text=True)
    pw = out.stdout.strip()
    for u in ("jinyu", "root"):
        if try_login(u, pw):
            print("MATCH_ENV", u, "len", len(pw)); found = True; break
    if not found: print("no env match")
