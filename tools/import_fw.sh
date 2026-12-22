export PATH=/home/jinyu/.local/bin:/usr/local/bin:/usr/bin:/bin
cd /home/jinyu/eink-emulator
./eink download --model kindle-paperwhite-6 5.20.2.0.1 2>&1 | tail -20
echo "=== FW DIR ==="
ls -la firmware/versions/kindle-paperwhite-6/5.20.2.0.1 2>/dev/null
du -sh firmware/versions/kindle-paperwhite-6/5.20.2.0.1 2>/dev/null
echo "=== VERSIONS STATUS ==="
./eink versions --model kindle-paperwhite-6 2>&1 | grep -E "VERSION|5.20.2.0.1"
