#!/bin/sh
echo ===DIR===
ls -la /sys/class/misc/frontlight/ 2>&1
ls -la /sys/devices/virtual/misc/frontlight/ 2>&1
for f in /sys/class/misc/frontlight/*; do
  [ -f "$f" ] || continue
  printf "%s: " "$(basename $f)"
  if [ -r "$f" ]; then cat "$f" 2>/dev/null | head -c 200; echo; else echo "(unreadable)"; fi
done
echo ===DRIVER===
ls -la /sys/bus/platform/drivers/ 2>/dev/null | grep -i -E "light|led|front" | head
find /sys/devices -iname '*frontlight*' -o -iname '*front_light*' 2>/dev/null | head -20
echo ===LIPC_HELP===
lipc-get-prop com.lab126.powerd flIntensity 2>&1
echo ===PROP_LIST===
strings /usr/lib/libpowerd.so 2>/dev/null | grep -i -E "flIntensity|flWarmth|frontlight|brightness" | head -30
