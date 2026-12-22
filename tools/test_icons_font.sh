#!/bin/bash
cat > /home/jinyu/scriptF.txt <<'EOF'
wait 300
dump /mnt/us/y023/fa1-shelf.pgm
tap 1150 60
wait 300
dump /mnt/us/y023/fa2-search.pgm
tap 160 1600
wait 300
tap 1110 1600
wait 300
dump /mnt/us/y023/fa3-settings.pgm
tap 160 1600
wait 300
tap 300 300
wait 600
dump /mnt/us/y023/fa4-reader.pgm
tap 636 800
wait 300
dump /mnt/us/y023/fa5-menu.pgm
EOF
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; ls /mnt/us/y023/data/library.json >/dev/null 2>&1 && echo data_ok || echo no_data' </dev/null 2>&1 | tail -2
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/scriptF.txt root@127.0.0.1:/mnt/us/y023/scriptF.txt </dev/null
timeout 90 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; rm -f fa*.pgm; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/scriptF.txt > /mnt/us/y023/runF.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed|超时|失败" /mnt/us/y023/runF.log | head -10; echo ---FONT---; grep -a "font" /mnt/us/y023/runF.log | head -5; echo ---FILES---; ls -l /mnt/us/y023/fa*.pgm' </dev/null 2>&1 | tail -30
timeout 30 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/fa1-shelf.pgm root@127.0.0.1:/mnt/us/y023/fa2-search.pgm root@127.0.0.1:/mnt/us/y023/fa3-settings.pgm root@127.0.0.1:/mnt/us/y023/fa4-reader.pgm root@127.0.0.1:/mnt/us/y023/fa5-menu.pgm /home/jinyu/ </dev/null 2>&1 | tail -3
ls -l /home/jinyu/fa*.pgm
