#!/bin/bash
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y028
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -f /mnt/us/fonts/FontA.ttf /mnt/us/fonts/FontB.ttf /mnt/us/fonts/FontC.ttf /mnt/us/fonts/FontD.ttf /mnt/us/fonts/FontE.ttf /mnt/us/fonts/思源宋体.ttf; cp $D/data/config.json /tmp/cfg_y028.bak; cp $D/data/library.json /tmp/lib_y028.bak; mkdir -p /mnt/us/fonts; cp /usr/java/lib/fonts/STHeitiMedium.ttf /mnt/us/fonts/FontA.ttf; cp /usr/java/lib/fonts/STHeitiMedium.ttf /mnt/us/fonts/FontB.ttf; cp /usr/java/lib/fonts/STHeitiMedium.ttf /mnt/us/fonts/FontC.ttf; cp /usr/java/lib/fonts/STHeitiMedium.ttf /mnt/us/fonts/FontD.ttf; cp /usr/java/lib/fonts/STHeitiMedium.ttf /mnt/us/fonts/FontE.ttf; cp /usr/java/lib/fonts/STHeitiMedium.ttf /mnt/us/fonts/思源宋体.ttf; ls /mnt/us/fonts; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle $G:$D/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf $G:$D/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/n25_script.txt $G:$D/n25_script.txt </dev/null
timeout 80 ssh $KEY -p 2222 $G "chmod +x $D/legado-kindle; cd $D; ./legado-kindle --data $D/data --script $D/n25_script.txt > n25.log 2>&1; echo rc=\$?; true" </dev/null
echo "---LOG---"
timeout 20 ssh $KEY -p 2222 $G "grep -a -E 'script |fb update|error|panic|boot:|font' $D/n25.log | tail -80" </dev/null
timeout 25 ssh $KEY -p 2222 $G "cd $D && tar czf - n25_*.pgm 2>/dev/null" > /home/jinyu/n25shots.tgz
ls -l /home/jinyu/n25shots.tgz
timeout 20 scp -O -q $KEY -P 2222 $G:$D/data/config.json /home/jinyu/y028_cfg_after.json </dev/null || true
timeout 20 ssh $KEY -p 2222 $G "rm -f /mnt/us/fonts/FontA.ttf /mnt/us/fonts/FontB.ttf /mnt/us/fonts/FontC.ttf /mnt/us/fonts/FontD.ttf /mnt/us/fonts/FontE.ttf /mnt/us/fonts/思源宋体.ttf $D/n25_*.pgm $D/n25_script.txt; cp /tmp/cfg_y028.bak $D/data/config.json; cp /tmp/lib_y028.bak $D/data/library.json; rm -f /tmp/cfg_y028.bak /tmp/lib_y028.bak; true" </dev/null
