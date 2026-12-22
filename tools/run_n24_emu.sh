#!/bin/bash
set -e
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y028
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -f /mnt/us/books/libui_*; cp $D/data/library.json /tmp/lib_y028.bak; cp $D/data/config.json /tmp/cfg_y028.bak; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle $G:$D/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf $G:$D/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/n24_script.txt $G:$D/n24_script.txt </dev/null
rm -rf /home/jinyu/n24files && mkdir -p /home/jinyu/n24files && tar xzf /home/jinyu/n24files.tgz -C /home/jinyu/n24files
( timeout 75 ssh $KEY -p 2222 $G "chmod +x $D/legado-kindle; cd $D; ./legado-kindle --data $D/data --script $D/n24_script.txt > n24.log 2>&1" </dev/null ) &
APPPID=$!
sleep 3
scp -O -q $KEY -P 2222 /home/jinyu/n24files/libui_* $G:/mnt/us/books/ </dev/null
wait $APPPID || true
echo "---LOG---"
timeout 20 ssh $KEY -p 2222 $G "grep -a -E 'script |fb update|import update|boot:|error|panic' $D/n24.log | tail -110" </dev/null
timeout 25 ssh $KEY -p 2222 $G "tar czf - -C $D n24_*.pgm 2>/dev/null" > /home/jinyu/n24shots.tgz
ls -l /home/jinyu/n24shots.tgz
timeout 20 ssh $KEY -p 2222 $G "rm -f /mnt/us/books/libui_* $D/n24_*.pgm; cp /tmp/lib_y028.bak $D/data/library.json; cp /tmp/cfg_y028.bak $D/data/config.json; rm -f /tmp/lib_y028.bak /tmp/cfg_y028.bak; true" </dev/null
