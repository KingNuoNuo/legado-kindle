cd /home/jinyu/eink-emulator
echo "=== serial tail (info lines) ==="
grep -a -E "^(info|debug|err) " machines/pw186/pw186.serial.log | tail -25 | tr -d "\r" | cut -c1-170
echo "=== serial since 08:41 ==="
grep -a -n -E "framework:starting|framework:started|framework.*stop|lab126_gui" machines/pw186/pw186.serial.log | tail -10 | tr -d "\r" | cut -c1-150
