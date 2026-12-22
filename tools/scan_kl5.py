
import re
p = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/kindle-legado/bin/kindlehf/kindle-worker"
d = open(p, "rb").read()
for m in re.finditer("作者".encode("utf-8"), d):
    seg = d[max(0,m.start()-200): m.end()+200].decode("utf-8","replace").replace("\n","\\n")
    print("====", m.start(), seg[:420])
print("---- core.xml / docProps / pdf / Info ----")
for kw in [b"core.xml", b"docProps", b"dc:title", b"Title", b"Author", b"pdf-outline", b"Info", b"metadata", b"kindle_txt_import", b"kindle_document_import", b"book_name", b"book_author", b"\"author\"", b"author\":", b"title\":"]:
    cnt = d.count(kw)
    idx = d.find(kw)
    seg = d[max(0,idx-140): idx+200].decode("utf-8","replace").replace("\n","\\n") if idx>=0 else ""
    print(f"-- {kw!r} count={cnt}: {seg[:360]}")
