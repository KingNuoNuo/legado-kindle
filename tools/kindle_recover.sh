echo "== state =="
date; uptime
lipc-get-prop com.lab126.powerd preventScreenSaver 2>&1
tail -5 /mnt/us/legado-kindle/ssh.log 2>/dev/null
ps -ef | grep -E "kpm|legado-kindle|reader.lua|dropbear" | grep -v grep | head -20
echo "== kill kpm =="
for p in $(ps -ef | grep "[k]pm -y install" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
echo "== stop legado apps =="
for p in $(ps -ef | grep "[y]uedu-eink-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep "legado-kindle/app/run[.]sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
killall -TERM reader.lua 2>/dev/null || true
sleep 1
killall -KILL reader.lua 2>/dev/null || true
echo "== after =="
ps -ef | grep -E "kpm|legado-kindle|reader.lua|dropbear" | grep -v grep | head -20
