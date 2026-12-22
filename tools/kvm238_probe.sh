cd /home/jinyu/eink-emulator
echo "== guest uname =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'uname -m; cat /proc/cpuinfo | grep -E "Processor|Features" | head -4' 2>&1 | tail -6
echo "== kvm caps =="
grep -n -E 'KVM_CAP_ARM_EL1_32BIT|KVM_CAP_ARM_VM_IPA_SIZE|KVM_CAP_ARM_PSCI_0_2|KVM_CAP_ARM_PMU_V3' /usr/include/linux/kvm.h | head
python3 - <<'PY'
import os, fcntl, struct, re
hdr=open('/usr/include/linux/kvm.h').read()
caps={}
for name in ['KVM_CAP_ARM_EL1_32BIT','KVM_CAP_ARM_VM_IPA_SIZE','KVM_CAP_ARM_PSCI_0_2','KVM_CAP_ARM_PMU_V3','KVM_CAP_ARM_INJECT_SERROR_ESR']:
    m=re.search(r'#define\s+'+name+r'\s+(\d+)', hdr)
    if m: caps[name]=int(m.group(1))
print(caps)
fd=os.open('/dev/kvm', os.O_RDWR)
KVM_GET_API_VERSION=0xAE00; KVM_CHECK_EXTENSION=0xAE03
print('api_version', fcntl.ioctl(fd, KVM_GET_API_VERSION, 0))
for name,num in caps.items():
    try:
        r=fcntl.ioctl(fd, KVM_CHECK_EXTENSION, num)
        print(name, num, '->', r)
    except Exception as e:
        print(name, 'err', e)
os.close(fd)
PY
echo "== custom cpu props / tcg-only refs =="
grep -rn -E 'mtk-sip-vcorefs|mtk-optee-fbe|tcg_enabled\(\)|tcg_enabled' qemu/target/arm qemu/hw/arm/mt8113*.c qemu/include/hw/arm 2>/dev/null | head -40
echo "== mt8113-bellatrix4 tcg refs =="
grep -n -E 'tcg_enabled|TARGET_PAGE|tb_flush|cpu_memory_rw_debug|async_safe' qemu/hw/arm/mt8113-bellatrix4.c | head -20