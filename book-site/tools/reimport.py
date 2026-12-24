import shutil, os, subprocess, sys
base = r"D:\deepseek\legado-kindle\book-site"
data = os.path.join(base, "data")
if os.path.exists(data):
    shutil.rmtree(data, ignore_errors=True)
print("data cleared")
r = subprocess.run([os.path.join(base, ".venv", "Scripts", "python.exe"), os.path.join(base, "tools", "seed_import.py")], capture_output=True, text=True, encoding="utf-8", errors="replace")
print(r.stdout[-900:])
print(r.stderr[-400:])
