#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 30 ssh $KEY -p 2222 root@127.0.0.1 'echo ---DATA---; ls -la /mnt/us/y023/data; echo ---CFG---; cat /mnt/us/y023/data/config.json 2>/dev/null; echo; echo ---LIB---; head -c 1200 /mnt/us/y023/data/library.json 2>/dev/null; echo; echo ---BOOKS---; ls /mnt/us/y023/data/books 2>/dev/null; ls -la /mnt/us/y023/data/inbox 2>/dev/null' </dev/null 2>&1
