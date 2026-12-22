#!/bin/bash
set -e
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y026
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/reader_script26.txt $G:$D/reader_script.txt </dev/null
timeout 50 ssh $KEY -p 2222 $G "cd $D; LEGADO_WEB=0 ./legado-kindle --data $D/data --script $D/reader_script.txt 2>&1 | tail -35" </dev/null
