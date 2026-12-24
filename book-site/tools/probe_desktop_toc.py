# -*- coding: utf-8 -*-
import os, re, zipfile, xml.etree.ElementTree as ET
d = open(r"D:\deepseek\legado-kindle\book-site\.tools\azw3_extract_dir.txt", encoding="utf-8").read().strip()
epub = os.path.join(d, "mobi8", "中国经典古典名著套装（共20册）.epub")
z = zipfile.ZipFile(epub)
names = z.namelist()
nav = z.read("OEBPS/Text/nav.xhtml").decode("utf-8", "replace")
print("nav len:", len(nav))
# parse nested nav
root = ET.fromstring(nav)
ns = {"x": "http://www.w3.org/1999/xhtml", "epub": "http://www.idpf.org/2007/ops"}
def walk(ol, depth=0):
    for li in ol.findall("x:li", ns):
        a = li.find("x:a", ns)
        if a is not None:
            t = "".join(a.itertext()).strip()
            href = a.attrib.get("href", "")
            print("  " * depth + "- " + t[:70] + "  [" + href + "]")
        sub = li.find("x:ol", ns)
        if sub is not None and depth < 1:
            walk(sub, depth + 1)
navs = root.findall(".//x:nav", ns)
for n in navs:
    print("NAV type:", n.attrib.get("{http://www.idpf.org/2007/ops}type"))
    ol = n.find("x:ol", ns)
    if ol is not None:
        walk(ol)
# NCX top level
ncx = z.read("OEBPS/toc.ncx").decode("utf-8", "replace")
r2 = ET.fromstring(ncx)
ns2 = {"n": "http://www.daisy.org/z3986/2005/ncx/"}
print("--- NCX top-level ---")
for np in r2.findall(".//n:navMap/n:navPoint", ns2):
    lab = np.find("n:navLabel/n:text", ns2)
    src = np.find("n:content", ns2)
    print("-", (lab.text or "").strip()[:70], "[" + src.attrib.get("src", "") + "]", "children:", len(np.findall("n:navPoint", ns2)))
