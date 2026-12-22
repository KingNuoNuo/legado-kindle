#!/bin/bash
set -e
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y028
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; ls -la $D | head -12; ls -la $D/data | head -14; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle $G:$D/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/n23_script.txt $G:$D/n23_script.txt </dev/null
timeout 45 ssh $KEY -p 2222 $G "chmod +x $D/legado-kindle; cd $D; ./legado-kindle --data $D/data --script $D/n23_script.txt > n23.log 2>&1; echo ---REFRESH---; grep -a 'fb update' n23.log; echo ---TAIL---; tail -8 n23.log" </dev/null
timeout 25 ssh $KEY -p 2222 $G "tar czf - -C $D shelf23.pgm menu23.pgm lib23.pgm 2>/dev/null" > /home/jinyu/n23shots.tgz
ls -l /home/jinyu/n23shots.tgz
