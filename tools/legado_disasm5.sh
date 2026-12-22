cd /tmp/legado-bin
echo "=== waveform name refs ==="
grep -n -E "movw.*#(2015|2145|124|7[0-9a-f]{2})" sr.asm | head -30
echo "=== around 0x25a20 ==="
sed -n '3660,3745p' sr.asm
echo "=== around 0x25cb0 ==="
sed -n '3820,3925p' sr.asm
