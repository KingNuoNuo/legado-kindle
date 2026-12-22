
import re
p = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/kindle-legado/bin/kindlehf/kindle-worker"
d = open(p, "rb").read()
for kw in [b"dc:title", b"dc:creator", b"<dc:description>"]:
    for m in re.finditer(re.escape(kw), d):
        s = max(0, m.start()-260); e = min(len(d), m.end()+320)
        seg = d[s:e].decode("utf-8", "replace").replace("\n", "\\n")
        print("====", kw, m.start())
        print(seg)
        break
# find metadata-ish strings: "author", "creator", "opf", "book-title"
asc = re.findall(rb"[ -~]{5,}", d)
for kw in [b"content.opf", b"opf", b"book-title", b"title-info", b"creator", b"author", b"EXTH", b"Updated title", b"kindle-mobi", b"mobitool", b"pdf", b"calibre:"]:
    hits=[h.decode('utf-8','replace') for h in asc if kw in h]
    uniq=[]
    for h in hits:
        if h not in uniq: uniq.append(h)
    print("--", kw, len(uniq), [u[:110] for u in uniq[:5]])
