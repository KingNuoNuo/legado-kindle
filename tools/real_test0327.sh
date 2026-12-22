#!/bin/sh
LOG=/mnt/us/legado-kindle/legado.log
N=$(wc -l < "$LOG" 2>/dev/null || echo 0)
rm -f /mnt/us/legado-kindle/v0327-*.pgm
echo "now=$(date '+%H:%M %Z %z') bt=$(lipc-get-prop com.lab126.btfd BTstate 2>&1) wifi=$(cat /sys/class/net/wlan0/operstate 2>/dev/null) batt=$(cat /sys/class/power_supply/bd71827_bat/capacity 2>/dev/null)"
LEGADO_EXTRA_ARGS="--script /tmp/script_hf_0327.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/rt0327.out 2>&1
RC=$?
echo "run_rc=$RC"
echo "==== NEW LOG ===="
tail -n +$((N+1)) "$LOG" 2>/dev/null | grep -a -E "fb update|timing |script |exit rc|error|panic" | tail -90
echo "==== STATE ===="
ps -ef | grep -E "legado-kindle-run|legado-worker-run" | grep -v grep | head -3
echo "marker: $(cat /tmp/legado-kindle-active 2>/dev/null || echo none)"
ls -l /mnt/us/legado-kindle/v0327-*.pgm 2>/dev/null
