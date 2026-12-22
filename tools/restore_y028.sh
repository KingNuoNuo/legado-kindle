#!/bin/bash
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
timeout 20 scp -O -q $KEY -P 2222 /home/jinyu/y028lib_fixed.json $G:/mnt/us/y028/data/library.json </dev/null
timeout 20 ssh $KEY -p 2222 $G "for id in 24594265d22b54aa 9bba119979b0cea8 d5b576144e13b01c d5c7dfc72f294924 b5770614ab46a518 6ad8b915f918f308; do rm -rf /mnt/us/y028/data/books/\$id; done; echo lib_books=\$(grep -c '\"id\"' /mnt/us/y028/data/library.json); ls /mnt/us/y028/data/books | wc -l" </dev/null
