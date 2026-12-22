cd /home/jinyu/eink-emulator
export PATH=/home/jinyu/.local/bin:/usr/local/bin:/usr/bin:/bin
echo "=== VERSIONS ==="
./eink versions --model kindle-paperwhite-6 2>&1 | head -40
echo "=== LIST ==="
./eink list 2>&1 | head -20
echo "=== HELP ==="
./eink --help 2>&1 | head -40
echo "=== DISK SPACE ==="
df -h /home/jinyu | tail -1
