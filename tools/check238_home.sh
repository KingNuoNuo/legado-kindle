cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
sleep 45
echo "=== SERIAL KEY ==="
grep -a -E "Showing KPP|framework:starting|booklet|appmgrd|home" machines/pw186/pw186.serial.log | tail -14 | tr -d "\r" | cut -c1-180
echo "=== SERIAL TAIL ==="
tail -6 machines/pw186/pw186.serial.log | tr -d "\r"
echo "=== GUEST ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'echo VER=$(cat /etc/version.txt 2>/dev/null); uptime; ps -ef 2>/dev/null | grep -E "java|pillowd|awesome|Xorg" | grep -v grep | cut -c1-100 | head -6; lipc-get-prop com.lab126.appmgrd currentApp 2>/dev/null; lipc-get-prop com.lab126.booklet.home 2>/dev/null | head -2'
echo "=== SCREENDUMP ==="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw5202-home.ppm 2>&1 | tail -3
ls -la /home/jinyu/pw5202-home.ppm 2>/dev/null
