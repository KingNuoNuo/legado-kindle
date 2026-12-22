#!/bin/sh
echo "flIntensity=$(lipc-get-prop com.lab126.powerd flIntensity 2>&1)"
echo "flMaxIntensity=$(lipc-get-prop com.lab126.powerd flMaxIntensity 2>&1)"
for p in powerd; do
  pid=$(pidof $p 2>/dev/null | awk '{print $1}')
  [ -n "$pid" ] && echo "$p pid=$pid exe=$(readlink /proc/$pid/exe 2>/dev/null)"
done
echo ===LIST_LIPC_PROPS===
for pub in com.lab126.powerd com.lab126.pillow com.lab126.system; do
  for prop in flIntensity flMaxIntensity flMinIntensity flWarmth flWarmIntensity flMaxWarmth frontlightFrontlight brightness; do
    v=$(lipc-get-prop $pub $prop 2>&1)
    case "$v" in *failed*|*NoSuch*) ;; *) echo "$pub $prop = $v";; esac
  done
done
echo ===POWERD_STRINGS===
P=$(readlink /proc/$(pidof powerd | awk '{print $1}')/exe 2>/dev/null)
[ -n "$P" ] && strings "$P" 2>/dev/null | grep -i -E "^fl[A-Z]|frontlight|warmth|warm" | sort -u | head -40
echo ===LUA_FILES===
grep -R -l "flIntensity" /etc /usr/share /var/local 2>/dev/null | head -10
