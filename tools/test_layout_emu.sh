#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
cat > /home/jinyu/script_layout_emu.txt <<'EOF'
wait 500
tap 192 600
wait 2500
dump /mnt/us/y023/pl1-reader.pgm
tap 636 800
wait 500
dump /mnt/us/y023/pl2-menu.pgm
tap 300 1240
wait 800
dump /mnt/us/y023/pl3-layout.pgm
tap 390 1084
wait 500
dump /mnt/us/y023/pl4-plus.pgm
tap 1170 1084
wait 400
tap 500 1450
wait 400
tap 780 1450
wait 400
tap 1070 1450
wait 500
tap 250 1545
wait 400
tap 600 1545
wait 400
tap 780 1356
wait 300
tap 1170 1356
wait 400
dump /mnt/us/y023/pl5-adjusted.pgm
tap 1100 1637
wait 700
dump /mnt/us/y023/pl6-reader.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -f /mnt/us/y023/pl*.pgm; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script_layout_emu.txt root@127.0.0.1:/mnt/us/y023/script_layout_emu.txt </dev/null
timeout 40 ssh $KEY -p 2222 root@127.0.0.1 'rm -f /mnt/us/y023/data/config.json; chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/script_layout_emu.txt > /mnt/us/y023/runPL.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" runPL.log | head -5; echo ===CFG===; cat /mnt/us/y023/data/config.json; echo ===LOGS===; grep -a "timing" runPL.log | tail -8; ls -l pl*.pgm' </dev/null 2>&1 | tail -45
timeout 60 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/pl1-reader.pgm root@127.0.0.1:/mnt/us/y023/pl2-menu.pgm root@127.0.0.1:/mnt/us/y023/pl3-layout.pgm root@127.0.0.1:/mnt/us/y023/pl5-adjusted.pgm root@127.0.0.1:/mnt/us/y023/pl6-reader.pgm /home/jinyu/ </dev/null 2>&1 | tail -2
ls -l /home/jinyu/pl*.pgm
