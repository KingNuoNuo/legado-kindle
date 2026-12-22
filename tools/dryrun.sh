export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
./eink run pw12 --dry-run --vnc 0.0.0.0:0 --serial-socket --qmp-socket 2>&1 | tr ' ' '\n' | grep -E -A1 'vnc|serial|qmp|display|netdev|hostfwd|machine|accel' | head -40
echo "== ports =="
ss -ltn | grep -E ':5900|:2222|:2223' || echo "target ports free"
ls -la machines/pw12/