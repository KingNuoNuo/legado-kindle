#!/bin/sh
cat /mnt/us/legado-kindle/library.json | base64
echo ---FILES---
for f in /mnt/us/books/*; do basename "$f"; done | base64
echo ---SCANLOG---
tail -30 /mnt/us/legado-kindle/legado.log | cut -c1-180
