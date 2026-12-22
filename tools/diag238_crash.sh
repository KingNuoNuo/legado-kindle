cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== GUEST CRASH LOGS ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'grep -a -i -E "KPPMainApp|crash|fatal|abort|SIGSEGV|stopped working" /var/log/messages 2>/dev/null | tail -25 | cut -c1-210'
echo "=== SERIAL CRASH/DIALOG LOGS ==="
grep -a -i -E "crash|abort|fatal|stopped|error dialog|KPPMainApp|kppmainapp|app error" machines/pw186/pw186.serial.log | tail -20 | tr -d "\r" | cut -c1-200
