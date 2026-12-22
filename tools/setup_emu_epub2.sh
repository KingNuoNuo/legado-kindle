#!/bin/bash
set -e
KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
G="root@127.0.0.1"
D=/mnt/us/y026
timeout 20 ssh $KEY -p 2222 $G "pkill -9 legado-kindle 2>/dev/null; mkdir -p $D/data/inbox $D/books; true" </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle $G:$D/legado-kindle </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-worker/target/armv7-unknown-linux-gnueabihf/release/legado-worker $G:$D/legado-worker </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf $G:$D/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/cover_img_test.epub $G:$D/data/inbox/cover_img_test.epub </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/sidecar_book.txt $G:$D/data/inbox/sidecar_book.txt </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/sidecar_book.jpg $G:$D/data/inbox/sidecar_book.jpg </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/reader_script.txt $G:$D/reader_script.txt </dev/null
timeout 45 ssh $KEY -p 2222 $G "chmod +x $D/legado-kindle $D/legado-worker; cd $D; LEGADO_WEB=0 ./legado-kindle --data $D/data --script $D/reader_script.txt 2>&1 | tail -30; echo ---IMAGES---; find $D/data/books -maxdepth 3 -type f | sort; echo ---MARKERS---; grep -ao '\uFFFC' $D/data/books/*/chapters.json | wc -l" </dev/null
