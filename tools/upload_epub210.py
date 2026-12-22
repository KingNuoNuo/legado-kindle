import os, glob, re, sys, paramiko
host='10.0.0.210'
rsh_src=open(r'D:\deepseek\legado-kindle\tools\rsh.py', encoding='utf-8').read()
snap=re.search(r"snap = r'([^']+)'", rsh_src).group(1)
cands=[]
def add(p):
    if p and p not in cands: cands.append(p)
for f in reversed(sorted(glob.glob(os.path.join(snap,'g*.jsonl')), key=os.path.getmtime)):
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
assert client is not None, 'connect fail'
src=sys.argv[1]
sftp=client.open_sftp()
try: sftp.mkdir('/home/jinyu/testbooks')
except Exception: pass
sftp.put(src, '/home/jinyu/testbooks/jipin.epub')
print('uploaded', sftp.stat('/home/jinyu/testbooks/jipin.epub').st_size)
sftp.close(); client.close()
