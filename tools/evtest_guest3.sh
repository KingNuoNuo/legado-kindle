cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'ls -l /tmp/evtest; rm -f /tmp/evout.txt; nohup timeout 10 /tmp/evtest /dev/input/event1 > /tmp/evout.txt 2>&1 </dev/null & echo PID=$!; sleep 1; ls -l /tmp/evout.txt; head -3 /tmp/evout.txt' 2>&1 | tail -6
python3 scripts/eink-qmp.py --machine pw186 tap 250 300 2>&1 | tail -1
sleep 2
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'echo OUT:; cat /tmp/evout.txt' 2>&1 | tail -40