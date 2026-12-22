#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'df -h /tmp /mnt/us; echo ---; ps -ef | grep legado-kindle | grep -v grep | head -3; echo ---; tail -20 /tmp/online.log; echo ---; cat /mnt/us/legado-kindle/library.json | tail -60; echo ---; ls -la /mnt/us/legado-kindle/books | tail -10'
