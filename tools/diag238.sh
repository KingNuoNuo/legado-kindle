cd /home/jinyu/eink-emulator
echo "=== SVC ==="; systemctl is-active eink-pw186.service; systemctl show eink-pw186.service -p MainPID --value
echo "=== HOST LOAD ==="; uptime; free -m | head -2
echo "=== SERIAL TAIL ==="; tail -15 machines/pw186/pw186.serial.log | tr -d "\r"
echo "=== SERIAL HOME ==="; grep -a -E "Showing KPP|booklet|framework:starting|opkg" machines/pw186/pw186.serial.log | tail -8 | tr -d "\r"
echo "=== SSH QUICK ==="
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2222 root@127.0.0.1 'uptime; pidof java; ps -ef 2>/dev/null | grep -E "java|awesome|pillowd|Xorg" | grep -v grep | cut -c1-100 | head -6' 2>&1 | head -12
