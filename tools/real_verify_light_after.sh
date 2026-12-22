#!/bin/sh
echo "flNow=$(lipc-get-prop com.lab126.powerd flIntensity)"
grep -E "brightness|dither_v2|grayscale_256" /mnt/us/legado-kindle/config.json
grep -a "legado-kindle started" /mnt/us/legado-kindle/legado.log | tail -2
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -3
