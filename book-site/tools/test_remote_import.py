# -*- coding: utf-8 -*-
import urllib.request, json, os, uuid, http.cookiejar, sys
BASE = "http://40.233.123.183:18080"
ROOT = r"D:\deepseek\legado-kindle\book-site"
cj = http.cookiejar.CookieJar()
op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
def call(method, path, data=None, headers=None):
    req = urllib.request.Request(BASE + path, data=data, method=method, headers=headers or {})
    try:
        with op.open(req, timeout=120) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")

# source json check
code, body = call("GET", "/source.json")
src = json.loads(body)
print("source.json:", code, src["bookSourceUrl"], "| searchUrl:", src["searchUrl"])
code, body = call("GET", "/search?q=" + urllib.parse.quote("西游记"))
print("search page:", code, "book-item count:", body.count('class="book-item"'))
code, body = call("GET", "/cover/1.jpg")
print("cover jpg:", code, len(body))

# login admin
code, body = call("POST", "/api/login", json.dumps({"username": "admin", "password": "admin123456"}).encode(), {"Content-Type": "application/json"})
print("login:", code, body.strip())

# multipart upload sample azw3
path = os.path.join(ROOT, "seed", "raw", "sample-azw3.azw3")
boundary = "----shiye" + uuid.uuid4().hex
fields = {"title": "Remote Import Test (AZW3)", "author": "Tester", "category": "其他", "lang": "en", "description": "remote import test", "source": "admin upload test", "license": "CC0"}
parts = []
for k, v in fields.items():
    parts.append(("--" + boundary + "\r\nContent-Disposition: form-data; name=\"" + k + "\"\r\n\r\n" + v + "\r\n").encode("utf-8"))
fname = os.path.basename(path)
parts.append(("--" + boundary + "\r\nContent-Disposition: form-data; name=\"file\"; filename=\"" + fname + "\"\r\nContent-Type: application/octet-stream\r\n\r\n").encode("utf-8") + open(path, "rb").read() + b"\r\n")
parts.append(("--" + boundary + "--\r\n").encode("utf-8"))
code, body = call("POST", "/api/admin/import", b"".join(parts), {"Content-Type": "multipart/form-data; boundary=" + boundary})
print("import:", code, body.strip()[:300])
try:
    new_id = json.loads(body)["id"]
    code, body = call("GET", "/api/stats"); print("stats after import:", body.strip())
    code, body = call("GET", "/book/%d" % new_id); print("new book page:", code, len(body), "chapters:", body.count('class="chapter-item"'))
    code, body = call("DELETE", "/api/admin/books/%d" % new_id); print("delete:", code, body.strip())
    code, body = call("GET", "/api/stats"); print("stats after delete:", body.strip())
except Exception as e:
    print("post steps failed:", e)
