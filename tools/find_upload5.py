import os, json, time, re
# 1) dirs named upload/attachment in app data
for base in [r'C:\Users\svp\.minimax', r'C:\Users\svp\.mavis']:
    for dp, dn, fn in os.walk(base):
        dn[:] = [d for d in dn if d not in ('node_modules','.git','sessions','logs','observability','sqlite')]
        for d in list(dn):
            if re.search(r'upload|attach|file', d, re.I): print('DIR', os.path.join(dp,d))
# 2) latest user message raw shape in current session
sess = r'C:\Users\svp\.minimax\v2\sessions\2026\12\18\13-34-47-145-session_bXZzX2M4MjM0MjkxYTdmNTQ1MWQ4OTcxYWMzYmJiMjRhMTVi\messages.jsonl'
lines = open(sess, encoding='utf-8', errors='replace').read().splitlines()
for l in lines[::-1]:
    o=json.loads(l); m=o.get('message',{})
    if m.get('role')=='user':
        print('KEYS', list(o.keys()), list(m.keys()))
        print('CONTENT_SHAPE', [ (b.get('type'), list(b.keys())) for b in m.get('content',[]) if isinstance(b,dict) ])
        s=json.dumps(m, ensure_ascii=False)
        print('TAIL', s[-600:])
        break
# 3) workspace root listing incl hidden
print('## workspace root')
for f in sorted(os.listdir(r'D:\deepseek\legado-kindle')):
    fp=os.path.join(r'D:\deepseek\legado-kindle', f)
    print(' ', time.strftime('%m-%d %H:%M', time.localtime(os.path.getmtime(fp))), os.path.getsize(fp) if os.path.isfile(fp) else '<DIR>', f)