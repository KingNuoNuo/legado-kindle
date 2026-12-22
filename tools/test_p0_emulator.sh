#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
pgrep -f mock_source_server.py >/dev/null || (nohup python3 /home/jinyu/mock_source_server.py >/tmp/mock_server.log 2>&1 </dev/null &)
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
WORK=/home/jinyu/legado-worker/target/armv7-unknown-linux-gnueabihf/release/legado-worker
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -rf /mnt/us/y023; mkdir -p /mnt/us/y023 /mnt/us/replaces /mnt/us/booksources; rm -f /mnt/us/booksources/*.json /mnt/us/replaces/*.json' </dev/null 2>&1 | tail -2
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$WORK" root@127.0.0.1:/mnt/us/y023/legado-worker </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/deploy/run.sh root@127.0.0.1:/mnt/us/y023/run.sh </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/mock.json root@127.0.0.1:/mnt/us/booksources/mock.json </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/replace_rules_test.json root@127.0.0.1:/mnt/us/replaces/r1.json </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script023.txt root@127.0.0.1:/mnt/us/script023.txt </dev/null
echo "=== run via run.sh with stale marker ==="
timeout 240 ssh $KEY -p 2222 root@127.0.0.1 'echo coexist > /tmp/legado-kindle-active; chmod +x /mnt/us/y023/legado-kindle /mnt/us/y023/legado-worker; cd /mnt/us/y023; LEGADO_DATA=/mnt/us/y023/data LEGADO_EXTRA_ARGS="--script /mnt/us/script023.txt" sh run.sh > /mnt/us/y023/runsh.out 2>&1; echo rc=$?; L=/mnt/us/y023/data/legado.log; echo ---RECOVERY---; grep -a "recover stale" $L | tail -2; echo ---ERRORS---; grep -a -i -E "error|failed|panic|意外|超时|失败" $L | head -10; echo ---REFRESH---; grep -a "fb update" $L | head -20; echo ---REFRESH_TAIL---; grep -a "fb update" $L | tail -12; echo ---COUNTS---; echo full=$(grep -ac "fb update full=true" $L) partial=$(grep -ac "fb update full=false" $L); echo ---MARKER---; ls -l /tmp/legado-kindle-active 2>&1; echo ---WORKER---; grep -a "worker" $L | head -6; echo ---PS---; ps | grep legado | grep -v grep | head -3' </dev/null 2>&1 | tail -100