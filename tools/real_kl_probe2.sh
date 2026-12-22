echo "=== REAL documents names ==="
ls /mnt/us/documents | cat -v | head -30
echo "=== REAL 开源阅读.sh? ==="
for f in /mnt/us/documents/*.sh; do echo "FILE: $f"; head -c 400 "$f"; echo; echo "---"; done
echo "=== REAL ext kindle-legado ==="
cat /mnt/us/extensions/kindle-legado/config.xml 2>/dev/null | head -20; echo; cat /mnt/us/extensions/kindle-legado/menu.json 2>/dev/null | head -20
echo "=== REAL data ==="
ls -la /mnt/us/kindle-legado/data | head; cat /mnt/us/kindle-legado/VERSION; echo; ls /mnt/us/kindle-legado/bin/kindlehf 2>/dev/null
