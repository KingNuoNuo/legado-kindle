import re, glob, os
snap = r"C:\Users\svp\.minimax\v2\sessions\2026\12\17\19-23-57-970-session_bXZzX2UwODFjNzEzZTM3YTRjMTM5NzE0YjU4OGYwZDE5OWI4\snapshots"
files = sorted(glob.glob(os.path.join(snap, "g*.jsonl")), key=os.path.getmtime)
text = ""
for f in files:
    with open(f, "r", encoding="utf-8", errors="replace") as fh:
        text += fh.read()
seen = set()
for m in re.finditer(r"TARGET_PASS='([^']+)'", text):
    s = max(0, m.start()-250); e = min(len(text), m.end()+250)
    ctx = text[s:e]
    if "10.0.0.238" in ctx:
        masked = re.sub(r"TARGET_PASS='[^']+'", "TARGET_PASS='***'", ctx)
        masked = masked.replace("\n", " | ")
        key = masked[:80]
        if key in seen: continue
        seen.add(key)
        print("CTX:", masked[:360])
