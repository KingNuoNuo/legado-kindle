import tarfile, hashlib, os
p=r'D:\deepseek\legado-kindle\dist\kpm\legado-kindle_0.2.6_kindlehf.kpkg'
t=tarfile.open(p)
run=t.extractfile('app/run.sh').read().decode('utf-8','replace')
print('has_worker_env', 'LEGADO_WORKER' in run, 'has_tmp_worker', '/tmp/legado-worker-run' in run)
for m in t.getmembers(): print(oct(m.mode), m.size, m.name)
for f in [r'D:\deepseek\legado-kindle\dist\legado-kindle', r'D:\deepseek\legado-kindle\dist\legado-worker']:
    print(os.path.basename(f), os.path.getsize(f), hashlib.sha256(open(f,'rb').read()).hexdigest()[:16])