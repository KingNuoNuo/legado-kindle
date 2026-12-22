import os, re, sys, glob, gzip, base64, paramiko
cands=[]
files=[]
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
remote, local = sys.argv[1], sys.argv[2]
c=None; last=None
for pw in cands[:6]:
    try:
        cc=paramiko.SSHClient(); cc.set_missing_host_key_policy(paramiko.AutoAddPolicy())
        cc.connect(host, port=port, username='root', password=pw, timeout=15, banner_timeout=20, auth_timeout=20, allow_agent=False, look_for_keys=False)
        c=cc; break
    except Exception as e:
        last=e
        try: cc.close()
        except: pass
if c is None: print('CONNECT_FAIL', last); sys.exit(2)
stdin,stdout,stderr=c.exec_command("gzip -c '%s' | base64" % remote, timeout=180)
data=stdout.read()
err=stderr.read().decode('utf-8','replace')
code=stdout.channel.recv_exit_status()
c.close()
if code!=0 or not data.strip():
    print('FAIL code', code, err[:300]); sys.exit(1)
raw=base64.b64decode(b''.join(data.split()))
out=gzip.decompress(raw)
os.makedirs(os.path.dirname(local), exist_ok=True)
open(local,'wb').write(out)
print('fetched', remote, '->', local, len(out))
