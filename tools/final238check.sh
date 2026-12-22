cd /home/jinyu/eink-emulator
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 300; echo
echo "serial_framework_starts=$(grep -a -c 'framework:starting' machines/pw186/pw186.serial.log)"
echo "freeze_kills=$(grep -a -c 'FREEZE DETECTED' machines/pw186/pw186.serial.log)"
echo "service=$(systemctl is-active eink-pw186.service) enabled=$(systemctl is-enabled eink-pw186.service)"
echo "last serial:"; tail -4 machines/pw186/pw186.serial.log | tr -d '\r'
echo "guest procs:"; timeout 6 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; grep -a -E "framework:starting|Killing|FREEZE" /var/log/messages | tail -4; tail -2 /var/log/messages' 2>&1 | tail -8