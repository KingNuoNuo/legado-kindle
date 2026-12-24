import re
h = open(r"D:\deepseek\legado-kindle\book-site\.tools\azw3page.html", encoding="utf-8", errors="replace").read()
links = sorted(set(re.findall(r'(?:href|src)="([^"]+)"', h)))
for l in links:
    if ".azw3" in l or ".mobi" in l or "download" in l.lower():
        print(l)
