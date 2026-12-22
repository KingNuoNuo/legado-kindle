#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 60 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us/y023; echo ===EPUB===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/books/sample.epub 2>&1; echo rc=$?; echo ===HTML===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/y023/data/inbox/rich.html 2>&1; echo rc=$?; echo ===CHAP===; for d in /mnt/us/y023/data/books/*; do echo MARK:$d; cat $d/chapters.json; echo; done' </dev/null 2>&1 | head -60
