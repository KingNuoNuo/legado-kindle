#!/bin/sh
cp -f /tmp/config-pre0326.bak /mnt/us/legado-kindle/config.json
cp -f /tmp/library-pre0326.bak /mnt/us/legado-kindle/library.json
rm -f /mnt/us/legado-kindle/v0326-*.pgm /tmp/script_perf_0326.txt /tmp/real_perf0326.sh /tmp/rt0326.out /tmp/rt0326b.out /tmp/script_shelf0326.txt /tmp/run_shelf0326.sh /tmp/deploy0326.sh
echo ==== RESTORED ====
grep -E 'font_path|shelf_style' /mnt/us/legado-kindle/config.json
md5sum /mnt/us/legado-kindle/config.json /tmp/config-pre0326.bak /mnt/us/legado-kindle/library.json /tmp/library-pre0326.bak 2>&1
rm -f /tmp/config-pre0326.bak /tmp/library-pre0326.bak
echo ==== STATE ====
ps -ef | grep -E 'awesome|legado-kindle-run|legado-worker-run' | grep -v grep | cut -c1-110 | head -5
echo marker=$(cat /tmp/legado-kindle-active 2>/dev/null || echo none)
/mnt/us/legado-kindle/legado-kindle --version 2>&1
lipc-set-prop com.lab126.powerd preventScreenSaver 0 2>/dev/null || true
