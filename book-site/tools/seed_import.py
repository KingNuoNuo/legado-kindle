# -*- coding: utf-8 -*-
import os, json, subprocess, sys, time
base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
bookd = os.path.join(base, "bookd.exe")
data = os.path.join(base, "data")
importer = os.path.join(base, "importer", "import_book.py")
pybin = os.path.join(base, ".venv", "Scripts", "python.exe")
manifest = json.load(open(os.path.join(base, "seed", "manifest.json"), encoding="utf-8"))
raw = os.path.join(base, "seed", "raw")
ok = fail = 0
for m in manifest:
    if "error" in m: continue
    f = os.path.join(raw, m["file"])
    args = [bookd, "-data", data, "-importer", importer, "-pybin", pybin, "-import", f,
            "-title", m["title"], "-author", m["author"], "-category", m["category"], "-lang", m["lang"],
            "-description", m["desc"], "-source", "Project Gutenberg",
            "-source-url", "https://www.gutenberg.org/ebooks/%d" % m["gid"],
            "-license", "公共领域（Project Gutenberg）"]
    r = subprocess.run(args, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if r.returncode == 0:
        ok += 1
        print("OK", m["gid"], m["title"], r.stdout.strip(), flush=True)
    else:
        fail += 1
        print("FAIL", m["gid"], m["title"], (r.stdout + r.stderr).strip()[-300:], flush=True)
# AZW3 sample
f = os.path.join(raw, "sample-azw3.azw3")
if os.path.exists(f):
    args = [bookd, "-data", data, "-importer", importer, "-pybin", pybin, "-import", f,
            "-title", "Illustrated Sample (AZW3)", "-author", "Files Sample", "-category", "其他", "-lang", "en",
            "-description", "用于验证 AZW3（KF8）解包导入的 CC0 示例书，含 8 章与插图。",
            "-source", "files-sample.com (CC0)", "-source-url", "https://files-sample.com/sample/ebooks/azw3/", "-license", "CC0 公共领域"]
    r = subprocess.run(args, capture_output=True, text=True, encoding="utf-8", errors="replace")
    print("AZW3", r.returncode, (r.stdout + r.stderr).strip()[-200:], flush=True)
print("done ok=%d fail=%d" % (ok, fail))
