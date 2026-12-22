#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
pgrep -f mock_source_server.py >/dev/null || (nohup python3 /home/jinyu/mock_source_server.py >/tmp/mock_server.log 2>&1 </dev/null &)
sleep 1
curl -s -m 3 "http://127.0.0.1:18080/search?q=x" | head -c 80; echo
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
WORK=/home/jinyu/legado-worker/target/armv7-unknown-linux-gnueabihf/release/legado-worker
ls -lh "$MAIN" "$WORK"
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -x legado-kindle 2>/dev/null; pkill -x legado-worker 2>/dev/null; rm -rf /mnt/us/y023; mkdir -p /mnt/us/y023 /mnt/us/replaces /mnt/us/booksources; rm -f /mnt/us/booksources/*.json /mnt/us/replaces/*.json' </dev/null 2>&1 | tail -3
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$WORK" root@127.0.0.1:/mnt/us/y023/legado-worker </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/mock.json root@127.0.0.1:/mnt/us/booksources/mock.json </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/replace_rules_test.json root@127.0.0.1:/mnt/us/replaces/r1.json </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script023.txt root@127.0.0.1:/mnt/us/script023.txt </dev/null
echo "=== run script ==="
timeout 240 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle /mnt/us/y023/legado-worker; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/script023.txt > /mnt/us/y023/run.log 2>&1; echo rc=$?; echo ---LOGTAIL---; tail -80 /mnt/us/y023/run.log | cut -c1-220; echo ---PS---; ps | grep -E "legado" | grep -v grep | head -5; echo ---SHOTS---; ls -l /mnt/us/y023/*.pgm 2>/dev/null | tail -12' </dev/null 2>&1 | tail -120
echo ---MOCKLOG---; tail -20 /tmp/mock_server.log 2>/dev/null | cut -c1-200