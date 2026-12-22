#!/bin/sh
echo ===USAGE===
lipc-probe -h 2>&1 | head -30
echo ===LIBS===
ls -l /usr/bin/powerd /usr/sbin/powerd 2>/dev/null
echo ===STRINGS===
for p in /usr/bin/powerd /usr/sbin/powerd /usr/lib/libpowerd*.so* /usr/lib/powerd*.so*; do
  [ -f "$p" ] || continue
  echo "-- $p"
  strings "$p" 2>/dev/null | grep -i -E 'flWarm|warm|amber|temperature|color temp|frontlight|flMax|flIntensity|brightness' | sort -u | head -50
done
echo ===SYSFS===
for d in /sys/class/backlight/*; do
  echo "-- $d"
  readlink -f "$d/device" 2>/dev/null
  cat "$d/device/uevent" 2>/dev/null | head -10
done
echo ===LIPC_PUBLISHERS===
lipc-probe -l 2>/dev/null | grep -i -E 'power|light|display|led|bright|warm|color|night' | head -30
echo ===PROPS_STRINGS===
grep -R -a -o -E 'fl[A-Z][A-Za-z]+' /usr/bin/powerd /usr/sbin/powerd /usr/lib/libpowerd*.so* 2>/dev/null | sort -u | head -60
