cd /home/jinyu/eink-emulator
echo "=== NET ==="
curl -sI --max-time 10 https://ftvdb.com/kindle/firmware/ 2>&1 | head -3
echo "=== START DOWNLOAD ==="
nohup ./eink download --model kindle-paperwhite-6 5.20.2.0.1 > /home/jinyu/fw5202.log 2>&1 &
echo $! > /home/jinyu/fw5202.pid
sleep 4
echo "pid=$(cat /home/jinyu/fw5202.pid)"
tail -12 /home/jinyu/fw5202.log 2>/dev/null
