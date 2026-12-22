#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 30 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -rf /mnt/us/y030; mkdir -p /mnt/us/y030/books /mnt/us/y030/data; cp /mnt/us/y023/long030.txt /mnt/us/y030/books/long030.txt; chmod +x /mnt/us/y023/legado-kindle; /mnt/us/y023/legado-kindle --data /mnt/us/y030/data --import /mnt/us/y030/books/long030.txt; echo import_rc=$?' </dev/null 2>&1 | tail -3
scp -O -q $KEY -P 2222 /home/jinyu/script030.txt root@127.0.0.1:/mnt/us/y030/script.txt </dev/null
timeout 90 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us/y030; /mnt/us/y023/legado-kindle --data /mnt/us/y030/data --script /mnt/us/y030/script.txt > /mnt/us/y030/run.log 2>&1; echo rc=$?; grep -a -E "fb update|script tap|started" /mnt/us/y030/run.log | tail -40' </dev/null 2>&1 | tail -45
