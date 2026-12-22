#!/bin/bash
set -e
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y028
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/n20d_script.txt $G:$D/n20d_script.txt </dev/null
timeout 30 ssh $KEY -p 2222 $G "cd $D; LEGADO_WEB=0 ./legado-kindle --data $D/data --script $D/n20d_script.txt 2>&1 | tail -6" </dev/null
