export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
python3 - <<'PY'
import os, glob, signal
def ancestors():
    s=set(); pid=os.getpid()
    while pid>1:
        s.add(pid)
        try:
            st=open(f'/proc/{pid}/stat').read().split()
            pid=int(st[3])
        except Exception:
            break
    return s
prot=ancestors()
for p in glob.glob('/proc/[0-9]*/cmdline'):
    try:
        pid=int(p.split('/')[2])
        if pid in prot: continue
        args=[x.decode(errors='ignore') for x in open(p,'rb').read().split(b'\0') if x]
    except Exception:
        continue
    j=' '.join(args)
    if ('eink-emulator' in j or './eink' in j) and any(k in j for k in ['eink build','eink download','meson setup','git clone https://gitlab.freedesktop.org/slirp','ninja']):
        try:
            os.kill(pid, signal.SIGTERM); print('killed', pid, j[:110])
        except Exception as e:
            print('killerr', pid, e)
PY
sleep 2
sed -i '/-Dforce_fallback_for=slirp/d' eink_emulator/qemu.py
grep -n 'force_fallback\|enable-slirp' eink_emulator/qemu.py
rm -rf qemu/build qemu/subprojects/slirp
rm -f build/downloads/com.lab126.eink.sangria.os-5.20.1.bin*
rm -f /home/jinyu/firmware-download.log
echo "cleaned"