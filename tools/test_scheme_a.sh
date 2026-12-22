#!/bin/bash
cat > /home/jinyu/scriptA.txt <<'EOF'
wait 300
dump /mnt/us/y023/a1-shelf.pgm
tap 1150 60
wait 200
dump /mnt/us/y023/a2-search.pgm
tap 159 1600
wait 200
tap 300 300
wait 400
dump /mnt/us/y023/a3-reader.pgm
EOF
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
WORK=/home/jinyu/legado-worker/target/armv7-unknown-linux-gnueabihf/release/legado-worker
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; ls /mnt/us/y023/data/library.json >/dev/null 2>&1 && echo data_ok || echo no_data' </dev/null 2>&1 | tail -2
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$WORK" root@127.0.0.1:/mnt/us/y023/legado-worker </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/scriptA.txt root@127.0.0.1:/mnt/us/y023/scriptA.txt </dev/null
timeout 120 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle /mnt/us/y023/legado-worker; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/scriptA.txt > /mnt/us/y023/runA.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed|超时|失败" /mnt/us/y023/runA.log | head -10; echo ---TAIL---; tail -30 /mnt/us/y023/runA.log | cut -c1-200; echo ---FILES---; ls -l /mnt/us/y023/a*.pgm 2>/dev/null; echo ---PS---; ps | grep legado | grep -v grep | head -3' </dev/null 2>&1 | tail -70