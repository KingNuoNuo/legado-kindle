cd /home/jinyu/eink-emulator
echo "=== serial tail 25 (info/err) ==="
grep -a -E "^(info|debug|err|warn) " machines/pw186/pw186.serial.log | tail -25 | tr -d "\r" | cut -c1-170
echo "=== raw tail 8 ==="
tail -8 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-150
echo "=== date ==="; date
