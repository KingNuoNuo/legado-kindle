cd /home/jinyu/eink-emulator
python3 - <<'PY'
import os, glob, signal
def ancestors():
    s=set(); pid=os.getpid()
    while pid>1:
        s.add(pid)
        try:
            st=open(f'/proc/{pid}/stat').read().split(); pid=int(st[3])
        except Exception: break
    return s
prot=ancestors()
for p in glob.glob('/proc/[0-9]*/cmdline'):
    try:
        pid=int(p.split('/')[2])
        if pid in prot: continue
        args=[x.decode(errors='ignore') for x in open(p,'rb').read().split(b'\0') if x]
    except Exception: continue
    j=' '.join(args)
    if ('eink download' in j or 'firmware-download.log' in j or 'update_kindle_all_new_paperwhite_12th_5.17.1.0.4' in j) and 'root210' not in j:
        if any(x in j for x in ['./eink download','bash -c']) and 'sshd' not in j:
            try: os.kill(pid, signal.SIGTERM); print('killed',pid,j[:100])
            except Exception as e: print('killerr',e)
PY
sleep 1
rm -f build/downloads/com.lab126.eink.sangria.os-5.17.1.0.4.bin*
cat > /home/jinyu/get_fw.sh <<'EOS'
#!/bin/bash
export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator/build/downloads || exit 1
F=com.lab126.eink.sangria.os-5.17.1.0.4.bin
URL="https://s3.us-east-1.amazonaws.com/firmwaredownloads/update_kindle_all_new_paperwhite_12th_5.17.1.0.4.bin"
echo "downloading $(date)"
curl -4 -L --retry 5 --retry-delay 3 -C - -o "$F.tmp" "$URL"
rc=$?
echo "curl rc=$rc size=$(stat -c%s "$F.tmp" 2>/dev/null)"
if [ $rc -ne 0 ]; then exit $rc; fi
echo "md5: $(md5sum "$F.tmp")"
MOVED=$(md5sum "$F.tmp" | awk '{print $1}')
if [ "$MOVED" != "3faba2f1ea0e181622d1160c9ecd9f93" ]; then echo "MD5_MISMATCH"; exit 2; fi
mv "$F.tmp" "$F"
cd /home/jinyu/eink-emulator
date
./eink download --model kindle-paperwhite-6 5.17.1.0.4
echo "IMPORT_RC=$?"
date
EOS
chmod +x /home/jinyu/get_fw.sh
nohup /home/jinyu/get_fw.sh > /home/jinyu/firmware-download.log 2>&1 < /dev/null &
echo "fw_pid=$!"
sleep 8
tail -6 /home/jinyu/firmware-download.log
ls -lh build/downloads/ | tail -3
echo "== qemu build =="
tail -5 /home/jinyu/eink-build.log