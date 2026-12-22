export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
cp /home/jinyu/qemu-backup/mt8113.c.orig qemu/hw/arm/mt8113.c
echo "== restored diff check =="
diff -u /home/jinyu/qemu-backup/mt8113.c.orig qemu/hw/arm/mt8113.c | head -5
grep -n -E 'kvm.h|kvm_enabled|has_el3' qemu/hw/arm/mt8113.c | head -5 || true
ninja -j4 -C qemu/build qemu-system-aarch64 > /home/jinyu/restore-build.log 2>&1
rc=$?
echo "rebuild_rc=$rc"; tail -4 /home/jinyu/restore-build.log
rm -f /tmp/kvm_s.out /tmp/kvm_run.out