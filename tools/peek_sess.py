import json
p = r'C:\Users\svp\.minimax\v2\sessions\2026\12\18\13-00-06-876-session_bXZzX2MwZDA2ZjM5YmI2NzQzOTliZDc5NDMyYzViMWUyMTUy\messages.jsonl'
lines = open(p, encoding='utf-8', errors='replace').read().splitlines()
for l in lines[-3:]:
    o = json.loads(l)
    def shape(x, d=0):
        if isinstance(x, dict):
            return {k: shape(v, d+1) for k,v in list(x.items())[:12]} if d<3 else list(x.keys())[:10]
        if isinstance(x, list): return ['list len %d' % len(x), shape(x[0], d+1) if x and d<3 else '']
        if isinstance(x, str): return x[:80]
        return x
    print(json.dumps(shape(o), ensure_ascii=False)[:1500])
    print('---')