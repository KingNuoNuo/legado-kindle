#!/bin/bash
set -e
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y026
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle $G:$D/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-worker/target/armv7-unknown-linux-gnueabihf/release/legado-worker $G:$D/legado-worker </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/mock_sources_guest.json $G:$D/data/sources.json </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/web_online_guest.sh $G:$D/web_online_guest.sh </dev/null
timeout 80 ssh $KEY -p 2222 $G "chmod +x $D/legado-kindle $D/legado-worker; sh $D/web_online_guest.sh" </dev/null
