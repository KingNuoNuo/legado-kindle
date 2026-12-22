#!/bin/bash
find /home/jinyu/.cargo/registry/src -maxdepth 3 -type d -name 'fontdue-*' 2>/dev/null
D=$(find /home/jinyu/.cargo/registry/src -maxdepth 3 -type d -name 'fontdue-0.9*' 2>/dev/null | head -1)
echo "DIR=$D"
[ -n "$D" ] || exit 0
ls "$D/src"
grep -n "pub fn from_bytes" -A 80 "$D/src/font.rs" | head -120
