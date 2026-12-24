# -*- coding: utf-8 -*-
import urllib.request, json
BASE = "http://40.233.123.183:18080"
def call(path, method="GET", data=None, headers=None):
    r = urllib.request.Request(BASE + path, data=data, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(r, timeout=30) as resp:
            return resp.status, dict(resp.headers), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, dict(e.headers), e.read().decode("utf-8", "replace")
st, h, body = call("/api/login", "POST", json.dumps({"username": "admin", "password": "oqisQYrC7R(i*kHL8lkd"}).encode(), {"Content-Type": "application/json"})
print("login:", st, body.strip(), "| set-cookie:", h.get("Set-Cookie"))
cookie = (h.get("Set-Cookie") or "").split(";")[0]
st, h, body = call("/api/me", headers={"Cookie": cookie})
print("me:", st, body.strip())
st, h, body = call("/api/admin/covers/refresh", "POST", headers={"Cookie": cookie})
print("refresh:", st, body.strip()[:200])
