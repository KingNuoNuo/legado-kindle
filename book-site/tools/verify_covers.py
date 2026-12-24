# -*- coding: utf-8 -*-
import urllib.request, urllib.parse, json, http.cookiejar
BASE = "http://40.233.123.183:18080"
cj = http.cookiejar.CookieJar(); op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
def req(url, method="GET", data=None, headers=None, timeout=60):
    r = urllib.request.Request(url, data=data, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(r, timeout=timeout) as resp:
            return resp.status, resp.headers.get("Content-Type"), resp.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("Content-Type"), e.read()
# admin refresh API
st, ct, body = req(BASE + "/api/login", "POST", json.dumps({"username": "admin", "password": "oqisQYrC7R(i*kHL8lkd"}).encode(), {"Content-Type": "application/json"})
print("admin login:", st)
st, ct, body = req(BASE + "/api/admin/covers/refresh", "POST")
print("covers refresh:", st, body.decode()[:200])
# all covers
bad = []
for bid in list(range(1, 27)) + [28, 29]:
    st, ct, body = req(BASE + "/cover/%d.jpg" % bid)
    if st != 200 or not (ct or "").startswith("image/") or len(body) < 3000:
        bad.append((bid, st, ct, len(body)))
print("covers ok:", 28 - len(bad), "bad:", bad)
# kindle explore coverUrl + fetch cover through app
st, ct, body = req("http://10.0.0.147:1122/exploreBooks?source=" + urllib.parse.quote(BASE, safe="") + "&url=" + urllib.parse.quote("/category/经史子集?page={{page}}", safe="") + "&page=1")
d = json.loads(body); arr = d.get("data") or []
print("kindle explore 经史子集:", [(b.get("name"), b.get("coverUrl")) for b in arr[:6]])
cu = next((b.get("coverUrl") for b in arr if "资治通鉴" in b.get("name", "")), "")
if cu:
    st, ct, body = req("http://10.0.0.147:1122/image?url=" + urllib.parse.quote(cu, safe=""))
    print("kindle fetch cover:", st, ct, len(body))
