#!/bin/sh
for d in /sys/class/leds/*; do
  echo "== $d =="
  ls -l "$d" 2>/dev/null | head -20
  for f in brightness max_brightness trigger; do
    printf '%s=' "$f"
    cat "$d/$f" 2>&1
  done
done
for d in /sys/class/backlight/*; do
  echo "== $d =="
  ls "$d" 2>/dev/null
  for f in brightness max_brightness actual_brightness; do
    printf '%s=' "$f"
    cat "$d/$f" 2>&1
  done
done
echo ===LIPC-PROBE===
which lipc-probe lipc-get-prop lipc-set-prop 2>/dev/null
lipc-probe -l 2>&1 | head -30
echo ===POWERD_PROPS===
lipc-get-prop -l com.lab126.powerd 2>&1 | head -60
