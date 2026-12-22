cd /home/jinyu/eink-emulator/qemu
echo "== disk =="; du -sh build; df -h / | tail -1
echo "== kvm.c EL1_32BIT / cpu type =="
grep -rn -E 'EL1_32BIT|AARCH64|32BIT|host' target/arm/kvm.c | head -30
echo "== host cpu type registration =="
grep -rn -E 'host.*initfn|arm-host|TYPE_ARM_HOST|"host"' target/arm/cpu.c target/arm/cpu64.c target/arm/cpu-qom.h target/arm/internals.h | head -25
echo "== virt.c kvm/default cpu =="
grep -n -E 'default_cpu_type|host|cortex-a53|kvm_enabled' hw/arm/virt.c | head -25
echo "== mt8113.c includes =="
sed -n '1,35p' hw/arm/mt8113.c
echo "== arm kvm check 32-bit support =="
grep -rn -E 'EL1_32BIT|Aarch32|AArch32|32-bit' target/arm/kvm.c target/arm/kvm64.c | head -20