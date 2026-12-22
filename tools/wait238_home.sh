cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
ready=0
for i in $(seq 1 60); do
  if grep -a -q "Showing KPP" machines/pw186/pw186.serial.log 2>/dev/null; then ready=1; echo "HOME_READY after $((i*5))s"; break; fi
  sleep 5
done
echo "ready=$ready"
echo "=== SERIAL KEY LINES ==="
grep -a -E "framework:starting|Showing KPP|milestone|opkg|EinkSSH|Welcome" machines/pw186/pw186.serial.log | tail -12 | tr -d "\r"
echo "=== SERIAL TAIL ==="
tail -8 machines/pw186/pw186.serial.log | tr -d "\r"
echo "=== GUEST PS ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'ps -ef 2>/dev/null | grep -E "Xorg|awesome|pillowd|java|appmgrd" | grep -v grep | head -8; echo ---; uptime; free -m | head -2'
echo "=== HOST PORTS ==="
ss -ltn 2>/dev/null | grep -E "2222|2223|5900" | head -6
echo "=== SERVICE ==="
systemctl is-active eink-pw186.service
