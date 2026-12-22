echo "=== ps ==="; ps -ef 2>/dev/null | grep -E "legado|kindle-legado|weread|koreader|reader.lua" | grep -v grep | cut -c1-110 | head -8
echo "=== documents sh ==="; for f in /mnt/us/documents/*.sh; do echo "F: $f"; done
echo "=== kindle-legado data ==="; ls -la /mnt/us/kindle-legado/data 2>/dev/null | head; ls /mnt/us/kindle-legado/data/books 2>/dev/null | head -5
echo "=== VERSION ==="; cat /mnt/us/kindle-legado/VERSION 2>/dev/null; echo
echo "=== powerd ==="; lipc-get-prop com.lab126.powerd state 2>&1 | head -1
echo "=== free/df ==="; free -m | head -2; df -h /mnt/us | tail -1
