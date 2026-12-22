echo "== date =="; date
echo "== ps =="
ps -ef | grep -E "legado|run.sh|Xorg|framework|awesome" | grep -v "framework.conf" | grep -v grep | head
echo "== jobs =="
initctl status framework 2>&1 | head -1; initctl status x 2>&1 | head -1
echo "== log =="
tail -30 /mnt/us/legado-kindle/legado.log 2>/dev/null
echo "== config =="
cat /mnt/us/legado-kindle/config.json 2>/dev/null; echo
echo "== active =="
lipc-get-prop com.lab126.appmgrd activeApp 2>&1
