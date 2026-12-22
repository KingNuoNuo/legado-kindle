#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'ps -ef | grep legado-kindle | grep -v grep; echo ---; tail -40 /tmp/online.log 2>/dev/null; echo ---; ls -l /tmp/o*.pgm 2>&1'
