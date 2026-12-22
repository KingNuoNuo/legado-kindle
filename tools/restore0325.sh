#!/bin/sh
cp -f /tmp/config-pre0325.bak /mnt/us/legado-kindle/config.json
cp -f /tmp/library-pre0325.bak /mnt/us/legado-kindle/library.json
rm -f /mnt/us/legado-kindle/v0325-*.pgm /tmp/script_font_0325.txt /tmp/real_test0325.sh /tmp/rt0325.out /tmp/deploy0325.sh
echo ==== RESTORED CFG ====
grep -E 'font_path|font_family' /mnt/us/legado-kindle/config.json
md5sum /mnt/us/legado-kindle/config.json /tmp/config-pre0325.bak /mnt/us/legado-kindle/library.json /tmp/library-pre0325.bak 2>&1
rm -f /tmp/config-pre0325.bak /tmp/library-pre0325.bak
echo ==== STATE ====
ps -ef | grep -E 'awesome|legado-kindle-run|legado-worker-run' | grep -v grep | cut -c1-110 | head -5
echo marker=$(cat /tmp/legado-kindle-active 2>/dev/null || echo none)
lipc-set-prop com.lab126.powerd preventScreenSaver 0 2>/dev/null || true
