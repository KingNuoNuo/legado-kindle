
import re
p = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/kindle-legado/bin/kindlehf/framework-session"
d = open(p, "rb").read()
seen = []
for m in re.finditer(rb"[ -~]{6,}", d):
    s = m.group(0).decode("utf-8", "replace")
    if any(k in s.lower() for k in ["portable", "warm", "prepare", "reject", "incomplete", "usage", "framework-session", "state"]):
        if s not in seen:
            seen.append(s)
for s in seen[:60]:
    print(s[:170])
