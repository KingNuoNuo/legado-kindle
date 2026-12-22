import os, time
now=time.time()
for base in [r'C:\Users\svp\Downloads', r'C:\Users\svp\.minimax', r'C:\Users\svp\.mavis', r'C:\Users\svp\AppData\Local\Temp', r'C:\Users\svp\Desktop', r'D:\deepseek\legado-kindle']:
    if not os.path.isdir(base): continue
    for dp, dn, fn in os.walk(base):
        dn[:] = [d for d in dn if d not in ('node_modules','.git','third_party','legado-core','target','qq_js')]
        for f in fn:
            fp=os.path.join(dp,f)
            try: mt=os.path.getmtime(fp); sz=os.path.getsize(fp)
            except OSError: continue
            if now-mt < 8*60 and (sz > 10000 or 'kindle' in f.lower() or 'download' in f.lower()):
                print(time.strftime('%H:%M:%S', time.localtime(mt)), '%10d'%sz, fp)
print('## Downloads dir listing')
try:
    for f in sorted(os.listdir(r'C:\Users\svp\Downloads'), key=lambda x: os.path.getmtime(os.path.join(r'C:\Users\svp\Downloads',x)), reverse=True)[:15]:
        fp=os.path.join(r'C:\Users\svp\Downloads',f); print(time.strftime('%m-%d %H:%M:%S', time.localtime(os.path.getmtime(fp))), os.path.getsize(fp), f)
except Exception as e: print('err', e)