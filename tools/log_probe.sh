#!/bin/sh
date +%s
grep -n '^=== ' /mnt/us/legado-kindle/legado.log | tail -4
L=$(grep -n '^=== ' /mnt/us/legado-kindle/legado.log | tail -1 | cut -d: -f1)
sed -n "${L},\$p" /mnt/us/legado-kindle/legado.log | grep -a -E 'start|boot|script|tap |fb update|timing|error|panic|scan|import|press' | tail -90 | cut -c1-190
