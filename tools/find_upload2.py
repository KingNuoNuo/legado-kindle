import os, json, time, glob
sess = r'C:\Users\svp\.minimax\v2\sessions\2026\12\18\13-34-47-145-session_bXZzX2M4MjM0MjkxYTdmNTQ1MWQ4OTcxYWMzYmJiMjRhMTVi'
print('## session files')
for dp, dn, fn in os.walk(sess):
    for f in fn:
        fp=os.path.join(dp,f); print(' ', time.strftime('%H:%M:%S', time.localtime(os.path.getmtime(fp))), os.path.getsize(fp), os.path.relpath(fp, sess))
m = os.path.join(sess,'messages.jsonl')
if os.path.exists(m):
    print('## message roles/tail')
    lines=open(m,encoding='utf-8',errors='replace').read().splitlines()
    print('lines', len(lines))
    for l in lines:
        o=json.loads(l); msg=o.get('message',{}); role=msg.get('role')
        c=msg.get('content')
        s=''
        if isinstance(c,str): s=c
        elif isinstance(c,list):
            for b in c:
                if isinstance(b,dict):
                    if b.get('type')=='text': s+=b.get('text','')
                    elif b.get('type') not in ('thinking',): s+='['+str(b.get('type'))+']'+json.dumps(b,ensure_ascii=False)[:400]
        if role=='user' or 'attach' in s.lower() or 'upload' in s.lower() or 'image' in s.lower() or '.zip' in s.lower() or '.rar' in s.lower():
            print('---', role, '::', s[:800])
print('## recent user-profile downloads/desktop/docs (3h, archives or big files)')
now=time.time()
for base in [r'C:\Users\svp\Downloads', r'C:\Users\svp\Desktop', r'C:\Users\svp\Documents', r'C:\Users\svp\AppData\Local\Temp']:
    if not os.path.isdir(base): continue
    for dp, dn, fn in os.walk(base):
        dn[:] = dn[:40]
        for f in fn:
            fp=os.path.join(dp,f)
            try: mt=os.path.getmtime(fp); sz=os.path.getsize(fp)
            except OSError: continue
            if now-mt < 3*3600 and (sz>200000 or f.lower().endswith(('.zip','.rar','.7z','.tar','.gz','.tgz','.txt','.json'))):
                print(' ', time.strftime('%H:%M:%S', time.localtime(mt)), '%10d'%sz, fp)
print('## .minimax dirs')
for d in sorted(os.listdir(r'C:\Users\svp\.minimax')):
    print(' ', d)