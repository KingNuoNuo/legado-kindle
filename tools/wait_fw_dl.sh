PID=$(cat /home/jinyu/fw5202.pid 2>/dev/null || echo 0)
n=0
while kill -0 $PID 2>/dev/null; do
  sleep 5
  n=$((n+1))
  [ $n -ge 110 ] && break
done
echo "waited=$((n*5))s alive=$(kill -0 $PID 2>/dev/null && echo yes || echo no)"
echo "=== LOG ==="
tail -30 /home/jinyu/fw5202.log 2>/dev/null
echo "=== FW DIR ==="
ls -la /home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/ 2>/dev/null
du -sh /home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.20.2.0.1 2>/dev/null
ls -la /home/jinyu/eink-emulator/build/downloads 2>/dev/null | tail -5
