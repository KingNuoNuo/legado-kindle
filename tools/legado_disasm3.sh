cd /tmp/legado-bin
grep -n "word" sr.asm | head -20
echo ---entry---
sed -n '1,80p' sr.asm
