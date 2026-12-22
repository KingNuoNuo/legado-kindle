import json, urllib.parse
from http.server import BaseHTTPRequestHandler, HTTPServer

def source_data(source_id):
    if source_id == 1:
        pre = ""
        content1 = "这是第一章的正文内容，来自模拟书源。\n\n在线书源引擎已经打通：搜索、详情、目录和正文抓取都可以工作。"
        content2 = "这是第二章的正文内容。"
        content3 = "这是第三章的正文内容。"
    else:
        pre = "/s2"
        content1 = "【源二】这是第一章的正文内容，来自模拟书源。\n\n换源后应能看到这段文字，且净化规则应把源二替换掉。"
        content2 = "【源二】这是第二章的正文内容。"
        content3 = "【源二】这是第三章的正文内容。"
    return pre, content1, content2, content3

def route(sid, path, q, page):
    pre, c1, c2, c3 = source_data(sid)
    def u(p): return pre + p
    if path == "/search":
        return {"items": [
            {"name": "在线测试书 一", "author": "作者甲", "url": u("/book/1"), "intro": "模拟书源简介，用于验证搜索与在线阅读。", "last": "第一章 开始"},
            {"name": "在线测试书 二", "author": "作者乙", "url": u("/book/2"), "intro": "第二本书简介。", "last": "完结"},
        ]}
    if path == "/list":
        if str(page) in ("1", "0"):
            return {"items": [
                {"name": "在线测试书 一", "author": "作者甲", "url": u("/book/1"), "intro": "模拟书源简介，用于验证发现页与在线阅读。", "last": "第一章 开始"},
                {"name": "在线测试书 二", "author": "作者乙", "url": u("/book/2"), "intro": "第二本书简介。", "last": "完结"},
            ]}
        return {"items": []}
    if path == "/book/1":
        return {"name": "在线测试书 一", "author": "作者甲", "intro": "详情页简介：一本用于验证在线书源功能的测试书。", "tocUrl": u("/toc/1")}
    if path == "/book/2":
        return {"name": "在线测试书 二", "author": "作者乙", "intro": "第二本书的详情简介。", "tocUrl": u("/toc/2")}
    if path == "/toc/1":
        if str(page) == "2":
            return {"chapters": [{"title": "第三章 结局", "url": u("/chap/3")}]}
        return {"chapters": [{"title": "第一章 开始", "url": u("/chap/1")}, {"title": "第二章 发展", "url": u("/chap/2")}], "next": u("/toc/1?page=2")}
    if path == "/toc/2":
        return {"chapters": [{"title": "第一章 开端", "url": u("/chap/2a")}]}
    if path == "/chap/1":
        return {"content": c1}
    if path == "/chap/2":
        return {"content": c2}
    if path == "/chap/3":
        return {"content": c3}
    if path == "/chap/2a":
        return {"content": "第二本书的正文内容。"}
    return {}

class H(BaseHTTPRequestHandler):
    def do_GET(self):
        u = urllib.parse.urlparse(self.path)
        path = u.path
        q = urllib.parse.parse_qs(u.query)
        page = q.get("page", ["1"])[0]
        if path.startswith("/s2"):
            body = route(2, path[3:] or "/", q, page)
        else:
            body = route(1, path, q, page)
        data = json.dumps(body, ensure_ascii=False).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
    def log_message(self, fmt, *args):
        print(self.address_string(), fmt % args, flush=True)

HTTPServer(("0.0.0.0", 18080), H).serve_forever()
