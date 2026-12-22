#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
python3 - <<'PYEOF'
with open('/home/jinyu/toc_sample.txt','w',encoding='utf-8') as f:
    for i in range(1,51):
        f.write(f"第{i}章 测试章节标题{i}\n这是第{i}章的正文内容，用来验证目录页列表排版与分页跳转。夜色沉静，书页翻动，远处灯火映在窗前，故事继续向前展开。\n\n")
PYEOF
cat > /home/jinyu/script_ct_emu.txt <<'EOF'
wait 500
tap 1080 600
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
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; rm -f /mnt/us/y023/ct*.pgm; cp /mnt/us/y023/data/library.json /tmp/emu-lib.bak; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/toc_sample.txt root@127.0.0.1:/mnt/us/y023/toc_sample.txt </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script_ct_emu.txt root@127.0.0.1:/mnt/us/y023/script_ct_emu.txt </dev/null
timeout 30 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; /mnt/us/y023/legado-kindle --data /mnt/us/y023/data --import /mnt/us/y023/toc_sample.txt' </dev/null 2>&1 | tail -3
timeout 55 ssh $KEY -p 2222 root@127.0.0.1 'rm -f /mnt/us/y023/data/config.json; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/script_ct_emu.txt > /mnt/us/y023/runCT.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" runCT.log | head -3; grep -a "script tap" runCT.log | tail -25; ls -l ct*.pgm | wc -l' </dev/null 2>&1 | tail -35
timeout 90 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/ct1-hidden.pgm root@127.0.0.1:/mnt/us/y023/ct2-chrome.pgm root@127.0.0.1:/mnt/us/y023/ct3-hidden.pgm root@127.0.0.1:/mnt/us/y023/ct5-marked.pgm root@127.0.0.1:/mnt/us/y023/ct6-toc1.pgm root@127.0.0.1:/mnt/us/y023/ct7-toc2.pgm root@127.0.0.1:/mnt/us/y023/ct8-reader-ch.pgm root@127.0.0.1:/mnt/us/y023/ct9-layout.pgm root@127.0.0.1:/mnt/us/y023/ct10-hidden.pgm root@127.0.0.1:/mnt/us/y023/ct11-menu.pgm root@127.0.0.1:/mnt/us/y023/ct12-menu-closed.pgm root@127.0.0.1:/mnt/us/y023/ct13-hidden3.pgm /home/jinyu/ </dev/null 2>&1 | tail -1
echo COPIED
