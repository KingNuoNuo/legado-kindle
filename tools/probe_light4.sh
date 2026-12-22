#!/bin/sh
echo "flIntensity=$(lipc-get-prop com.lab126.powerd flIntensity 2>&1)"
echo "flMaxIntensity=$(lipc-get-prop com.lab126.powerd flMaxIntensity 2>&1)"
P=$(readlink /proc/$(pidof powerd | awk '{print $1}')/exe 2>/dev/null)
echo "POWERD_EXE=$P"
[ -n "$P" ] && strings "$P" 2>/dev/null | grep -i -E "^fl[A-Z]|warmth|frontlight|flIntensity" | sort -u | head -30
for pub in com.lab126.powerd com.lab126.pillow; do
  for prop in flMinIntensity flWarmth flWarmIntensity flMaxWarmth flCoolIntensity; do
    v=$(lipc-get-prop $pub $prop 2>&1)
    case "$v" in *failed*) ;; *) echo "$pub $prop = $v";; esac
  done
done
