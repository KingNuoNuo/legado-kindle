# -*- coding: utf-8 -*-
import urllib.request, urllib.parse, json, re
base = "http://127.0.0.1:18080"
def get(path, timeout=30):
    req = urllib.request.Request(base + path, headers={"User-Agent": "test"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except Exception as e:
        return getattr(e, "code", 0), str(e)

for p in ["/", "/category/古典文学", "/category/全部", "/search?q=" + urllib.parse.quote("红楼梦"), "/search?q=" + urllib.parse.quote("子曰"), "/search?q=sherlock", "/book/1", "/read/1/0", "/cover/1.svg", "/cover/1.jpg", "/source", "/source.json", "/about", "/shelf", "/login", "/admin", "/download/1.txt", "/download/1.epub", "/download/1.html", "/nope"]:
    code, body = get(p)
    print(code, len(body), p, "|", re.sub(r"\s+", " ", body[:80]) if isinstance(body, str) else "")
