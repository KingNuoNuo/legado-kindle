# -*- coding: utf-8 -*-
import os, zipfile, xml.etree.ElementTree as ET, re, html
d = open(r"D:\deepseek\legado-kindle\book-site\.tools\azw3_extract_dir.txt", encoding="utf-8").read().strip()
epub = os.path.join(d, "mobi8", "中国经典古典名著套装（共20册）.epub")
z = zipfile.ZipFile(epub)
nav = z.read("OEBPS/Text/nav.xhtml").decode("utf-8", "replace")
root = ET.fromstring(nav)
ns = {"x": "http://www.w3.org/1999/xhtml"}
toc = [n for n in root.findall(".//x:nav", ns) if n.attrib.get("{http://www.idpf.org/2007/ops}type") == "toc"][0]
top = toc.find("x:ol", ns).findall("x:li", ns)
def show(li, depth=0, maxdepth=3, limit=[0]):
    for child in li.findall("x:li", ns) if depth == 0 else []:
        pass
    a = li.find("x:a", ns)
    t = "".join(a.itertext()).strip() if a is not None else ""
    href = a.attrib.get("href", "") if a is not None else ""
    if limit[0] < 60:
        print("  " * depth + "- " + t[:60] + " [" + href + "]")
        limit[0] += 1
    sub = li.find("x:ol", ns)
    if sub is not None and depth < maxdepth:
        for c in sub.findall("x:li", ns):
            show(c, depth + 1, maxdepth, limit)
# show 史记 first volume and first part of 资治通鉴
for li in top[1:3]:
    limit = [0]
    show(li, 0, 4, limit)
    print("...")
# depth stats for 史记 volumes
def count_leaves(li):
    sub = li.find("x:ol", ns)
    if sub is None or len(sub.findall("x:li", ns)) == 0:
        return 1
    return sum(count_leaves(c) for c in sub.findall("x:li", ns))
for li in top:
    a = li.find("x:a", ns)
    print("TOP:", "".join(a.itertext()).strip()[:36], "leaves:", count_leaves(li))
