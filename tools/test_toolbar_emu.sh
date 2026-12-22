#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
cat > /home/jinyu/script_tb_emu.txt <<'EOF'
wait 500
tap 192 600
wait 2500
dump /mnt/us/y023/tb1-reader.pgm
tap 1134 48
wait 600
dump /mnt/us/y023/tb2-marked.pgm
tap 1134 48
wait 400
tap 595 1626
wait 700
dump /mnt/us/y023/tb3-toc.pgm
tap 1060 1430
wait 600
dump /mnt/us/y023/tb4-reader-again.pgm
tap 871 1626
wait 800
dump /mnt/us/y023/tb5-layout.pgm
tap 1100 1637
wait 600
dump /mnt/us/y023/tb6-after-layout.pgm
tap 1009 1626
wait 500
dump /mnt/us/y023/tb7-bright.pgm
tap 923 1626
wait 400
dump /mnt/us/y023/tb8-brightplus.pgm
tap 1116 1626
wait 500
dump /mnt/us/y023/tb9-after-bright.pgm
tap 1147 1626
wait 600
dump /mnt/us/y023/tb10-menu.pgm
tap 500 200
wait 500
tap 636 800
wait 500
dump /mnt/us/y023/tb11-center-menu.pgm
tap 500 200
wait 400
tap 78 48
wait 600
dump /mnt/us/y023/tb12-shelf.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -f /mnt/us/y023/tb*.pgm; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script_tb_emu.txt root@127.0.0.1:/mnt/us/y023/script_tb_emu.txt </dev/null
timeout 50 ssh $KEY -p 2222 root@127.0.0.1 'rm -f /mnt/us/y023/data/config.json; chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/script_tb_emu.txt > /mnt/us/y023/runTB.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" runTB.log | head -5; echo ===LOGS===; grep -a "script tap" runTB.log | tail -20; echo ===CFG===; cat /mnt/us/y023/data/config.json 2>/dev/null | head -c 600; echo; ls -l tb*.pgm' </dev/null 2>&1 | tail -50
timeout 80 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/tb1-reader.pgm root@127.0.0.1:/mnt/us/y023/tb2-marked.pgm root@127.0.0.1:/mnt/us/y023/tb3-toc.pgm root@127.0.0.1:/mnt/us/y023/tb5-layout.pgm root@127.0.0.1:/mnt/us/y023/tb7-bright.pgm root@127.0.0.1:/mnt/us/y023/tb8-brightplus.pgm root@127.0.0.1:/mnt/us/y023/tb10-menu.pgm root@127.0.0.1:/mnt/us/y023/tb11-center-menu.pgm root@127.0.0.1:/mnt/us/y023/tb12-shelf.pgm /home/jinyu/ </dev/null 2>&1 | tail -2
ls -l /home/jinyu/tb*.pgm
