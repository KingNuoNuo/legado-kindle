
import re
p = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/kindle-legado/bin/kindlehf/kindle-worker"
d = open(p, "rb").read()
paths = sorted(set(m.group(0).decode() for m in re.finditer(rb"crates/[A-Za-z0-9_/\-\.]+\.rs", d)))
print("crate paths:", len(paths))
for x in paths:
    print("  ", x)
