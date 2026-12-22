cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== serial ==="; tail -3 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-140
echo "=== markers ==="; grep -a -E "framework:starting|framework:started|Showing KPP" machines/pw186/pw186.serial.log | tail -3 | tr -d "\r" | cut -c1-120
timeout 12 ssh $KEY -o ConnectTimeout=5 -p 2223 root@127.0.0.1 'echo UP; uptime' 2>&1 | head -3
