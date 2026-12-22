#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'find /mnt/us/y023/data030 -maxdepth 3 -type f | head -20; echo ---; for f in /mnt/us/y023/data030/books/*/*; do echo "$f $(wc -c < "$f")"; done 2>/dev/null | head; echo ---LOGTAIL---; tail -30 /mnt/us/y023/run030.log | cut -c1-200' </dev/null 2>&1 | tail -60
