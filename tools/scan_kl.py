
import re, os
base = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/kindle-legado/bin/kindlehf"
files = ["kindle-worker", "kindle-pages", "kindle-mobi", "kindle-legado", "device-info"]
kws = ["dc:title","dc:creator","creator","author","作者未标注","作者", "书名", "title", "metadata", "opf", "filename", "file_name", "stem", "calibre", "unknown"]
for fn in files:
    p = os.path.join(base, fn)
    d = open(p, "rb").read()
    print("#####", fn, len(d))
    txt = d.decode("utf-8", "ignore")
    # collect UTF-8 strings containing CJK + ascii
    zh = re.findall(r"[\u4e00-\u9fff\u3000-\u303f\uff00-\uffefA-Za-z0-9_\-：:（）()《》【】\s/\.]{2,120}", txt)
    for kw in ["作者", "书名"]:
        hits=[]; 
        for s in zh:
            s2=s.strip()
            if kw in s2 and s2 not in hits: hits.append(s2)
        print("  CJK", kw, len(hits), hits[:12])
    asc = re.findall(rb"[ -~]{4,}", d)
    for kw in ["dc:title","dc:creator","creator","author","metadata","file_stem","file_stem","calibre","title"]:
        hits=[h.decode('utf-8','replace') for h in asc if kw.encode() in h]
        uniq=[]
        for h in hits:
            if h not in uniq: uniq.append(h)
        print("  ASC", kw, len(uniq), [u[:100] for u in uniq[:6]])
