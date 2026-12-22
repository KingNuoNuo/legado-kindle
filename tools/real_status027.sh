#!/bin/sh
ps -ef | grep -E "legado-kindle-run|legado-worker-run|packages/legado-kindle/app/run" | grep -v grep | head -8
echo ---LOG---
tail -6 /mnt/us/legado-kindle/legado.log | cut -c1-200
