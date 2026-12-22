#!/bin/bash
cat > /home/jinyu/scriptP.txt <<'EOF'
wait 400
tap 300 300
wait 1600
tap 1100 800
wait 900
tap 1100 800
wait 900
tap 1100 800
wait 900
tap 1100 800
wait 900
tap 1100 800
wait 900
tap 1100 800
wait 900
tap 1100 800
wait 900
EOF
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/scriptP.txt root@127.0.0.1:/mnt/us/y023/scriptP.txt </dev/null
timeout 90 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/scriptP.txt > /mnt/us/y023/runP.log 2>&1; echo rc=$?; grep -a -E "fb update|script tap|script dump" /mnt/us/y023/runP.log | tail -40' </dev/null 2>&1 | tail -45
