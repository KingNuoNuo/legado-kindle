cd /home/jinyu/eink-emulator
R=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
echo "== rootfs stats =="
/usr/sbin/dumpe2fs -h $R 2>/dev/null | grep -E 'Block count|Free blocks|Inode count|Free inodes|Filesystem state'
echo "== top-level =="
/usr/sbin/debugfs -R 'ls -l /' $R 2>/dev/null | head -30
echo "== usr/bin count =="
/usr/sbin/debugfs -R 'ls -l /usr/bin' $R 2>/dev/null | wc -l
echo "== usr/lib count =="
/usr/sbin/debugfs -R 'ls -l /usr/lib' $R 2>/dev/null | wc -l
echo "== guest df =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'df -h | head -12' 2>&1 | tail -12
echo "== ftvdb urls 5.18.6/5.20.1 =="
python3 - <<'PY'
import urllib.request, json
url="https://raw.githubusercontent.com/FTVDB/FTVDB/main/database/firmware/com.lab126.eink.sangria.os.json"
data=json.load(urllib.request.urlopen(urllib.request.Request(url,headers={"User-Agent":"eink-emulator"}),timeout=30))
for r in data:
    v=str(r.get("versionName",""))
    if v in ("5.18.6","5.20.1","5.17.1.0.2"):
        print(v, r.get("url"))
PY