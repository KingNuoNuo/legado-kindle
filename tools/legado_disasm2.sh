cd /tmp/legado-bin
grep -n -E "0x00011000|0x00010f05|0x000107df|0x000107dc|0x00010861|\.word\s+00011000|\.word\s+00010f05" sr.asm | head -20
echo ---
grep -n "eink present" sr.asm | head -3
echo ---sample pool---
grep -n -E "\.word\s+0x00010" sr.asm | head -20
