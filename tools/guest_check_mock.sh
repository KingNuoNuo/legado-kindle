#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'wget -T 5 -qO- "http://192.168.15.201:18080/list?page=1" | head -c 150; echo; echo ---; cat /mnt/us/legado-kindle/sources.json 2>/dev/null | grep -c bookSourceUrl; ls /mnt/us/booksources 2>/dev/null; ps -ef | grep legado-kindle | grep -v grep | head -3'
