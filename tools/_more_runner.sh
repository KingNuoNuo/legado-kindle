#!/bin/sh
pkill -f legado-kindle 2>/dev/null
pkill -f run.sh 2>/dev/null
sleep 1
cp /mnt/us/legado-kindle/bin/legado-kindle /tmp/legado-kindle-run
chmod 755 /tmp/legado-kindle-run
/tmp/legado-kindle-run --data /mnt/us/legado-kindle --input /dev/input/event1 --script /tmp/more_script.txt > /mnt/us/legado-kindle/logs/more_run.log 2>&1 &
SLEEP_PID=$!
sleep 14
md5sum /tmp/legado-kindle-run
ls -la /mnt/us/legado-kindle/more_popup.pgm 2>&1
tail -3 /mnt/us/legado-kindle/logs/more_run.log

