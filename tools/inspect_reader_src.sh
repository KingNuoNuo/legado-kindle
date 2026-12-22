#!/bin/bash
cd /home/jinyu/reader-ref
echo "== tree src =="
find src -maxdepth 2 -type f -name "*.rs" -printf "%s %p\n" | sort -rn | head -80
echo "== dirs =="
find src -maxdepth 2 -type d | sort
echo "== lib.rs =="
head -80 src/lib.rs 2>/dev/null
echo "== Cargo.toml =="
sed -n '1,110p' Cargo.toml
