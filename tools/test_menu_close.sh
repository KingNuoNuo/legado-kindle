#!/bin/bash
cat > /home/jinyu/scriptM.txt <<'EOF'
wait 400
tap 300 300
wait 1600
tap 636 800
wait 800
tap 636 300
wait 800
EOF
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
scp -O -q $KEY -P 2222 /home/jinyu/scriptM.txt root@127.0.0.1:/mnt/us/y023/scriptM.txt </dev/null
timeout 60 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/scriptM.txt > /mnt/us/y023/runM.log 2>&1; echo rc=$?; grep -a -E "fb update|script tap" /mnt/us/y023/runM.log | tail -20' </dev/null 2>&1 | tail -25
