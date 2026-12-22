#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
timeout 60 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; t0=$(date +%s); /mnt/us/y023/legado-kindle --data /mnt/us/y023/data --import "/mnt/us/y023/data/inbox/极品公子 (烽火戏诸侯).epub" 2>&1; echo "rc=$? seconds=$(( $(date +%s) - t0 ))"; F=$(ls -t /mnt/us/y023/data/books/*/chapters.json | head -1); echo "chapters=$(grep -o "\"title\":\"[^\"]*\"" "$F" | wc -l)"; ls -l "$F"; grep -o "\"title\":\"[^\"]*\"" "$F" | head -2; grep -o "\"title\":\"[^\"]*\"" "$F" | tail -2' </dev/null 2>&1 | tail -20
