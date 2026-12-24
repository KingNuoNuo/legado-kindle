# -*- coding: utf-8 -*-
import urllib.request, urllib.parse, re
BASE = "http://40.233.123.183:18080"
def get(p):
    with urllib.request.urlopen(BASE + p, timeout=20) as r:
        return r.status, r.read().decode("utf-8", "replace")
for p in ["/book/28", "/book/29", "/read/28/1", "/read/29/1", "/cover/28.svg", "/category/" + urllib.parse.quote("经史子集"), "/search?q=" + urllib.parse.quote("史记"), "/search?q=" + urllib.parse.quote("资治通鉴")]:
    code, body = get(p)
    if p.startswith("/book/28") or p.startswith("/book/29"):
        titles = re.findall(r'<span class="chapter-name">(.*?)</span>', body)
        print(code, p, "chapters:", len(titles), "first:", titles[:2], "last:", titles[-1:])
    elif p.startswith("/read/"):
        m = re.search(r'<div id="content" class="chapter-content">(.*?)</div>\s*<div class="reader-end">', body, re.S)
        print(code, p, "content len:", len(m.group(1)) if m else 0, "| text:", re.sub(r"<[^>]+>", "", m.group(1))[:60].strip() if m else "")
    else:
        print(code, p, "len:", len(body), "| book-item:", body.count('class="book-item"'))
