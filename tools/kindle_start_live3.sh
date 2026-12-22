sh /mnt/us/legado-kindle/ssh/ssh.sh status
rm -f /mnt/us/legado-kindle/legado.log /tmp/live.out
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/live.out 2>&1 </dev/null &
sleep 3
cat /mnt/us/legado-kindle/legado.log 2>/dev/null
echo "== ps =="
ps -ef | grep -E "legado-kindle-run|reader.lua|run.sh" | grep -v grep | head
