#!/bin/bash
set -e
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y027
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle $G:$D/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/nav17_script.txt $G:$D/nav17_script.txt </dev/null
timeout 45 ssh $KEY -p 2222 $G "chmod +x $D/legado-kindle; cd $D; LEGADO_WEB=0 ./legado-kindle --data $D/data --script $D/nav17_script.txt 2>&1 | tail -22" </dev/null
