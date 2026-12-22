rm -f /mnt/us/legado-kindle/legado.log /tmp/live.out
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/live.out 2>&1 </dev/null &
sleep 4
echo "== log =="
cat /mnt/us/legado-kindle/legado.log 2>/dev/null
echo "== out =="
cat /tmp/live.out 2>/dev/null
echo "== ps =="
ps -ef | grep -E "legado-kindle-run|legado-kindle" | grep -v grep
echo "== active =="
lipc-get-prop com.lab126.appmgrd activeApp 2>&1
