#!/bin/bash
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y028
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; cp $D/data/config.json /tmp/cfg_y028.bak; cp $D/data/library.json /tmp/lib_y028.bak; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle $G:$D/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf $G:$D/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/n27_script.txt $G:$D/n27_script.txt </dev/null
timeout 70 ssh $KEY -p 2222 $G "chmod +x $D/legado-kindle; cd $D; ./legado-kindle --data $D/data --script $D/n27_script.txt > n27.log 2>&1; echo rc=\$?; true" </dev/null
echo "---LOG---"
timeout 20 ssh $KEY -p 2222 $G "grep -a -E 'script |fb update|error|panic|boot:' $D/n27.log | tail -90" </dev/null
timeout 25 ssh $KEY -p 2222 $G "cd $D && tar czf - n27_*.pgm 2>/dev/null" > /home/jinyu/n27shots.tgz
ls -l /home/jinyu/n27shots.tgz
timeout 20 ssh $KEY -p 2222 $G "rm -f $D/n27_*.pgm $D/n27_script.txt; cp /tmp/cfg_y028.bak $D/data/config.json; cp /tmp/lib_y028.bak $D/data/library.json; rm -f /tmp/cfg_y028.bak /tmp/lib_y028.bak; true" </dev/null
