#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
cat > /home/jinyu/scriptB.txt <<'EOF'
wait 400
dump /mnt/us/y023/fb1-shelf.pgm
tap 192 600
wait 1000
dump /mnt/us/y023/fb2-reader.pgm
tap 1100 800
wait 600
tap 1100 800
wait 900
dump /mnt/us/y023/fb3-ch1.pgm
tap 1100 800
wait 900
dump /mnt/us/y023/fb4-ch1p2.pgm
tap 1100 800
wait 900
tap 1100 800
wait 900
dump /mnt/us/y023/fb5-ch1p4.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/scriptB.txt root@127.0.0.1:/mnt/us/y023/scriptB.txt </dev/null
timeout 100 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/y023/data/inbox/rich.html; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/y023/data/inbox/rich.txt; rm -f fb*.pgm; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/scriptB.txt > /mnt/us/y023/runB.log 2>&1; echo rc=$?; ls -l fb*.pgm; grep -a -i -E "panic|error|failed" runB.log | head -5; grep -o "\"title\":\"[^\"]*\"" /mnt/us/y023/data/books/1e1b0ca1acfe0036/chapters.json' </dev/null 2>&1 | tail -25
timeout 40 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/fb1-shelf.pgm root@127.0.0.1:/mnt/us/y023/fb2-reader.pgm root@127.0.0.1:/mnt/us/y023/fb3-ch1.pgm root@127.0.0.1:/mnt/us/y023/fb4-ch1p2.pgm root@127.0.0.1:/mnt/us/y023/fb5-ch1p4.pgm /home/jinyu/ </dev/null 2>&1 | tail -2
ls -l /home/jinyu/fb*.pgm
