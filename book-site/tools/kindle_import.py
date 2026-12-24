# -*- coding: utf-8 -*-
import urllib.request, urllib.parse, json
BASE = "http://10.0.0.147:1122"
SRC_URL = "http://40.233.123.183:18080"
def req(path, method="GET", data=None, headers=None, timeout=120):
    r = urllib.request.Request(BASE + path, data=data, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(r, timeout=timeout) as resp:
            return resp.status, resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")

code, body = req("/importBookSourcesFromUrl?url=" + urllib.parse.quote(SRC_URL + "/source.json", safe=""), method="POST")
print("import:", code, body[:300])
code, body = req("/getBookSources")
d = json.loads(body)
srcs = d.get("data", [])
print("sources:", [(s.get("bookSourceName"), s.get("bookSourceUrl")) for s in srcs])
mine = [s for s in srcs if s.get("bookSourceUrl") == SRC_URL]
print("mine found:", bool(mine))
if mine:
    print("exploreUrl:", mine[0].get("exploreUrl", "")[:260])

code, body = req("/exploreList?url=" + urllib.parse.quote(SRC_URL, safe=""))
print("exploreList:", code, body[:420])

u = "/category/古典文学?page={{page}}"
for page in (1, 2):
    code, body = req("/exploreBooks?source=" + urllib.parse.quote(SRC_URL, safe="") + "&url=" + urllib.parse.quote(u, safe="") + "&page=%d" % page)
    print("exploreBooks page", page, code, body[:420])

data = urllib.parse.urlencode({"url": SRC_URL, "key": "西游记"}).encode()
code, body = req("/booksource/test", method="POST", data=data, headers={"Content-Type": "application/x-www-form-urlencoded"})
print("booksource/test:", code, body[:500])

code, body = req("/bookshelf/search?key=" + urllib.parse.quote("史记"))
print("bookshelf/search 史记:", code, body[:600])
