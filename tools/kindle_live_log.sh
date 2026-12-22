sleep 2
echo "== log =="
cat /mnt/us/legado-kindle/legado.log 2>/dev/null
echo "== out =="
cat /tmp/live.out 2>/dev/null
echo "== ps =="
ps -ef | grep -E "legado-kindle-run|run.sh" | grep -v grep
