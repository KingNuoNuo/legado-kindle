#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
cat > /home/jinyu/script_ct2_emu.txt <<'EOF'
wait 500
tap 180 600
wait 2600
dump /mnt/us/y023/ct1-hidden.pgm
tap 636 848
wait 1000
dump /mnt/us/y023/ct2-chrome.pgm
tap 636 848
wait 1000
dump /mnt/us/y023/ct3-hidden.pgm
tap 636 848
wait 900
dump /mnt/us/y023/ct4-shown.pgm
tap 1068 48
wait 700
dump /mnt/us/y023/ct5-marked.pgm
tap 1068 48
wait 500
tap 595 1626
wait 900
dump /mnt/us/y023/ct6-toc1.pgm
tap 1120 1630
wait 700
dump /mnt/us/y023/ct7-toc2.pgm
tap 1120 1630
wait 700
dump /mnt/us/y023/ct7b-toc3.pgm
tap 900 1630
wait 700
tap 400 388
wait 1300
dump /mnt/us/y023/ct8-reader-ch.pgm
tap 636 848
wait 900
tap 871 1626
wait 900
dump /mnt/us/y023/ct9-layout.pgm
tap 1100 1637
wait 800
tap 636 848
wait 900
dump /mnt/us/y023/ct10-hidden.pgm
tap 636 848
wait 800
tap 1147 1626
wait 700
dump /mnt/us/y023/ct11-menu.pgm
tap 636 848
wait 600
dump /mnt/us/y023/ct12-menu-closed.pgm
tap 636 848
wait 800
dump /mnt/us/y023/ct13-hidden3.pgm
tap 636 848
wait 700
tap 1009 1626
wait 700
dump /mnt/us/y023/ct14-bright.pgm
tap 1116 1626
wait 600
tap 636 848
wait 800
dump /mnt/us/y023/ct15-hidden-after-bright.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; rm -f /mnt/us/y023/ct*.pgm; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script_ct2_emu.txt root@127.0.0.1:/mnt/us/y023/script_ct2_emu.txt </dev/null
timeout 70 ssh $KEY -p 2222 root@127.0.0.1 'rm -f /mnt/us/y023/data/config.json; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/script_ct2_emu.txt > /mnt/us/y023/runCT2.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" runCT2.log | head -3; grep -a "script tap" runCT2.log | tail -30; ls ct*.pgm | wc -l' </dev/null 2>&1 | tail -35
timeout 110 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/ct1-hidden.pgm root@127.0.0.1:/mnt/us/y023/ct2-chrome.pgm root@127.0.0.1:/mnt/us/y023/ct3-hidden.pgm root@127.0.0.1:/mnt/us/y023/ct5-marked.pgm root@127.0.0.1:/mnt/us/y023/ct6-toc1.pgm root@127.0.0.1:/mnt/us/y023/ct7-toc2.pgm root@127.0.0.1:/mnt/us/y023/ct7b-toc3.pgm root@127.0.0.1:/mnt/us/y023/ct8-reader-ch.pgm root@127.0.0.1:/mnt/us/y023/ct9-layout.pgm root@127.0.0.1:/mnt/us/y023/ct10-hidden.pgm root@127.0.0.1:/mnt/us/y023/ct11-menu.pgm root@127.0.0.1:/mnt/us/y023/ct12-menu-closed.pgm root@127.0.0.1:/mnt/us/y023/ct14-bright.pgm /home/jinyu/ </dev/null 2>&1 | tail -1
echo COPIED2
