cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 -x legado-kindle 2>/dev/null; pkill -9 -x legado-worker 2>/dev/null; sleep 1; ps | grep legado | grep -v grep | head -3; echo GUEST_CLEAN' </dev/null 2>&1 | tail -3