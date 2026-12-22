#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 20 systemctl is-active eink-pw186 2>/dev/null || true
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle root@127.0.0.1:/tmp/legado-022 2>&1 | tail -2
timeout 90 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /tmp/legado-022; time /tmp/legado-022 --data /mnt/us/legado-kindle --render-pgm /tmp/ui022.pgm > /tmp/log022 2>&1; echo rc=$?; tail -25 /tmp/log022; ls -l /tmp/ui022.pgm 2>&1'
