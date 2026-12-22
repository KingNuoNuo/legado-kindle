#!/bin/bash
cd /tmp
cat > /tmp/mock_source_server.py <<'EOF'
import json, urllib.parse
from http.server import BaseHTTPRequestHandler, HTTPServer
class H(BaseHTTPRequestHandler):
    def do_GET(self):
        u = urllib.parse.urlparse(self.path); path = u.path; q = urllib.parse.parse_qs(u.query); page = q.get("page", ["1"])[0]
        if path == "/list":
            body = {"items": [
                {"name": "在线测试书 一", "author": "作者甲", "url": "/book/1", "intro": "模拟书源简介，用于验证发现页与在线阅读。", "last": "第一章 开始"},
                {"name": "在线测试书 二", "author": "作者乙", "url": "/book/2", "intro": "第二本书简介。", "last": "完结"}]} if str(page) in ("1","0") else {"items": []}
        elif path == "/book/1":
            body = {"name": "在线测试书 一", "author": "作者甲", "intro": "详情页简介：验证在线书源功能的测试书。", "tocUrl": "/toc/1"}
        elif path == "/toc/1":
            body = {"chapters": [{"title": "第三章 结局", "url": "/chap/3"}]} if str(page) == "2" else {"chapters": [{"title": "第一章 开始", "url": "/chap/1"}, {"title": "第二章 发展", "url": "/chap/2"}], "next": "/toc/1?page=2"}
        elif path == "/chap/1":
            body = {"content": "这是第一章的正文内容，来自模拟书源。\n\n在线书源引擎已经打通：搜索、详情、目录和正文抓取都可以工作。"}
        elif path == "/chap/2":
            body = {"content": "这是第二章的正文内容。"}
        elif path == "/chap/3":
            body = {"content": "这是第三章的正文内容。"}
        else:
            body = {}
        data = json.dumps(body, ensure_ascii=False).encode("utf-8")
        self.send_response(200); self.send_header("Content-Type","application/json; charset=utf-8"); self.send_header("Content-Length", str(len(data))); self.end_headers(); self.wfile.write(data)
    def log_message(self, fmt, *args): print(self.address_string(), fmt % args)
HTTPServer(("0.0.0.0", 18080), H).serve_forever()
EOF
pkill -f mock_source_server.py 2>/dev/null || true
nohup python3 /tmp/mock_source_server.py > /tmp/mock_server.log 2>&1 &
sleep 1
curl -s http://127.0.0.1:18080/list?page=1 | head -c 100; echo
