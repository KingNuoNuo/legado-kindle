#!/bin/sh
echo ===FL_PROPS_IN_POWERD===
grep -a -o -E "fl[A-Z][A-Za-z]{2,24}" /usr/bin/powerd 2>/dev/null | sort -u | head -60
echo ===AMBER===
grep -a -o -E "[A-Za-z]{0,20}([Aa]mber|[Ww]arm)[A-Za-z]{0,20}" /usr/bin/powerd 2>/dev/null | sort -u | head -50
echo ===CANDIDATE_LIPC===
for prop in flAmberIntensity flAmber flWarmIntensity flWarmth flColorTemp flTemperature flWarm flMinIntensity flMaxIntensity flIntensity; do
  v=$(lipc-get-prop com.lab126.powerd $prop 2>&1)
  case "$v" in *failed*) ;; *) echo "$prop = $v";; esac
done
