cd /home/jinyu/eink-emulator
sleep 90
echo "=== SERIAL INFO TAIL ==="
grep -a -E "^(info|debug|err|warning) " machines/pw186/pw186.serial.log | tail -25 | tr -d "\r" | cut -c1-180
echo "=== GUEST ==="
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'uptime; top -b -n 1 2>/dev/null | head -12; lipc-get-prop com.lab126.appmgrd currentApp 2>&1 | head -1'
echo "=== SCREENDUMP ==="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw5202-home2.ppm 2>&1 | tail -2
ls -la /home/jinyu/pw5202-home2.ppm
