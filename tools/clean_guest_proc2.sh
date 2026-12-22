cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'kill -9 13785 2>/dev/null; killall -9 legado-kindle legado-worker 2>/dev/null; sleep 1; ps | grep legado | grep -v grep | head -5; echo DONE' </dev/null 2>&1 | tail -6