cd /tmp/legado-bin
head -30 igl.asm
echo ---
grep -n "sensitivity_triggered" igl.asm | head -5
echo ---
grep -n "prepare_to_send" igl.asm | head -5
