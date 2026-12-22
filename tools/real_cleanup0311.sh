#!/bin/sh
cp -f /tmp/library-realqb.bak /mnt/us/legado-kindle/library.json
rm -f /mnt/us/yuedo-eink/qb*.pgm 2>/dev/null || true
rm -f /mnt/us/legado-kindle/qb*.pgm /tmp/script_real_qb.txt /tmp/run_real_qb.sh /tmp/config-realqb.bak /tmp/library-realqb.bak
echo CLEAN_OK
