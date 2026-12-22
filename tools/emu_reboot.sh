cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'kill -9 15268 2>/dev/null; sync; (sleep 1; reboot) >/dev/null 2>&1 & echo rebooting' 2>&1 | head -3
sleep 5
echo "=== serial tail ==="; tail -3 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-140
