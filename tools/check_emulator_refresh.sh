#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'grep -a -E "fb update|script tap|script dump" /mnt/us/y023/runF.log | tail -30' </dev/null 2>&1 | tail -35
