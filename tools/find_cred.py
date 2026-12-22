import re, glob, os, sys, json
import paramiko

snap = r"C:\Users\svp\.minimax\v2\sessions\2026\12\17\19-23-57-970-session_bXZzX2UwODFjNzEzZTM3YTRjMTM5NzE0YjU4OGYwZDE5OWI4\snapshots"
files = sorted(glob.glob(os.path.join(snap, "g*.jsonl")), key=os.path.getmtime)
text = ""
for f in files:
    with open(f, "r", encoding="utf-8", errors="replace") as fh:
        text += fh.read()
# collect occurrences with position
cands = []
for m in re.finditer(r"TARGET_PASS='([^']+)'", text):
    cands.append((m.start(), m.group(1)))
cands.sort(key=lambda x: -x[0])
seen = []
for pos, val in cands:
    if val not in [v for _, v in seen]:
        seen.append((pos, val))
print("unique candidates:", len(seen), "lengths:", [len(v) for _, v in seen])
for idx, (pos, val) in enumerate(seen):
    c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    try:
        c.connect("10.0.0.210", username="jinyu", password=val, timeout=8, banner_timeout=8, auth_timeout=8)
        print("MATCH_INDEX", idx, "len", len(val))
        c.close()
        break
    except Exception as e:
        print("cand", idx, "len", len(val), "fail", type(e).__name__)
    finally:
        try: c.close()
        except: pass
