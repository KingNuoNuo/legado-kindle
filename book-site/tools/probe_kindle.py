import os, re, mobi, shutil
base = r"D:\deepseek\legado-kindle\book-site"
d, out = mobi.extract(os.path.join(base,"seed","raw","23839.kindle"))
toc = open(os.path.join(d,"mobi7","toc.ncx"), encoding="utf-8", errors="replace").read()
print("NCX:", toc[:1500])
h = open(out, encoding="utf-8", errors="replace").read()
body = h[h.find("<body"):]
parts = re.split(r"<mbp:pagebreak[^>]*/?>", body)
print("pagebreak parts:", len(parts), [len(p) for p in parts])
for i,p in enumerate(parts):
    txt = re.sub(r"<[^>]+>","",p)
    print(i, repr(txt[:120]))
print("anchors sample:", re.findall(r'<a[^>]+name="[^"]+"[^>]*>', body)[:10])
# look for chapter-ish short paragraphs
ps = re.findall(r"<p[^>]*>(.*?)</p>", body, re.S)
short = [re.sub(r"<[^>]+>","",p)[:40] for p in ps if 2 < len(re.sub(r"<[^>]+>","",p)) < 12]
print("short paras:", short[:60])
shutil.rmtree(d, ignore_errors=True)
