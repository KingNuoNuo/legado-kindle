#!/bin/sh
cp -f /tmp/config-pre0327.bak /mnt/us/legado-kindle/config.json
cp -f /tmp/library-pre0327.bak /mnt/us/legado-kindle/library.json
rm -f /mnt/us/legado-kindle/v0327-*.pgm /tmp/script_hf_0327.txt /tmp/real_test0327.sh /tmp/rt0327.out /tmp/deploy0327.sh
echo ==== RESTORED ====
grep -E 'font_path|show_header|show_footer' /mnt/us/legado-kindle/config.json
md5sum /mnt/us/legado-kindle/config.json /tmp/config-pre0327.bak /mnt/us/legado-kindle/library.json /tmp/library-pre0327.bak 2>&1
rm -f /tmp/config-pre0327.bak /tmp/library-pre0327.bak
echo ==== STATE ====
ps -ef | grep -E 'awesome|legado-kindle-run|legado-worker-run' | grep -v grep | cut -c1-110 | head -5
echo marker=$(cat /tmp/legado-kindle-active 2>/dev/null || echo none)
/mnt/us/legado-kindle/legado-kindle --version 2>&1
lipc-set-prop com.lab126.powerd preventScreenSaver 0 2>/dev/null || true
