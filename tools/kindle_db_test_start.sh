cd /mnt/us/legado-kindle/ssh
rm -f /tmp/test-dropbear.pid /tmp/test-dropbear.log
LD_LIBRARY_PATH=/mnt/us/legado-kindle/ssh/libs nohup ./dropbear -E -R -p2223 -P /tmp/test-dropbear.pid -n >/tmp/test-dropbear.log 2>&1 </dev/null &
sleep 1
cat /tmp/test-dropbear.pid 2>/dev/null; echo
cat /tmp/test-dropbear.log 2>/dev/null | head -5
ps -ef | grep dropbear | grep -v grep
