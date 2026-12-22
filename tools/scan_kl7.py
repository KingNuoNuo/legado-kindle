
import re
p = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/kindle-legado/bin/kindlehf/kindle-legado"
d = open(p, "rb").read()
for kw in ["作者未标注", "book_name", "book_author", "result.author", "add_book"]:
    i = d.find(kw.encode("utf-8"))
    print("====", kw, i)
    if i >= 0:
        seg = d[max(0,i-500): i+500].decode("utf-8","replace").replace("\n","\\n")
        print(seg[:1000])
