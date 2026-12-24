import subprocess, sys, os, json, shutil
base = r"D:\deepseek\legado-kindle\book-site"
py = os.path.join(base, ".venv", "Scripts", "python.exe")
imp = os.path.join(base, "importer", "import_book.py")
samples = ["23962.epub", "23839.kindle", "sample-azw3.azw3", "7337.txt", "1661.kindle", "345.kindle", "2701.txt"]
for s in samples:
    out = os.path.join(base, ".tools", "imp_test", s)
    if os.path.exists(out): shutil.rmtree(out)
    r = subprocess.run([py, imp, os.path.join(base, "seed", "raw", s), out], capture_output=True, text=True, encoding="utf-8", errors="replace")
    print("==", s, "rc", r.returncode, r.stdout.strip()[:300], r.stderr.strip()[-300:] if r.returncode else "")
    if r.returncode == 0:
        ch = json.load(open(os.path.join(out, "chapters.json"), encoding="utf-8"))
        print("  chapters:", len(ch), "titles:", [c["title"][:18] for c in ch[:6]])
