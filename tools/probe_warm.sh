#!/bin/sh
for p in flIntensity flMaxIntensity flWarmth flMaxWarmth flWarmIntensity flMaxWarmIntensity flWarm flCoolIntensity flCool colorTemperature flColorTemperature flWarmMinIntensity; do
  printf '%s=' "$p"
  lipc-get-prop com.lab126.powerd "$p" 2>&1
done
echo ===LEDS===
ls /sys/class/leds 2>/dev/null
echo ===BACKLIGHT===
ls /sys/class/backlight 2>/dev/null
echo ===STRINGS===
for p in /usr/bin/powerd /usr/sbin/powerd /usr/bin/lipc-set-prop; do
  [ -f "$p" ] && strings "$p" 2>/dev/null | grep -i -E 'flWarm|warmth|flIntensity|flMax' | sort -u | head -20
done
