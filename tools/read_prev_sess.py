import json, re
p = r'C:\Users\svp\.minimax\v2\sessions\2026\12\18\13-00-06-876-session_bXZzX2MwZDA2ZjM5YmI2NzQzOTliZDc5NDMyYzViMWUyMTUy\messages.jsonl'
rows = []
for line in open(p, encoding='utf-8', errors='replace'):
    line=line.strip()
    if not line: continue
    try: rows.append(json.loads(line))
    except Exception: pass
print('total', len(rows))
def txt(m):
    c = m.get('content')
    if isinstance(c, str): return c
    if isinstance(c, list):
        out=[]
        for b in c:
            if isinstance(b, dict):
                if b.get('type')=='text': out.append(b.get('text',''))
                elif b.get('type')=='tool_use': out.append('[tool_use '+str(b.get('name'))+'] '+json.dumps(b.get('input',{}), ensure_ascii=False)[:300])
                elif b.get('type')=='tool_result':
                    t=b.get('content'); out.append('[tool_result] '+(t if isinstance(t,str) else json.dumps(t, ensure_ascii=False))[:300])
        return ' | '.join(out)
    return str(c)[:200]
for m in rows[-14:]:
    role = m.get('role') or m.get('type')
    t = txt(m)
    t = re.sub(r'(TARGET_PASS|KINDLE_PASS)=[^ ]+', r'\1=***', t)
    print('=====', role, '=====')
    print(t[:1200])