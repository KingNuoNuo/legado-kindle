cd /tmp/legado-bin
echo "=== writes to sp#200 ==="
grep -n "str.*\[sp, #200\]" sr.asm | head -20
echo "=== reads of [sp, #200] ==="
grep -n "ldr.*\[sp, #200\]" sr.asm | head -20
echo "=== waveform uses of 3 / 8 / 1 constants near present? ==="
grep -n -E "mov.*r[0-9]+, #8$|mov.*r[0-9]+, #3$|mov.*r[0-9]+, #1$" sr.asm | sed -n '1,80p'
