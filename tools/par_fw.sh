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
    if ('get_fw.sh' in j or ('curl' in args[0] if args else False)) and 'update_kindle_all_new_paperwhite_12th_5.17.1.0.4' in j:
        try: os.kill(pid, signal.SIGTERM); print('killed', pid, j[:90])
        except Exception as e: print('killerr', e)
PY
sleep 1
rm -f build/downloads/com.lab126.eink.sangria.os-5.17.1.0.4.bin*
cat > /home/jinyu/par_dl.py <<'PY'
import os, sys, time, hashlib, threading, urllib.request
from concurrent.futures import ThreadPoolExecutor

URL = "https://s3.us-east-1.amazonaws.com/firmwaredownloads/update_kindle_all_new_paperwhite_12th_5.17.1.0.4.bin"
OUT = "/home/jinyu/eink-emulator/build/downloads/com.lab126.eink.sangria.os-5.17.1.0.4.bin"
TMP = OUT + ".tmp"
MD5 = "3faba2f1ea0e181622d1160c9ecd9f93"
CHUNK = 1024 * 1024
WORKERS = 48

def head_total():
    req = urllib.request.Request(URL, method="HEAD", headers={"User-Agent": "eink-emulator"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return int(r.headers["Content-Length"])

total = head_total()
print(f"total={total} chunks={(total + CHUNK - 1)//CHUNK}", flush=True)
with open(TMP, "wb") as f:
    f.truncate(total)
fd = os.open(TMP, os.O_RDWR)
ranges = [(s, min(s + CHUNK - 1, total - 1)) for s in range(0, total, CHUNK)]
lock = threading.Lock()
done = [0]
t0 = time.time()

def fetch(rng):
    start, end = rng
    last = None
    for attempt in range(12):
        try:
            req = urllib.request.Request(URL, headers={"Range": f"bytes={start}-{end}", "User-Agent": "eink-emulator"})
            with urllib.request.urlopen(req, timeout=30) as r:
                if r.status != 206:
                    raise RuntimeError(f"status {r.status}")
                data = r.read()
            if len(data) != end - start + 1:
                raise RuntimeError(f"short read {len(data)}")
            os.pwrite(fd, data, start)
            with lock:
                done[0] += len(data)
                if done[0] % (8 * 1024 * 1024) < CHUNK or done[0] == total:
                    el = max(time.time() - t0, 0.1)
                    print(f"progress {done[0]}/{total} ({done[0]*100//total}%) {(done[0]/el/1024):.0f} KiB/s", flush=True)
            return len(data)
        except Exception as e:
            last = e
            time.sleep(min(1 + attempt, 5))
    raise RuntimeError(f"chunk {start}-{end} failed: {last}")

with ThreadPoolExecutor(max_workers=WORKERS) as ex:
    list(ex.map(fetch, ranges))
os.fsync(fd); os.close(fd)
el = time.time() - t0
print(f"download finished in {el:.1f}s", flush=True)
h = hashlib.md5()
with open(TMP, "rb") as f:
    for b in iter(lambda: f.read(8 * 1024 * 1024), b""):
        h.update(b)
got = h.hexdigest()
print("md5", got, flush=True)
if got != MD5:
    print("MD5_MISMATCH", flush=True)
    sys.exit(2)
os.replace(TMP, OUT)
print("verified, importing", flush=True)
rc = os.spawnv(os.P_WAIT, "/usr/bin/python3", ["/usr/bin/python3", "./eink", "download", "--model", "kindle-paperwhite-6", "5.17.1.0.4"])
print("IMPORT_RC", rc, flush=True)
sys.exit(rc)
PY
nohup bash -c 'cd /home/jinyu/eink-emulator; export PATH=/usr/local/bin:$PATH; date; python3 /home/jinyu/par_dl.py; echo SCRIPT_RC=$?; date' > /home/jinyu/firmware-download.log 2>&1 < /dev/null &
echo "pid=$!"
sleep 6
tail -6 /home/jinyu/firmware-download.log
echo "== qemu =="
tail -4 /home/jinyu/eink-build.log
ps -eo pid,etime,pcpu,pmem,cmd | grep -E 'ninja|collect2|ld ' | grep -v grep | head -4