#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
scp -O -q $KEY -P 2222 /tmp/mock_source_guest.json root@127.0.0.1:/mnt/us/booksources/mock.json
scp -O -q $KEY -P 2222 /tmp/online_script.txt root@127.0.0.1:/tmp/online_script.txt
timeout 30 ssh $KEY -p 2222 root@127.0.0.1 'cp -f /tmp/legado-022 /mnt/us/legado-kindle/legado-kindle; chmod +x /mnt/us/legado-kindle/legado-kindle; rm -f /tmp/o*.pgm /tmp/online.log; timeout 170 /mnt/us/legado-kindle/legado-kindle --data /mnt/us/legado-kindle --font /usr/java/lib/fonts/STHeitiMedium.ttf --input /dev/input/event1 --script /tmp/online_script.txt > /tmp/online.log 2>&1; echo rc=$?; tail -35 /tmp/online.log; echo ---; ls -l /tmp/o*.pgm 2>&1; echo ---; grep -E "is_online|title|chapter_count" /mnt/us/legado-kindle/library.json | tail -20'
