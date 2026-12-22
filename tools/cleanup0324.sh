#!/bin/sh
LOG=/mnt/us/legado-kindle/legado.log
L=$(grep -n 'script tap 900,614' "$LOG" | tail -1 | cut -d: -f1)
echo "==== RESCAN LOG AROUND line $L ===="
sed -n "$((L-4)),$((L+2))p" "$LOG" | cut -c1-190
rm -f /mnt/us/legado-kindle/v0324-*.pgm /tmp/script_real_0324.txt /tmp/real_test0324.sh /tmp/probe_freeze.sh /tmp/probe_lib.sh /tmp/log_probe.sh /tmp/deploy0324.sh /tmp/config-pre0324.bak /tmp/library-pre0324.bak
echo "==== STATE ===="
ps -ef | grep -E 'awesome|legado-kindle-run|legado-worker-run' | grep -v grep | cut -c1-120 | head -6
echo "marker=$(cat /tmp/legado-kindle-active 2>/dev/null || echo none)"
/mnt/us/legado-kindle/legado-kindle --version 2>&1
