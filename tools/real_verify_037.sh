#!/bin/sh
grep -a "legado-kindle started" /mnt/us/legado-kindle/legado.log | tail -2
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -3
/tmp/legado-kindle-run --version
cat /mnt/us/legado-kindle/config.json
ps -ef | grep "[y]uedu-eink-run" | head -1
