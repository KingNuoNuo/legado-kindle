
import re
p = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/kindle-legado/bin/kindlehf/kindle-worker"
d = open(p, "rb").read()
for kw in [b"container.xml", b"META-INF", b"dc:", b"first-name", b"middle-name", b"last-name", b"book-title", b"title-info", b"core-properties", b"coreProperties", b"creator", b"pdf", b"lopdf", b"mobi", b"EXTH", b"full name", b"author"]:
    cnt = d.count(kw)
    print(f"{kw!r}: {cnt}")
    if cnt and cnt < 12:
        for m in list(re.finditer(re.escape(kw), d))[:4]:
            seg = d[max(0,m.start()-90): m.end()+110].decode("utf-8","replace").replace("\n","\\n")
            print("    ", seg[:220])
