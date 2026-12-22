#!/bin/sh
echo "== fonts =="
ls /usr/java/lib/fonts | grep -E "ST|Song|Kai|Fang"
echo "== battery =="
ls /sys/class/power_supply 2>/dev/null
for f in /sys/class/power_supply/*/capacity; do echo "$f=$(cat "$f" 2>/dev/null)"; done
echo "== log =="
tail -30 /mnt/us/legado-kindle/legado.log
echo "== ps =="
ps -ef | grep -E "legado-kindle-run|reader.lua" | grep -v grep
echo "== config =="
cat /mnt/us/legado-kindle/config.json 2>/dev/null
