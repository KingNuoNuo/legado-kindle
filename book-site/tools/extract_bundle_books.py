# -*- coding: utf-8 -*-
import os, sys, json, re, zipfile, html as htmlmod
import xml.etree.ElementTree as ET
sys.path.insert(0, r"D:\deepseek\legado-kindle\book-site\importer")
import import_book as ib

ROOT = r"D:\deepseek\legado-kindle\book-site"
d = open(os.path.join(ROOT, ".tools", "azw3_extract_dir.txt"), encoding="utf-8").read().strip()
epub = os.path.join(d, "mobi8", "中国经典古典名著套装（共20册）.epub")
z = zipfile.ZipFile(epub)
names = set(z.namelist())
nav = z.read("OEBPS/Text/nav.xhtml").decode("utf-8", "replace")
root = ET.fromstring(nav)
ns = {"x": "http://www.w3.org/1999/xhtml"}
toc = [n for n in root.findall(".//x:nav", ns) if n.attrib.get("{http://www.idpf.org/2007/ops}type") == "toc"][0]
top = toc.find("x:ol", ns).findall("x:li", ns)

def leaves(li):
    sub = li.find("x:ol", ns)
    if sub is None or len(sub.findall("x:li", ns)) == 0:
        a = li.find("x:a", ns)
        if a is None:
            return []
        return [("".join(a.itertext()).strip(), a.attrib.get("href", ""))]
    out = []
    for c in sub.findall("x:li", ns):
        out.extend(leaves(c))
    return out

def build(prefix, meta):
    chs = []
    seen = set()
    for li in top:
        a = li.find("x:a", ns)
        t = "".join(a.itertext()).strip() if a is not None else ""
        if not t.startswith(prefix):
            continue
        for title, href in leaves(li):
            base = href.split("#")[0]
            path = "OEBPS/Text/" + base
            if path not in names or base in seen:
                continue
            seen.add(base)
            raw = z.read(path).decode("utf-8", "replace")
            body = ib.extract_body(raw)
            content = ib.sanitize_html(body)
            content = re.sub(r"<p>\s*</p>", "", content)
            txt_len = len(re.sub(r"\s+", "", ib.html_to_text(content)))
            if txt_len < 15:
                continue
            title = title or ("第%d章" % (len(chs) + 1))
            chs.append({"title": title[:80], "html": content, "chars": txt_len})
    words = sum(c["chars"] for c in chs)
    meta["word_count"] = words
    meta["chapter_count"] = len(chs)
    print(prefix, "chapters:", len(chs), "words:", words, "first:", [c["title"] for c in chs[:3]], "last:", chs[-1]["title"] if chs else None)
    return {"meta": meta, "chapters": chs}

books = []
books.append(build("史记", {
    "title": "史记（精注全译）", "author": "司马迁", "category": "经史子集", "lang": "zh",
    "description": "中国第一部纪传体通史，记载上起黄帝、下至汉武帝太初年间三千余年历史，含本纪、表、书、世家、列传。精注全译无障碍阅读版，全六册。",
    "source": "本地 AZW3 套装导入", "source_url": "", "license": "公共领域",
}))
books.append(build("资治通鉴", {
    "title": "资治通鉴（汇评精注）", "author": "司马光", "category": "经史子集", "lang": "zh",
    "description": "北宋司马光主编的编年体通史巨著，上起周威烈王二十三年、下迄五代后周世宗显德六年，共二百九十四卷。汇评精注版，全六册。",
    "source": "本地 AZW3 套装导入", "source_url": "", "license": "公共领域",
}))
out = os.path.join(ROOT, "deploy", "new_books.json")
json.dump(books, open(out, "w", encoding="utf-8"), ensure_ascii=False)
print("written", out, os.path.getsize(out))
