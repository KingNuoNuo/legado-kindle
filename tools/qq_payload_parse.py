import re, json, html
h = open(r'D:\deepseek\legado-kindle\tools\qqfile_page.html', encoding='utf-8', errors='replace').read()
blocks = re.findall(r'<script[^>]*type="application/json"[^>]*>(.*?)</script>', h, re.S)
print('json blocks', len(blocks), [len(b) for b in blocks])
for bi,b in enumerate(blocks):
    if len(b) < 500: continue
    try:
        arr = json.loads(b)
        print('block', bi, 'type', type(arr), 'len', len(arr) if hasattr(arr,'__len__') else '')
        # nuxt payload is flat array; print indices containing keywords
        if isinstance(arr, list):
            for i,v in enumerate(arr):
                if isinstance(v, str) and (len(v)>15 and ('http' in v or 'file' in v.lower() or 'kindle' in v.lower() or 'rkey' in v.lower() or 'download' in v.lower() or 'share' in v.lower())):
                    print(i, repr(v[:260]))
        elif isinstance(arr, dict):
            print(list(arr.keys())[:40])
            print(json.dumps(arr, ensure_ascii=False)[:1500])
    except Exception as ex:
        print('err', ex, b[:200])
print('=== regex any long token with rkey/fileid ===')
for m in re.finditer(r'(rkey|fileid|fileset|share_id|shortcode|/q/)[^"\\,\s]{0,120}', h):
    s = h[max(0,m.start()-80):m.end()+80].replace('\n',' ')[:240]
    if 'kindle' in s or 'fileid' in s or 'rkey' in s or 'fileset' in s:
        print(s)