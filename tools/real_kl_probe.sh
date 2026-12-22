echo "=== REAL KINDLE ==="
ls -la /mnt/us/kindle-legado 2>/dev/null | head -20
echo "--- documents ---"; ls -la /mnt/us/documents 2>/dev/null | head -25
echo "--- extensions ---"; ls -la /mnt/us/extensions 2>/dev/null | head -20
echo "--- fonts ---"; ls -la /mnt/us/fonts 2>/dev/null | head -20
echo "--- data ---"; ls -la /mnt/us/kindle-legado/data 2>/dev/null | head -15
echo "--- private ---"; ls -la /var/local/kindle-legado 2>/dev/null | head -15; tail -20 /var/local/kindle-legado/launch.log 2>/dev/null
echo "--- ps ---"; ps -ef 2>/dev/null | grep -E "kindle-legado|legado|koreader|reader.lua" | grep -v grep | cut -c1-120 | head -8
echo "--- version ---"; cat /etc/version.txt 2>/dev/null | head -2
