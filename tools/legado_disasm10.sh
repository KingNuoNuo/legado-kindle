cd /tmp/legado-bin
echo "=== 0x462e / 0x4060 refs screen-refresh ==="
grep -n -E "#17966|#16480|#0x462e|#0x4060" sr.asm | head -20
echo "=== ioctl imports? calls to ioctl ==="
grep -n "ioctl" sr.asm | head -10
