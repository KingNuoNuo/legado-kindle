import os, sys, urllib.request, zipfile, hashlib
base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
tools_dir = os.path.join(base, ".tools")
os.makedirs(tools_dir, exist_ok=True)
url = "https://go.dev/dl/go1.27.5.windows-amd64.zip"
archive = os.path.join(tools_dir, "go-toolchain.zip")
if not os.path.exists(archive) or os.path.getsize(archive) < 70000000:
    print("downloading", url, flush=True)
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(req, timeout=120) as r, open(archive, "wb") as f:
        while True:
            chunk = r.read(1 << 20)
            if not chunk: break
            f.write(chunk)
print("size", os.path.getsize(archive))
print("sha256", hashlib.sha256(open(archive, "rb").read()).hexdigest())
go_dir = os.path.join(tools_dir, "go")
if not os.path.exists(go_dir):
    with zipfile.ZipFile(archive) as z:
        z.extractall(tools_dir)
print("go dir exists:", os.path.exists(go_dir), os.listdir(go_dir)[:5] if os.path.exists(go_dir) else None)
