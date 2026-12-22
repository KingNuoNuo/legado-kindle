#!/bin/bash
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
timeout 20 scp -O -q $KEY -P 2222 $G:/mnt/us/y028/data/library.json /home/jinyu/y028lib_now.json </dev/null
ls -l /home/jinyu/y028lib_now.json
timeout 20 ssh $KEY -p 2222 $G "ls /mnt/us/y028/data/books 2>/dev/null | wc -l; ls /mnt/us/books" </dev/null
