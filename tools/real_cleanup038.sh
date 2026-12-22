#!/bin/sh
cp -f /tmp/library-realTB.bak /mnt/us/legado-kindle/library.json
rm -f /tmp/rv1-reader.pgm /tmp/rv2-marked.pgm /tmp/rv3-toc.pgm /tmp/rv4-layout.pgm /tmp/rv5-bright.pgm /tmp/rv6-menu.pgm /tmp/rv7-shelf.pgm
rm -f /tmp/script_real_tb.txt /tmp/run_real_tb.sh /tmp/config-realTB.bak /tmp/library-realTB.bak
df /tmp | tail -1
echo CLEAN_OK
