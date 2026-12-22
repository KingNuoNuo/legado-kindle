#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
pgrep -f mock_source_server.py >/dev/null || (nohup python3 /home/jinyu/mock_source_server.py >/tmp/mock_server.log 2>&1 </dev/null &)
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'pkill -x legado-kindle 2>/dev/null; pkill -x legado-worker 2>/dev/null; rm -f /mnt/us/y023/live.log' </dev/null 2>&1 | tail -2
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us/y023; nohup ./legado-kindle --data /mnt/us/y023/data > /mnt/us/y023/live.log 2>&1 </dev/null & echo started' </dev/null 2>&1 | tail -2
sleep 3
# nav -> Search
python3 scripts/eink-qmp.py --machine pw186 tap 381 1610 >/dev/null 2>&1; sleep 1
# type 测试 + search
for xy in "348 743" "318 411" "264 577" "760 577" "930 411" "346 271"; do set -- $xy; python3 scripts/eink-qmp.py --machine pw186 tap $1 $2 >/dev/null 2>&1; sleep 0.35; done
python3 scripts/eink-qmp.py --machine pw186 tap 1098 909 >/dev/null 2>&1
sleep 0.4
echo "=== immediately after search tap (should show loading, worker spawned) ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'tail -12 /mnt/us/y023/live.log | cut -c1-180; echo ---PS---; ps | grep legado | grep -v grep' </dev/null 2>&1
sleep 3
echo "=== after worker completion ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'tail -25 /mnt/us/y023/live.log | cut -c1-200' </dev/null 2>&1
# tap first result, wait, then inspect log
python3 scripts/eink-qmp.py --machine pw186 tap 400 200 >/dev/null 2>&1; sleep 1.5
python3 scripts/eink-qmp.py --machine pw186 tap 280 1430 >/dev/null 2>&1; sleep 3
echo "=== after open book tap ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'tail -30 /mnt/us/y023/live.log | cut -c1-200; echo ---PS---; ps | grep legado | grep -v grep' </dev/null 2>&1
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'pkill -x legado-kindle 2>/dev/null; sleep 1; pkill -x legado-worker 2>/dev/null; ps | grep legado | grep -v grep | head -3; echo CLEANED' </dev/null 2>&1