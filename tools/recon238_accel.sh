echo "=== CPU ==="
uname -m; lscpu 2>/dev/null | head -18
grep -m1 -E "Features|CPU architecture|Model name|Hardware" /proc/cpuinfo 2>/dev/null | cut -c1-200
echo "=== COMPAT/KVM ==="
ls -la /dev/kvm 2>&1 | head -2
ls /proc/config.gz 2>/dev/null && zgrep -E "CONFIG_COMPAT=|CONFIG_KVM=" /proc/config.gz 2>/dev/null
ls /boot/config-$(uname -r) 2>/dev/null && grep -E "CONFIG_COMPAT=|CONFIG_KVM=" /boot/config-$(uname -r) 2>/dev/null
cat /proc/sys/fs/binfmt_misc/status 2>/dev/null
echo "=== ARMHF RUNTIME ON HOST ==="
ls /lib/ld-linux-armhf.so.3 /usr/lib/arm-linux-gnueabihf 2>&1 | head -4
ls /usr/bin/qemu-arm* 2>/dev/null | head -4
echo "=== HYPERVISOR ==="
systemd-detect-virt 2>/dev/null || true
dmesg 2>/dev/null | grep -i -E "hypervisor|kvm|virtual" | head -3 || true
echo "=== CHECKPOINT TOOL ==="
cd /home/jinyu/eink-emulator
ls -la scripts/eink-checkpoint.py 2>/dev/null
grep -n -i -E "checkpoint|snapshot|savevm|loadvm|migrate" docs/storage.md 2>/dev/null | head -12
sed -n '1,60p' scripts/eink-checkpoint.py 2>/dev/null | head -50
