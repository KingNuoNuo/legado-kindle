#!/bin/sh
LOG=/mnt/us/legado-kindle/legado.log
N=$(wc -l < "$LOG" 2>/dev/null || echo 0)
rm -f /mnt/us/legado-kindle/v0324-*.pgm
LEGADO_EXTRA_ARGS="--script /tmp/script_real_0324.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/rt0324.out 2>&1
RC=$?
echo "run_rc=$RC"
echo "==== NEW LOG ===="
tail -n +$((N+1)) "$LOG" 2>/dev/null | grep -a -E "legado-kindle started|fb update|script |import update|exit rc|quit|error|panic" | tail -90
echo "==== ERR OUT ===="
tail -5 /tmp/rt0324.out
echo "==== STATE ===="
ps -ef | grep -E "legado-kindle-run|legado-worker-run" | grep -v grep | head -5
echo "marker: $(cat /tmp/legado-kindle-active 2>/dev/null || echo none)"
md5sum /mnt/us/legado-kindle/config.json /tmp/config-pre0324.bak /mnt/us/legado-kindle/library.json /tmp/library-pre0324.bak 2>&1
ls -l /mnt/us/legado-kindle/v0324-*.pgm 2>/dev/null
lipc-set-prop com.lab126.powerd preventScreenSaver 0 2>/dev/null || true
