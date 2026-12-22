cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 10 ssh $KEY -p 2222 root@127.0.0.1 'echo X_CONF:; head -30 /etc/upstart/x.conf; echo STOP_X:; initctl stop x 2>&1; sleep 2; ps | grep -E "Xorg|x_monitor|lab126_gui" | grep -v grep || echo NO_XORG; echo FTSIRQ:; grep fts_ts /proc/interrupts' 2>&1 | tail -30
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'rm -f /tmp/evout.txt; nohup timeout 8 /tmp/evtest /dev/input/event1 > /tmp/evout.txt 2>&1 </dev/null & echo EVTEST_STARTED' 2>&1 | tail -1
sleep 1
python3 scripts/eink-qmp.py --machine pw186 tap 250 300 --hold 0.15 >/dev/null 2>&1
sleep 1
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'echo EVENTS:; head -25 /tmp/evout.txt; echo FTSIRQ:; grep fts_ts /proc/interrupts' 2>&1 | tail -28