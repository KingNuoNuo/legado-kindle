cd /home/jinyu/eink-emulator
sleep 200
echo "=== serial markers ==="
grep -a -E "framework:starting|framework:started|Showing KPP|framework_setup" machines/pw186/pw186.serial.log | tail -5 | tr -d "\r" | cut -c1-130
echo "=== tail ==="; tail -2 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-130
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 10 ssh $KEY -o ConnectTimeout=5 -p 2223 root@127.0.0.1 'echo UP; uptime' 2>&1 | head -3
