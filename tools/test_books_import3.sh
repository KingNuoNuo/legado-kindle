#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
timeout 90 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; echo ===EPUB===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/books/sample.epub 2>&1; echo rc=$?; echo ===TXT===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/books/sample.txt 2>&1; echo ===HTML===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/y023/data/inbox/rich.html 2>&1; echo rc=$?; echo ===GBK===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/y023/data/inbox/gbk.txt 2>&1; echo ===RICH===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/y023/data/inbox/rich.txt 2>&1; echo ===TITLES===; for d in /mnt/us/y023/data/books/*; do echo MARK:$d; grep -o "\"title\":\"[^\"]*\"" $d/chapters.json; done; echo ===LIBHEAD===; grep -E "\"title\"|\"author\"|\"format\"|\"chapter_count\"" /mnt/us/y023/data/library.json' </dev/null 2>&1 | tail -80
