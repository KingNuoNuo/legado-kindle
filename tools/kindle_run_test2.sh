#!/bin/sh
echo "BEFORE_X=$(pidof Xorg) BEFORE_FW=$(initctl status framework 2>&1 | head -1) BEFORE_AWESOME=$(pidof awesome)"
cat /tmp/realtest-script.txt
rm -f /mnt/us/legado-kindle/legado.log /mnt/us/legado-kindle/shot-*.pgm /tmp/real-run.out
LEGADO_EXTRA_ARGS="--script /tmp/realtest-script.txt" nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/real-run.out 2>&1 </dev/null &
i=0
while [ $i -lt 60 ]; do
  if grep -q "exit rc=" /mnt/us/legado-kindle/legado.log 2>/dev/null; then break; fi
  sleep 1
  i=$((i+1))
done
echo "WAITED=$i"
echo "== LOG =="
cat /mnt/us/legado-kindle/legado.log 2>/dev/null
echo "== OUT =="
cat /tmp/real-run.out 2>/dev/null
sleep 1
echo "AFTER_X=$(pidof Xorg) AFTER_FW=$(initctl status framework 2>&1 | head -1) AFTER_AWESOME=$(pidof awesome)"
lipc-get-prop com.lab126.appmgrd activeApp 2>&1
ls -l /mnt/us/legado-kindle/shot-*.pgm 2>&1
