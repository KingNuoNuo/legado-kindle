cd /home/jinyu/eink-emulator
echo "== binaries =="
ls -lh qemu/build/qemu-system-arm qemu/build/qemu-system-aarch64 qemu/build/qemu-img | awk '{print $5,$9}'
echo "== missing libs =="
ldd qemu/build/qemu-system-aarch64 | grep -i 'not found' || echo "all libs found"
echo "== custom machine check =="
./qemu/build/qemu-system-aarch64 -machine help 2>&1 | grep -E 'mt8113-bellatrix4|mt8110-bellatrix' | head -5
./qemu/build/qemu-system-aarch64 --version | head -2
echo "== firmware download =="
tail -2 /home/jinyu/firmware-download.log