cd /tmp/legado-bin
echo "--- movw 4096 ---"; grep -n "movw.*#4096" sr.asm | head -20
echo "--- movw 3845 ---"; grep -n "movw.*#3845" sr.asm | head -20
echo "--- movw 4352 ---"; grep -n "movw.*#4352" sr.asm | head -20
echo "--- 0x10f00/0x11000 refs in whole dump strings? ---"; grep -n -E "#3845|#4096" sr.asm | head -30
