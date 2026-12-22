#!/bin/sh
rm -f /mnt/us/legado-kindle/legado.log /mnt/us/legado-kindle/t-*.pgm /tmp/timing.out
LEGADO_EXTRA_ARGS="--script /tmp/kindle-timing.txt" nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/timing.out 2>&1 </dev/null &
i=0
while [ $i -lt 60 ]; do
  if grep -q "exit rc=" /mnt/us/legado-kindle/legado.log 2>/dev/null; then break; fi
  sleep 1
  i=$((i+1))
done
echo "WAITED=$i"
cat /mnt/us/legado-kindle/legado.log
echo "== out =="
cat /tmp/timing.out 2>/dev/null
echo "== library =="
cat /mnt/us/legado-kindle/library.json
echo "== config =="
cat /mnt/us/legado-kindle/config.json 2>/dev/null
