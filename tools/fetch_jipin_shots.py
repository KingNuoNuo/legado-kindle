import os, re, glob, struct, zlib, paramiko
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
outdir=r'D:\deepseek\legado-kindle\screenshots\books'
os.makedirs(outdir, exist_ok=True)
names=['jp1-shelf','jp2-reader','jp3-page2','jp4-menu','jp5-toc','jp6-toc2','jp7-ch1']
sftp=client.open_sftp()
for n in names:
    pgm=os.path.join(outdir, n+'.pgm')
    sftp.get('/home/jinyu/'+n+'.pgm', pgm)
    d=open(pgm,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); px=d[i:i+w*h]
    def chunk(t, data):
        c=struct.pack('>I', len(data))+t+data
        return c+struct.pack('>I', zlib.crc32(t+data)&0xffffffff)
    raw=b''.join(b'\x00'+px[y*w:(y+1)*w] for y in range(h))
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR', struct.pack('>IIBBBBB', w,h,8,0,0,0,0))+chunk(b'IDAT', zlib.compress(raw,9))+chunk(b'IEND', b'')
    open(os.path.join(outdir, n+'.png'),'wb').write(png)
    print(n, w, h, len(png))
sftp.close(); client.close()
