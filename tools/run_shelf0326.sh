#!/bin/sh
LEGADO_EXTRA_ARGS="--script /tmp/script_shelf0326.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/rt0326b.out 2>&1
echo rc=$?
ls -l /mnt/us/legado-kindle/v0326-shelf.pgm 2>/dev/null
