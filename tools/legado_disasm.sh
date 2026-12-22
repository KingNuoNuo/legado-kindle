cd /tmp/legado-bin
arm-linux-gnueabihf-objdump -d screen-refresh > /tmp/legado-bin/sr.asm 2>/tmp/legado-bin/sr.err
head -3 /tmp/legado-bin/sr.asm; cat /tmp/legado-bin/sr.err | head -3
echo "=== xrefs ==="
grep -n -E "10f05|11000|107df|107dc|10861|10791|1111e" /tmp/legado-bin/sr.asm | head -40
