#!/bin/sh
echo ===WHICH===
which lipc-set-prop lipc-get-prop 2>/dev/null
echo ===LIPC===
lipc-get-prop com.lab126.powerd flIntensity 2>&1
lipc-get-prop com.lab126.powerd flWarmth 2>&1
lipc-get-prop com.lab126.powerd flBrightness 2>&1
echo ===LEDS===
ls /sys/class/leds/ 2>/dev/null
for d in /sys/class/leds/*; do
  [ -d "$d" ] || continue
  echo "-- $d"
  for f in brightness max_brightness trigger; do
    [ -r "$d/$f" ] && printf "%s=" "$f" && cat "$d/$f" 2>/dev/null
  done
done
echo ===SYSFS_SEARCH===
find /sys -maxdepth 4 -iname '*bright*' -o -iname '*frontlight*' 2>/dev/null | head -20
echo ===POWERD_PROPS===
lipc-get-prop com.lab126.powerd 2>&1 | head -5
ls /etc/upstart/ 2>/dev/null | grep -i -E "light|power" | head
