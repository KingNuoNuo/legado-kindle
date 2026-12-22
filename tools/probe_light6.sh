#!/bin/sh
echo ===CANDIDATES===
for pub in com.lab126.powerd com.lab126.frontlight; do
  for prop in amberIntensity amberLevel currentAmberLevel flAmberIntensity flAmberLevel flWarmth flWarmLevel warmIntensity warmth frontlightIntensity flAuto flStartup flStateChanged; do
    v=$(lipc-get-prop $pub $prop 2>&1)
    case "$v" in *failed*) ;; *) echo "$pub $prop = $v";; esac
  done
done
echo ===AMBER_STRING_CONTEXT===
grep -a -o -E ".{0,60}currentAmberLevel.{0,60}" /usr/bin/powerd 2>/dev/null | head -3
grep -a -o -E ".{0,60}setCurrentAmberLevelAsync.{0,80}" /usr/bin/powerd 2>/dev/null | head -3
echo ===FILES===
ls /usr/lib/ 2>/dev/null | grep -i -E "light|led|amber" | head
find /usr/bin /usr/lib -maxdepth 1 -iname "*light*" -o -iname "*amber*" 2>/dev/null | head
