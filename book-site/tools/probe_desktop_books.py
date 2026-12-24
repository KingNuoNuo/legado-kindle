# -*- coding: utf-8 -*-
import os, zipfile, re
d = open(r"D:\deepseek\legado-kindle\book-site\.tools\azw3_extract_dir.txt", encoding="utf-8").read().strip()
epub = os.path.join(d, "mobi8", "中国经典古典名著套装（共20册）.epub")
z = zipfile.ZipFile(epub)
names = z.namelist()
hits_hong = []; hits_zhen = []; hits_shi = []; hits_zi = []
for n in names:
    if n.startswith("OEBPS/Text/") and n.endswith(".xhtml"):
        raw = z.read(n).decode("utf-8", "replace")
        if "红楼梦" in raw: hits_hong.append(n)
        if "甄士隐" in raw: hits_zhen.append(n)
        if "史记" in raw: hits_shi.append(n)
        if "资治通鉴" in raw: hits_zi.append(n)
print("files containing 红楼梦:", len(hits_hong), hits_hong[:5])
print("files containing 甄士隐:", len(hits_zhen), hits_zhen[:5])
print("files containing 史记:", len(hits_shi), "资治通鉴:", len(hits_zi))
# check opf spine count
opf = z.read("OEBPS/content.opf").decode("utf-8", "replace")
print("spine itemrefs:", len(re.findall(r"<itemref", opf)), "| manifest items:", len(re.findall(r"<item ", opf)))
# find last mention of 红楼梦 in nav or text (context)
for n in hits_hong[:3]:
    raw = z.read(n).decode("utf-8", "replace")
    i = raw.find("红楼梦")
    print(n, "->", re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", raw[max(0,i-120):i+200]))[:260])
