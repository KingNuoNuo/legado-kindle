cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== SERIAL ERRORS/OPKG ==="
grep -a -i -E "opkg|fail|error|timeout|progress|framework:starting|wifi|network" machines/pw186/pw186.serial.log | tail -25 | tr -d "\r" | cut -c1-220
echo "=== GUEST PS ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'ps -ef 2>/dev/null | grep -v "\[" | cut -c1-140 | tail -30'
echo "=== GUEST JOBS ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'initctl list 2>/dev/null | head -30; echo ---; ls -la /var/log 2>/dev/null | head -20'
