#!/bin/sh
LOG=/mnt/us/legado-kindle/legado.log
cp /mnt/us/legado-kindle/config.json /tmp/config-refresh0322.bak 2>/dev/null || true
cp /mnt/us/legado-kindle/library.json /tmp/library-refresh0322.bak 2>/dev/null || true
N=$(wc -l < "$LOG" 2>/dev/null || echo 0)
LEGADO_EXTRA_ARGS="--script /tmp/script_real_0322.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/real0322.out 2>&1
RC=$?
echo "run_rc=$RC"
echo "==== NEW LOG ===="
tail -n +$((N+1)) "$LOG" 2>/dev/null | grep -a -E "legado-kindle started|fb update" | tail -50
echo "==== ERR OUT ===="
tail -6 /tmp/real0322.out
echo "==== PROCS ===="
ps -ef | grep -E "legado-kindle-run|legado-worker-run" | grep -v grep | head -5
