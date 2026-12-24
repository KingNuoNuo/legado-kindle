# -*- coding: utf-8 -*-
import zipfile, re, os
z = zipfile.ZipFile(r"D:\deepseek\legado-kindle\book-site\seed\raw\24264.epub")
names = sorted([n for n in z.namelist() if n.endswith(".txt.xhtml")])
full = ""
for n in names:
    if "-0-" in n:
        full += z.read(n).decode("utf-8", "replace")
for kw in ["第三回", "第二回", "第五回"]:
    i = full.find(kw)
    print(kw, "->", repr(full[i-120:i+260].replace("\n", " ")) if i >= 0 else "not found")
# how many <p> lines start with 第...回
ps = re.findall(r"<p[^>]*>(.*?)</p>", full, re.S)
heads = [re.sub(r"<[^>]+>", "", p).strip() for p in ps if re.match(r"^\s*第[零一二三四五六七八九十百千0-9]{1,6}回", re.sub(r"<[^>]+>", "", p).strip())]
print("p-based headings:", len(heads), heads[:5], heads[-2:])
lens = [len(h) for h in heads]
print("lens max:", max(lens) if lens else 0, sorted(lens)[-5:])
