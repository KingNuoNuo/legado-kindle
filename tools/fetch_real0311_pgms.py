import os, re, base64, gzip, subprocess
base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
outdir = os.path.join(base, 'screenshots', 'real0311')
os.makedirs(outdir, exist_ok=True)
for name in ['qb1-panel','qb2-brightoff','qb3-brightback','qb4-warm1','qb5-warmoff','qb6-warmback','qb7-after']:
    cmd = ['python', os.path.join(base, 'tools', 'kindle_exec.py'), 'gzip -c /mnt/us/legado-kindle/' + name + '.pgm | base64']
    p = subprocess.run(cmd, capture_output=True, cwd=base)
    s = p.stdout.decode('ascii', 'ignore').split('[rc=')[0]
    raw = base64.b64decode(re.sub(r'[^A-Za-z0-9+/=]', '', s))
    data = gzip.decompress(raw)
    out = os.path.join(outdir, name + '.pgm')
    open(out, 'wb').write(data)
    print(name, len(data))
