# -*- coding: utf-8 -*-
import urllib.request, urllib.parse, json
BASE = "http://10.0.0.147:1122"
SRC = "http://40.233.123.183:18080"
def req(path, method="GET", data=None, headers=None, timeout=120):
    r = urllib.request.Request(BASE + path, data=data, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(r, timeout=timeout) as resp:
            return resp.status, resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")

def explore(url_rule, page):
    code, body = req("/exploreBooks?source=" + urllib.parse.quote(SRC, safe="") + "&url=" + urllib.parse.quote(url_rule, safe="") + "&page=%d" % page)
    try:
        d = json.loads(body); arr = d.get("data") or []
        return code, d.get("isSuccess"), len(arr), [b.get("name") for b in arr[:4]], d.get("errorMsg")
    except Exception:
        return code, None, 0, [], body[:150]

for page in (1, 2, 3):
    print("全部 page", page, explore("/category/全部?page={{page}}", page))
print("经史子集 page 1:", explore("/category/经史子集?page={{page}}", 1))

for key in ("史记", "资治通鉴", "红楼梦"):
    data = urllib.parse.urlencode({"url": SRC, "key": key}).encode()
    code, body = req("/booksource/test", method="POST", data=data, headers={"Content-Type": "application/x-www-form-urlencoded"})
    d = json.loads(body)
    books = (d.get("data") or {}).get("books") or []
    print("search", key, "->", [(b.get("name"), b.get("author"), b.get("latest")) for b in books[:2]], "cost", (d.get("data") or {}).get("cost"))

book_url = SRC + "/book/28"
code, body = req("/bookshelf/addByUrl?url=" + urllib.parse.quote(book_url, safe=""))
print("addByUrl 史记:", code, body[:300])
code, body = req("/getChapterList?url=" + urllib.parse.quote(book_url, safe=""))
try:
    d = json.loads(body); chs = d.get("data") or []
    print("getChapterList:", code, len(chs), [c.get("title") for c in chs[:3]], "...", chs[-1].get("title") if chs else None)
except Exception:
    print("getChapterList:", code, body[:300])
code, body = req("/getBookContent?url=" + urllib.parse.quote(book_url, safe="") + "&index=1")
try:
    d = json.loads(body); txt = d.get("data") or ""
    print("getBookContent idx1:", code, "len", len(txt), "| head:", txt[:80].replace("\n", " "))
except Exception:
    print("getBookContent:", code, body[:300])
code, body = req("/bookshelf/delete", method="POST", data=json.dumps([book_url]).encode(), headers={"Content-Type": "application/json"})
print("cleanup delete:", code, body[:200])
