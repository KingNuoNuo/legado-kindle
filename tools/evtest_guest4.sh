cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'rm -f /tmp/ev0.txt /tmp/ev1.txt /tmp/ev2.txt; nohup timeout 12 /tmp/evtest /dev/input/event0 > /tmp/ev0.txt 2>&1 </dev/null & nohup timeout 12 /tmp/evtest /dev/input/event1 > /tmp/ev1.txt 2>&1 </dev/null & nohup timeout 12 /tmp/evtest /dev/input/event2 > /tmp/ev2.txt 2>&1 </dev/null & echo STARTED' 2>&1 | tail -2
sleep 1
python3 scripts/eink-qmp.py --machine pw186 tap 250 300 --hold 0.4 2>&1 | tail -8
sleep 2
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'for f in 0 1 2; do echo EV$f:; cat /tmp/ev$f.txt; done' 2>&1 | tail -50