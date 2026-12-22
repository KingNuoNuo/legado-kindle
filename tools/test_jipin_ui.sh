#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
cat > /home/jinyu/scriptJ.txt <<'EOF'
wait 400
dump /mnt/us/y023/jp1-shelf.pgm
tap 192 600
wait 2200
dump /mnt/us/y023/jp2-reader.pgm
tap 1100 800
wait 900
dump /mnt/us/y023/jp3-page2.pgm
tap 636 800
wait 600
dump /mnt/us/y023/jp4-menu.pgm
tap 300 1030
wait 1000
dump /mnt/us/y023/jp5-toc.pgm
tap 660 1430
wait 700
dump /mnt/us/y023/jp6-toc2.pgm
tap 600 200
wait 1200
dump /mnt/us/y023/jp7-ch1.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -f /mnt/us/y023/jp*.pgm; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 /home/jinyu/scriptJ.txt root@127.0.0.1:/mnt/us/y023/scriptJ.txt </dev/null
timeout 150 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/scriptJ.txt > /mnt/us/y023/runJ.log 2>&1; echo rc=$?; ls -l jp*.pgm; echo ===TIMING===; grep -a "timing" runJ.log | tail -12; echo ===ERR===; grep -a -i -E "panic|error|failed" runJ.log | head -5' </dev/null 2>&1 | tail -30
timeout 60 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/jp1-shelf.pgm root@127.0.0.1:/mnt/us/y023/jp2-reader.pgm root@127.0.0.1:/mnt/us/y023/jp3-page2.pgm root@127.0.0.1:/mnt/us/y023/jp4-menu.pgm root@127.0.0.1:/mnt/us/y023/jp5-toc.pgm root@127.0.0.1:/mnt/us/y023/jp6-toc2.pgm root@127.0.0.1:/mnt/us/y023/jp7-ch1.pgm /home/jinyu/ </dev/null 2>&1 | tail -1
ls -l /home/jinyu/jp*.pgm
