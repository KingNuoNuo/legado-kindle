#!/bin/bash
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y028
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; ls $D/n24_*.pgm | wc -l; true" </dev/null
timeout 40 ssh $KEY -p 2222 $G "cd $D && tar czf - n24_*.pgm" > /home/jinyu/n24shots.tgz
ls -l /home/jinyu/n24shots.tgz
timeout 20 ssh $KEY -p 2222 $G "rm -f /mnt/us/books/libui_* $D/n24_*.pgm /tmp/lib_y028.bak /tmp/cfg_y028.bak; mkdir -p /tmp/restore; true" </dev/null
true
