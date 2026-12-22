#!/bin/sh
cp -f /tmp/config-pre-lz.bak /mnt/us/legado-kindle/config.json
cp -f /tmp/library-pre-lz.bak /mnt/us/legado-kindle/library.json
rm -f /mnt/us/legado-kindle/lz*.pgm
rm -f /tmp/script_real_lz.txt /tmp/run_real_lz.sh /tmp/config-pre-lz.bak /tmp/library-pre-lz.bak
rm -f /tmp/prof-eink2 /tmp/prof-eink3 /tmp/profile_launch.sh /tmp/bench_fonts.sh /tmp/bench_lazy.sh /tmp/probe_warm*.sh /tmp/probe_amber_range.sh
echo CLEAN_OK
