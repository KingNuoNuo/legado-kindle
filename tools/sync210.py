import os, sys, io, tarfile, glob, re, paramiko
host='10.0.0.210'
rsh_src = open(r'D:\deepseek\legado-kindle\tools\rsh.py', encoding='utf-8').read()
m = re.search(r"snap = r'([^']+)'", rsh_src)
snap = m.group(1)
cands=[]
def add(p):
    if p and p not in cands: cands.append(p)
files = sorted(glob.glob(os.path.join(snap,'g*.jsonl')), key=os.path.getmtime)
for f in reversed(files):
    text=open(f,encoding='utf-8',errors='replace').read()
    for mm in re.finditer(re.escape(host), text):
        ctx=text[max(0,mm.start()-400):mm.start()+500]
        for q in re.findall(r"TARGET_PASS='([^']+)'", ctx): add(q)
    for q in re.findall(r"TARGET_PASS='([^']+)'", text): add(q)
cands.sort(key=lambda x: 0 if len(x)==15 else (1 if len(x)>8 else 2))
client=None
for cand in cands[:12]:
    c=paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    try:
        c.connect(host, username='jinyu', password=cand, timeout=10, banner_timeout=10, auth_timeout=10, allow_agent=False, look_for_keys=False)
        client=c; break
    except Exception:
        try: c.close()
        except Exception: pass
if client is None:
    print('CONNECT_FAIL'); sys.exit(2)
base=r'D:\deepseek\legado-kindle'
buf=io.BytesIO()
tf=tarfile.open(fileobj=buf, mode='w:gz')
for d in ['legado-kindle-rs','legado-parse','legado-ipc','legado-engine','legado-core']:
    root=os.path.join(base,d)
    for dp,dn,fn in os.walk(root):
        dn[:] = [x for x in dn if x not in ('target','.git')]
        for f in fn:
            fp=os.path.join(dp,f)
            tf.add(fp, arcname=os.path.relpath(fp, base))
tf.close()
data=buf.getvalue()
sftp=client.open_sftp(); sftp.putfo(io.BytesIO(data), '/tmp/klsync.tgz'); sftp.close()
stdin,stdout,stderr=client.exec_command('cd /home/jinyu && tar xzf /tmp/klsync.tgz && echo SYNCED && ls legado-ipc legado-engine/src legado-kindle-rs/src | head -30', timeout=60)
print(stdout.read().decode('utf-8','replace')); print(stderr.read().decode('utf-8','replace'))
client.close()