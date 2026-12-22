export PATH=/home/jinyu/.local/bin:/usr/local/bin:/usr/bin:/bin
cd /home/jinyu/eink-emulator
mv machines/pw186 /home/jinyu/pw186-5186-backup
echo "=== CREATE NEW ==="
./eink create pw186 --model kindle-paperwhite-6 --profile production --firmware 5.20.2.0.1 2>&1 | tail -25
echo "=== LIST ==="
./eink list 2>&1
echo "=== MACHINE JSON ==="
cat machines/pw186/machine.json 2>/dev/null
df -h /home/jinyu | tail -1
