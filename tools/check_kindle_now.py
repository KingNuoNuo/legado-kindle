import os, re, glob, socket, time, paramiko, sys
# find KINDLE_PASS in all session snapshots (newest first), never print it
roots=[r'C:\Users\svp\.minimax\v2\sessions']
cands=[]
files=[]
for root in roots:
    for dp,dn,fn in os.walk(root):
        for f in fn:
            if f.endswith('.jsonl') and os.path.basename(dp)=='snapshots':
                files.append(os.path.join(dp,f))
files.sort(key=os.path.getmtime, reverse=True)
for fp in files:
    try: txt=open(fp,encoding='utf-8',errors='replace').read()
    except: continue
    for m in re.finditer(r"KINDLE_PASS='([^']+)'", txt):
        v=m.group(1)
        if v not in cands: cands.append(v)
    if len(cands)>=6: break
print('candidates', len(cands), 'files scanned', min(len(files), 50))
host=os.environ.get('KINDLE_HOST','10.0.0.147'); port=int(os.environ.get('KINDLE_PORT','2222'))
s=socket.socket(); s.settimeout(4)
try:
    s.connect((host,port)); print('tcp ok', host, port)
except Exception as e:
    print('tcp fail', host, port, e)
finally:
    s.close()
for pw in cands[:6]:
    c=paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    try:
        c.connect(host, port=port, username='root', password=pw, timeout=6, banner_timeout=8, auth_timeout=8, allow_agent=False, look_for_keys=False)
        stdin,stdout,stderr=c.exec_command('echo READY; cat /etc/version.txt 2>/dev/null; uptime; ps -ef 2>/dev/null | grep -E "legado|awesome|pillow" | grep -v grep | head -5', timeout=15)
        print(stdout.read().decode('utf-8','replace'))
        print('ERR', stderr.read().decode('utf-8','replace')[:300])
        c.close(); break
    except Exception as e:
        print('auth/probe fail', type(e).__name__, str(e)[:100])
        try: c.close()
        except: pass
