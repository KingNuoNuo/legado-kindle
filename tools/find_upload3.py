import os, json, time
p = r'C:\Users\svp\.minimax\v2\sessions\2026\12\18\13-00-06-876-session_bXZzX2MwZDA2ZjM5YmI2NzQzOTliZDc5NDMyYzViMWUyMTUy\messages.jsonl'
rows=[]
for l in open(p,encoding='utf-8',errors='replace'):
    l=l.strip()
    if not l: continue
    try: rows.append(json.loads(l).get('message',{}))
    except Exception: pass
print('## prev session last 10 messages')
for msg in rows[-10:]:
    role=msg.get('role'); c=msg.get('content'); s=''
    if isinstance(c,str): s=c
    elif isinstance(c,list):
        for b in c:
            if isinstance(b,dict):
                t=b.get('type')
                if t=='text': s+=b.get('text','')
                elif t=='toolCall': s+='[toolCall '+str(b.get('name'))+'] '+json.dumps(b.get('args',b.get('input',{})),ensure_ascii=False)[:200]
                elif t=='toolResult' or t=='tool_result': s+='[toolResult]'
    if role=='toolResult': continue
    print('---', role, '::', s[:700].replace('\n',' '))
print()
print('## all user messages in prev session')
for msg in rows:
    if msg.get('role')=='user':
        c=msg.get('content'); s=''
        if isinstance(c,str): s=c
        elif isinstance(c,list):
            for b in c:
                if isinstance(b,dict) and b.get('type')=='text': s+=b.get('text','')
                elif isinstance(b,dict): s+='['+str(b.get('type'))+']'
        print('U:', s[:200].replace('\n',' '))
print()
f=r'C:\Users\svp\AppData\Local\Temp\0e9f19ae-b253-473c-9b5a-90821d2a4511.tmp'
if os.path.exists(f):
    with open(f,'rb') as fh: head=fh.read(16)
    print('tmp magic', head)
print('## files under user profile + D:/deepseek modified in last 35 min, >50KB')
now=time.time()
for base in [r'C:\Users\svp', r'D:\deepseek']:
    for dp, dn, fn in os.walk(base):
        if any(x in dp for x in ['\.minimax\v2\sessions','\\.minimax\\v2\\sessions','node_modules','\.git\\','legado-core','third_party','target\\']): continue
        if time.time()-os.path.getmtime(dp) > 40*60 and dp.count(os.sep)>3: pass
        for f in fn:
            fp=os.path.join(dp,f)
            try: mt=os.path.getmtime(fp); sz=os.path.getsize(fp)
            except OSError: continue
            if now-mt<35*60 and sz>50000:
                print(' ', time.strftime('%H:%M:%S', time.localtime(mt)), '%10d'%sz, fp)