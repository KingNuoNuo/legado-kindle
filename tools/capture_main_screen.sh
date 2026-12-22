#!/bin/bash
cat > /home/jinyu/shot_script.txt <<'EOF'
wait 300
dump /mnt/us/y023/main-shot.pgm
EOF
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; ls /mnt/us/y023/data/library.json >/dev/null 2>&1 && echo data_ok || echo no_data' </dev/null 2>&1 | tail -2
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/shot_script.txt root@127.0.0.1:/mnt/us/y023/shot_script.txt </dev/null
timeout 60 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/shot_script.txt > /mnt/us/y023/shot.log 2>&1; echo rc=$?; ls -l /mnt/us/y023/main-shot.pgm; grep -a -i -E "panic|error|failed" /mnt/us/y023/shot.log | head -5' </dev/null 2>&1 | tail -10
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'cat /mnt/us/y023/main-shot.pgm' </dev/null > /home/jinyu/main-shot.pgm
ls -l /home/jinyu/main-shot.pgm