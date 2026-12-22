#!/bin/sh
LOG=/mnt/us/legado-kindle/legado.log
N=$(wc -l < "$LOG" 2>/dev/null || echo 0)
rm -f /mnt/us/legado-kindle/v0325-*.pgm
LEGADO_EXTRA_ARGS="--script /tmp/script_font_0325.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/rt0325.out 2>&1
RC=$?
echo "run_rc=$RC"
echo "==== NEW LOG ===="
tail -n +$((N+1)) "$LOG" 2>/dev/null | grep -a -E "legado-kindle started|fb update|script |exit rc|error|panic|font" | tail -80
echo "==== FONT CFG ===="
grep -E 'font_path|font_family' /mnt/us/legado-kindle/config.json
echo "==== STATE ===="
ps -ef | grep -E "legado-kindle-run|legado-worker-run" | grep -v grep | head -3
echo "marker: $(cat /tmp/legado-kindle-active 2>/dev/null || echo none)"
ls -l /mnt/us/legado-kindle/v0325-*.pgm 2>/dev/null
