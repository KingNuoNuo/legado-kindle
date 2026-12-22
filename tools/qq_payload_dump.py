import re, json
h = open(r'D:\deepseek\legado-kindle\tools\qqfile_page.html', encoding='utf-8', errors='replace').read()
blocks = re.findall(r'<script[^>]*type="application/json"[^>]*>(.*?)</script>', h, re.S)
arr = json.loads(blocks[1])
for i,v in enumerate(arr):
    s = json.dumps(v, ensure_ascii=False)
    print(i, s[:400])