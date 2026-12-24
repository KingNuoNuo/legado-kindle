# -*- coding: utf-8 -*-
import os, sys, json, time, base64, subprocess, tempfile, shutil, urllib.request, urllib.parse, http.cookiejar
import websocket

BASE = "http://127.0.0.1:18080"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "screenshots")
os.makedirs(OUT, exist_ok=True)
CHROME = r"C:\Program Files\Google\Chrome\Application\chrome.exe"
PORT = 9333

def session_for(username, password, register=False):
    cj = http.cookiejar.CookieJar()
    op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
    body = json.dumps({"username": username, "password": password}).encode()
    for path in (["/api/register", "/api/login"] if register else ["/api/login"]):
        try:
            req = urllib.request.Request(BASE + path, data=body, headers={"Content-Type": "application/json"})
            op.open(req, timeout=10).read()
            for c in cj:
                if c.name == "sid":
                    return c.value
        except Exception as e:
            pass
    return None

def api_call(sid, method, path, data=None):
    body = json.dumps(data).encode() if data is not None else None
    req = urllib.request.Request(BASE + path, data=body, method=method, headers={"Content-Type": "application/json", "Cookie": "sid=" + sid})
    try:
        return urllib.request.urlopen(req, timeout=10).read()
    except Exception as e:
        return str(e).encode()

tester = session_for("tester", "tester123", register=True)
print("tester sid:", bool(tester))
if tester:
    for bid in (1, 2, 7):
        api_call(tester, "POST", "/api/shelf", {"book_id": bid})
    api_call(tester, "POST", "/api/progress", {"book_id": 1, "chapter_idx": 3, "scroll_pct": 0.42})
    api_call(tester, "POST", "/api/progress", {"book_id": 2, "chapter_idx": 0, "scroll_pct": 0.1})
    api_call(tester, "POST", "/api/bookmarks", {"book_id": 1, "chapter_idx": 0, "chapter_title": "第一回 靈根育孕源流出 心性修持大道生", "note": ""})
admin = session_for("admin", "admin123456")
print("admin sid:", bool(admin))

tmp = tempfile.mkdtemp(prefix="shotchrome")
proc = subprocess.Popen([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run", "--no-default-browser-check",
                         "--remote-debugging-port=%d" % PORT, "--remote-allow-origins=*", "--user-data-dir=" + tmp,
                         "--window-size=1440,900", "about:blank"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
ws = None
try:
    for _ in range(80):
        try:
            lst = json.loads(urllib.request.urlopen("http://127.0.0.1:%d/json/list" % PORT, timeout=2).read().decode())
            pages = [t for t in lst if t.get("type") == "page"]
            if pages:
                ws = websocket.create_connection(pages[0]["webSocketDebuggerUrl"], timeout=30, suppress_origin=True)
                break
        except Exception:
            time.sleep(0.25)
    if ws is None:
        raise RuntimeError("chrome cdp not ready")
    counter = [0]
    def send(method, **params):
        counter[0] += 1
        mid = counter[0]
        ws.send(json.dumps({"id": mid, "method": method, "params": params}))
        while True:
            msg = json.loads(ws.recv())
            if msg.get("id") == mid:
                if "error" in msg:
                    raise RuntimeError(method + ": " + str(msg["error"]))
                return msg.get("result", {})
    send("Page.enable")
    send("Network.enable")
    send("Runtime.enable")

    def evaluate(expr):
        r = send("Runtime.evaluate", expression=expr, returnByValue=True)
        return r.get("result", {}).get("value")

    def shot(name, path, sid=None, width=1440, height=900, full=True, js=None, wait_after=0.8):
        url = BASE + path
        send("Emulation.setDeviceMetricsOverride", width=width, height=height, deviceScaleFactor=1, mobile=width < 600)
        if sid:
            send("Network.setCookie", name="sid", value=sid, url=BASE, path="/")
        else:
            send("Network.deleteCookies", name="sid", url=BASE)
        send("Page.navigate", url=url)
        for _ in range(120):
            time.sleep(0.1)
            try:
                if evaluate("document.readyState") == "complete":
                    break
            except Exception:
                pass
        time.sleep(0.6)
        if js:
            try:
                evaluate(js)
            except Exception as e:
                print("js err", name, e)
            time.sleep(wait_after)
        h = height
        if full:
            m = send("Page.getLayoutMetrics")
            h = int(min(m["cssContentSize"]["height"] + 2, 4600))
            send("Emulation.setDeviceMetricsOverride", width=width, height=h, deviceScaleFactor=1, mobile=width < 600)
            time.sleep(0.35)
        if full:
            res = send("Page.captureScreenshot", format="png", captureBeyondViewport=True)
        else:
            res = send("Page.captureScreenshot", format="png", captureBeyondViewport=False, clip={"x": 0, "y": 0, "width": width, "height": height, "scale": 1})
        data = base64.b64decode(res["data"])
        p = os.path.join(OUT, name + ".png")
        open(p, "wb").write(data)
        print("shot", name, width, h, len(data), flush=True)

    shot("01-home", "/", None, 1440, 900, True)
    shot("02-category", "/category/" + urllib.parse.quote("古典文学"), None, 1440, 900, True)
    shot("03-search", "/search?q=" + urllib.parse.quote("红楼梦"), None, 1440, 900, True)
    shot("04-book", "/book/1", None, 1440, 900, True)
    shot("05-read", "/read/1/0", None, 1440, 1000, False)
    shot("06-read-settings", "/read/1/0", None, 1440, 1000, False, "document.getElementById('fontToggle').click()", 0.5)
    shot("07-read-night", "/read/1/0", None, 1440, 1000, False, "localStorage.setItem('shiye-reader', JSON.stringify({fs:19,ff:'serif',lh:2.05,theme:'night'})); location.reload()", 2.0)
    shot("08-login", "/login", None, 1440, 900, False)
    shot("09-shelf", "/shelf", tester, 1440, 900, True)
    shot("10-admin", "/admin", admin, 1440, 900, True)
    shot("11-about", "/about", None, 1440, 900, True)
    shot("12-source", "/source", None, 1440, 900, True)
    shot("13-404", "/nope", None, 1440, 900, False)
    shot("14-mobile-home", "/", None, 390, 844, True)
    shot("15-mobile-read", "/read/1/0", None, 390, 844, False)
finally:
    try:
        if ws: ws.close()
    except Exception: pass
    proc.terminate()
    try: proc.wait(timeout=5)
    except Exception: proc.kill()
    shutil.rmtree(tmp, ignore_errors=True)
print("done")
