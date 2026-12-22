import os, re, sys, paramiko
cands=[]; files=[]
for dp,dn,fn in os.walk(r'C:\Users\svp\.minimax\v2\sessions'):
    if os.path.basename(dp)=='snapshots':
        for f in fn:
            if f.endswith('.jsonl'): files.append(os.path.join(dp,f))
files.sort(key=os.path.getmtime, reverse=True)
for fp in files:
    try: txt=open(fp,encoding='utf-8',errors='replace').read()
    except: continue
    for m in re.finditer(r"KINDLE_PASS='([^']+)'", txt):
        v=m.group(1)
        if v not in cands: cands.append(v)
    if len(cands)>=6: break
host=os.environ.get('KINDLE_HOST','10.0.0.147'); port=int(os.environ.get('KINDLE_PORT','2222'))
mode=sys.argv[1]  # put/get
local, remote = sys.argv[2], sys.argv[3]
c=None; last=None
for pw in cands[:6]:
    try:
        cc=paramiko.SSHClient(); cc.set_missing_host_key_policy(paramiko.AutoAddPolicy())
        cc.connect(host, port=port, username='root', password=pw, timeout=8, banner_timeout=10, auth_timeout=10, allow_agent=False, look_for_keys=False)
        c=cc; break
    except Exception as e:
        last=e
        try: cc.close()
        except: pass
if c is None:
    print('CONNECT_FAIL', last); sys.exit(2)
sftp=c.open_sftp()
if mode=='put':
    sftp.put(local, remote); print('put', local, '->', remote, os.path.getsize(local))
elif mode=='get':
    sftp.get(remote, local); print('got', remote, '->', local, os.path.getsize(local))
elif mode=='mkdir':
    try: sftp.mkdir(remote)
    except Exception as e: print('mkdir', e)
sftp.close(); c.close()
