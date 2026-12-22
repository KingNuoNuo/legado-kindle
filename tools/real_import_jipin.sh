#!/bin/sh
cp /mnt/us/legado-kindle/legado-kindle /tmp/legado-kindle-run
chmod +x /tmp/legado-kindle-run
t0=$(date +%s)
/tmp/legado-kindle-run --data /mnt/us/legado-kindle --import "/mnt/us/books/极品公子 (烽火戏诸侯).epub" 2>&1
rc=$?
t1=$(date +%s)
echo "import_rc=$rc seconds=$((t1-t0))"
echo ===LIB===
grep -A14 '"title": "极品公子"' /mnt/us/legado-kindle/library.json | head -16
F=$(ls -t /mnt/us/legado-kindle/books/*/chapters.json | head -1)
echo ===FILE===$F
ls -l "$F"
echo ===COUNT===
grep -o '"title":"[^"]*"' "$F" | wc -l
grep -o '"title":"[^"]*"' "$F" | head -3
grep -o '"title":"[^"]*"' "$F" | tail -2
