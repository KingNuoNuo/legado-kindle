#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
pgrep -f mock_source_server.py >/dev/null || (nohup python3 /home/jinyu/mock_source_server.py >/tmp/mock_server.log 2>&1 </dev/null &)
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
WORK=/home/jinyu/legado-worker/target/armv7-unknown-linux-gnueabihf/release/legado-worker
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -x legado-kindle 2>/dev/null; pkill -x legado-worker 2>/dev/null; rm -rf /mnt/us/y023; mkdir -p /mnt/us/y023 /mnt/us/replaces /mnt/us/booksources; rm -f /mnt/us/booksources/*.json /mnt/us/replaces/*.json' </dev/null 2>&1 | tail -3
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$WORK" root@127.0.0.1:/mnt/us/y023/legado-worker </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/deploy/run.sh root@127.0.0.1:/mnt/us/y023/run.sh </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/mock.json root@127.0.0.1:/mnt/us/booksources/mock.json </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/replace_rules_test.json root@127.0.0.1:/mnt/us/replaces/r1.json </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script023.txt root@127.0.0.1:/mnt/us/script023.txt </dev/null
echo "=== run via run.sh (copies binaries to /tmp) ==="
timeout 240 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle /mnt/us/y023/legado-worker; cd /mnt/us/y023; LEGADO_DATA=/mnt/us/y023/data LEGADO_EXTRA_ARGS="--script /mnt/us/script023.txt" sh run.sh > /mnt/us/y023/runsh.out 2>&1; echo rc=$?; echo ---OUT---; tail -12 /mnt/us/y023/runsh.out | cut -c1-200; echo ---LOG---; tail -30 /mnt/us/y023/data/legado.log | cut -c1-200; echo ---ERRORS---; grep -a -i -E "error|failed|panic|意外|超时|失败|worker" /mnt/us/y023/data/legado.log | head -15; echo ---PS---; ps | grep -E "legado" | grep -v grep | head -5; ls -l /mnt/us/y023/data/*.pgm /mnt/us/y023/data/s0*.pgm 2>/dev/null | head -5' </dev/null 2>&1 | tail -100