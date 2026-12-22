#!/bin/sh
LOG=/mnt/us/legado-kindle/legado.log
now() { cut -d' ' -f1 /proc/uptime; }
for p in $(ps -ef | grep -E "legado-kindle-run|legado-worker-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep -E "packages/legado-kindle/app/run.sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
usleep 400000
echo "=== PROF_LAUNCH_0315 ===" >> "$LOG"
t0=$(now)
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/launch0315.out 2>&1 </dev/null &
i=0
t1=""
t2=""
while [ $i -lt 300 ]; do
  tailn=$(tail -n 40 "$LOG" 2>/dev/null)
  if [ -z "$t1" ] && echo "$tailn" | grep -q "legado-kindle started"; then t1=$(now); fi
  if echo "$tailn" | grep -q "boot: present"; then t2=$(now); break; fi
  usleep 20000
  i=$((i+1))
done
awk -v a="$t0" -v b="$t1" -v c="$t2" 'BEGIN{printf "LAUNCH_TIME started=%.2fs frame=%.2fs\n", b-a, c-a}'
echo "== logs =="
tail -12 "$LOG" | cut -c1-200
echo "== ps =="
ps -ef | grep -E "legado-kindle-run|legado-kindle/app/run.sh" | grep -v grep | head -3
