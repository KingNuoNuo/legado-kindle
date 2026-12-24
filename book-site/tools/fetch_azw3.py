import re, os, urllib.request
h = urllib.request.urlopen(urllib.request.Request("https://files-sample.com/sample/ebooks/azw3/", headers={"User-Agent":"Mozilla/5.0"}), timeout=30).read().decode("utf-8","replace")
links = sorted(set(re.findall(r'(?:href|src)="([^"]+)"', h)))
cand = [l for l in links if ".azw3" in l]
print(cand[:20])
if cand:
    u = cand[0]
    if u.startswith("/"): u = "https://files-sample.com" + u
    d = urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent":"Mozilla/5.0"}), timeout=60).read()
    print("downloaded", u, len(d), d[:16])
    open(r"D:\deepseek\legado-kindle\book-site\seed\raw\sample-azw3.azw3","wb").write(d)
