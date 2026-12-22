import base64, io, os, shutil, subprocess, tarfile
base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
cmd = "cd /home/jinyu/.cargo/registry/src/rsproxy.cn-e3de039b2554c837 && tar czf - fontdue-0.9.5 | base64"
p = subprocess.run(['python', os.path.join(base, 'tools', 'rsh.py'), '10.0.0.210', cmd], capture_output=True, cwd=base)
s = p.stdout.decode('ascii', 'ignore')
idx = s.find('[rc=')
if idx >= 0: s = s[:idx]
raw = base64.b64decode(''.join(s.split()))
vendor = os.path.join(base, 'legado-kindle-rs', 'vendor')
os.makedirs(vendor, exist_ok=True)
dst = os.path.join(vendor, 'fontdue')
if os.path.isdir(dst): shutil.rmtree(dst)
with tarfile.open(fileobj=io.BytesIO(raw), mode='r:gz') as tf:
    tf.extractall(vendor)
os.rename(os.path.join(vendor, 'fontdue-0.9.5'), dst)
print('extracted', dst)
for dp,dn,fn in os.walk(dst):
    dn[:] = [d for d in dn if d not in ('dev','examples','benches','tests')]
    for f in fn:
        pth = os.path.join(dp,f)
        print(os.path.relpath(pth, base), os.path.getsize(pth))
