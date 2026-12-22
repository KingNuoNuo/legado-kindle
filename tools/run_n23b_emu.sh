#!/bin/bash
set -e
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y028
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; cp $D/data/config.json /tmp/cfg_y028.bak; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle $G:$D/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/n23b_script.txt $G:$D/n23b_script.txt </dev/null
timeout 45 ssh $KEY -p 2222 $G "chmod +x $D/legado-kindle; cd $D; ./legado-kindle --data $D/data --script $D/n23b_script.txt > n23b.log 2>&1; echo rc=\$?; echo ---LOG---; grep -a -E 'script |fb update|quit|timing' n23b.log; true" </dev/null
timeout 25 ssh $KEY -p 2222 $G "cp /tmp/cfg_y028.bak $D/data/config.json; tar czf - -C $D grid23.pgm exitdlg23.pgm 2>/dev/null" > /home/jinyu/n23bshots.tgz
ls -l /home/jinyu/n23bshots.tgz
