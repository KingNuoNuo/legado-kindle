#!/bin/bash
python3 - <<'PY'
txt = ('这是用于验证翻页刷新策略的长文本段落，包含足够多的汉字来产生多页阅读内容。' * 8 + '\n') * 80
open('/home/jinyu/long030.txt','w',encoding='utf-8').write(txt)
PY
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/long030.txt root@127.0.0.1:/mnt/us/y023/long030.txt </dev/null
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -rf /mnt/us/y023/data030; chmod +x /mnt/us/y023/legado-kindle; /mnt/us/y023/legado-kindle --data /mnt/us/y023/data030 --import /mnt/us/y023/long030.txt; echo import_rc=$?' </dev/null 2>&1 | tail -3
cat > /home/jinyu/script030.txt <<'EOF'
wait 400
tap 400 200
wait 2000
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
tap 1100 800
wait 900
EOF
scp -O -q $KEY -P 2222 /home/jinyu/script030.txt root@127.0.0.1:/mnt/us/y023/script030.txt </dev/null
timeout 90 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data030 --script /mnt/us/y023/script030.txt > /mnt/us/y023/run030.log 2>&1; echo rc=$?; grep -a -E "fb update|script tap" /mnt/us/y023/run030.log | tail -40' </dev/null 2>&1 | tail -45
