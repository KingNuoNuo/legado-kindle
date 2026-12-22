echo "== before =="
ps -ef | grep -E "legado-kindle-run|reader.lua|dropbear" | grep -v grep | head
kill 12531 2>/dev/null || true
sleep 1
killall -TERM reader.lua 2>/dev/null || true
sleep 2
killall -KILL reader.lua 2>/dev/null || true
sleep 1
echo "== after =="
ps -ef | grep -E "legado-kindle-run|reader.lua|dropbear|Xorg|awesome" | grep -v grep | head
initctl list 2>/dev/null | grep -E "^(x|framework|pillow|lab126_gui) "
echo "== launch live again =="
rm -f /mnt/us/legado-kindle/legado.log /tmp/live.out
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/live.out 2>&1 </dev/null &
sleep 3
cat /mnt/us/legado-kindle/legado.log 2>/dev/null
