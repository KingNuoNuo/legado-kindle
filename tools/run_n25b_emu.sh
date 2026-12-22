#!/bin/bash
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y028
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; cp $D/data/config.json /tmp/cfg_y028.bak; cp $D/data/library.json /tmp/lib_y028.bak; cp /usr/java/lib/fonts/STHeitiMedium.ttf /mnt/us/fonts/思源宋体.ttf; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/n25b_script.txt $G:$D/n25b_script.txt </dev/null
timeout 45 ssh $KEY -p 2222 $G "cd $D; ./legado-kindle --data $D/data --script $D/n25b_script.txt > n25b.log 2>&1; grep -a 'fb update' n25b.log | tail -8; grep -a 'font' /mnt/us/y028/data/config.json; true" </dev/null
timeout 20 scp -O -q $KEY -P 2222 $G:$D/data/config.json /home/jinyu/y028_cfg25b.json </dev/null || true
timeout 20 ssh $KEY -p 2222 $G "rm -f /mnt/us/fonts/思源宋体.ttf $D/n25b_script.txt $D/n25b.log; cp /tmp/cfg_y028.bak $D/data/config.json; cp /tmp/lib_y028.bak $D/data/library.json; rm -f /tmp/cfg_y028.bak /tmp/lib_y028.bak; true" </dev/null
