#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 20 systemctl is-active eink-pw186 2>/dev/null || true
pkill -f mock_source_server.py 2>/dev/null || true
nohup python3 /home/jinyu/mock_source_server.py > /tmp/mock_server.log 2>&1 &
sleep 1
curl -s "http://127.0.0.1:18080/search?q=x" | head -c 80; echo
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -x legado-kindle 2>/dev/null || true; rm -rf /mnt/us/y023; mkdir -p /mnt/us/y023 /mnt/us/replaces /mnt/us/booksources; rm -f /mnt/us/booksources/*.json /mnt/us/replaces/*.json; df -m /mnt/us /tmp | head -5' 2>&1 | tail -8
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle root@127.0.0.1:/mnt/us/y023/legado-kindle
scp -O -q $KEY -P 2222 /home/jinyu/mock.json root@127.0.0.1:/mnt/us/booksources/mock.json
scp -O -q $KEY -P 2222 /home/jinyu/replace_rules_test.json root@127.0.0.1:/mnt/us/replaces/r1.json
scp -O -q $KEY -P 2222 /home/jinyu/script023.txt root@127.0.0.1:/mnt/us/script023.txt
timeout 300 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; /mnt/us/y023/legado-kindle --data /mnt/us/y023/data --script /mnt/us/script023.txt > /mnt/us/y023/run.log 2>&1; echo rc=$?; tail -70 /mnt/us/y023/run.log; echo ---DATA---; ls -l /mnt/us/y023/data /mnt/us/y023/*.pgm 2>&1 | tail -24'
echo ---MOCKLOG---; tail -30 /tmp/mock_server.log
