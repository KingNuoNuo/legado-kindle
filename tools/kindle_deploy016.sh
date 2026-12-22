echo "== stop apps =="
for p in $(ps -ef | grep "[y]uedu-eink-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep "legado-kindle/app/run[.]sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
killall -TERM reader.lua 2>/dev/null || true
sleep 1
killall -KILL reader.lua 2>/dev/null || true
echo "== extract 0.1.6 =="
rm -rf /mnt/us/kmc/kpm/packages/legado-kindle
mkdir -p /mnt/us/kmc/kpm/packages/legado-kindle
cd /mnt/us/kmc/kpm/packages/legado-kindle || exit 1
tar xzf /tmp/legado-kindle_0.1.6_kindlehf.kpkg || exit 1
sh install.sh
chmod +x app/run.sh 2>/dev/null || true
grep -A2 '"version"' manifest.json | head -4
echo "== manual dir sync =="
cp -f app/legado-kindle /mnt/us/legado-kindle/legado-kindle
cp -f app/run.sh /mnt/us/legado-kindle/run.sh
chmod +x /mnt/us/legado-kindle/legado-kindle /mnt/us/legado-kindle/run.sh 2>/dev/null || true
echo "== ssh files =="
cp -f /mnt/us/koreader/fbink /mnt/us/legado-kindle/ssh/fbink 2>/dev/null || true
chmod +x /mnt/us/legado-kindle/ssh/fbink /mnt/us/legado-kindle/ssh/ssh.sh 2>/dev/null || true
rm -f "/mnt/us/documents/SSH开关.sh"
chmod +x "/mnt/us/documents/开启SSH.sh" "/mnt/us/documents/关闭SSH.sh" 2>/dev/null || true
ls -l /mnt/us/legado-kindle/ssh/ssh.sh /mnt/us/legado-kindle/ssh/fbink "/mnt/us/documents/开启SSH.sh" "/mnt/us/documents/关闭SSH.sh" /mnt/us/documents/SSH开关.sh 2>&1
echo "== test fbink toast =="
/mnt/us/legado-kindle/ssh/fbink -q -m -p -y -3 -W DU "SSH: ON  (port 2222)" 2>&1; echo "fbink_rc=$?"
echo "== launch 0.1.6 =="
rm -f /mnt/us/legado-kindle/legado.log /tmp/live.out
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/live.out 2>&1 </dev/null &
sleep 3
cat /mnt/us/legado-kindle/legado.log 2>/dev/null
echo "== ps =="
ps -ef | grep -E "legado-kindle-run|reader.lua|run.sh" | grep -v grep | head
