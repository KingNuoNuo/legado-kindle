import os, glob, time
base = r'C:\Users\svp\.minimax\v2\sessions\2026\12\18'
if os.path.isdir(base):
    ds = sorted(os.listdir(base), key=lambda d: os.path.getmtime(os.path.join(base,d)), reverse=True)[:8]
    for d in ds:
        p = os.path.join(base,d)
        print(time.strftime('%H:%M:%S', time.localtime(os.path.getmtime(p))), d)
import subprocess
r = subprocess.run(['tasklist','/fo','csv'], capture_output=True, text=True, errors='replace')
keys = ('qemu','legado','eink','python','java','adb','ssh','emul','kindle')
for line in r.stdout.splitlines()[1:]:
    name = line.split(',')[0].strip('"').lower()
    if any(k in name for k in keys): print('PROC', line[:120])