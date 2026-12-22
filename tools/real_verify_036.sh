#!/bin/sh
grep -a "legado-kindle started" /mnt/us/legado-kindle/legado.log | tail -2
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -3
ps -ef | grep -E "[y]uedu-eink-run" | head -2
/tmp/legado-kindle-run --version
