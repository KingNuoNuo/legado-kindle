
import re, os
base = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/kindle-legado/bin/kindlehf"
for fn in ["kindle-worker", "kindle-legado"]:
    p = os.path.join(base, fn)
    d = open(p, "rb").read()
    print("#####", fn)
    for kw in ["作者未标注", "佚名", "未知作者", "作者：", "作者:", "《", "著", "by ", " - ", "unknown_author", "unknown author", "Unknown"]:
        b = kw.encode("utf-8")
        cnt = d.count(b)
        if cnt:
            idx = d.find(b)
            seg = d[max(0,idx-160): idx+220].decode("utf-8","replace").replace("\n","\\n")
            print(f"-- {kw!r} count={cnt}: ...{seg}...")
