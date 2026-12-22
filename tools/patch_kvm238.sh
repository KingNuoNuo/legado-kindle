export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
mkdir -p /home/jinyu/qemu-backup
cp -n qemu/hw/arm/mt8113.c /home/jinyu/qemu-backup/mt8113.c.orig
cp -n qemu/hw/arm/mt8113-bellatrix4.c /home/jinyu/qemu-backup/mt8113-bellatrix4.c.orig
python3 - <<'PY'
from pathlib import Path
p=Path('/home/jinyu/eink-emulator/qemu/hw/arm/mt8113.c')
s=p.read_text()
assert '#include "system/kvm.h"' not in s
s=s.replace('#include "system/dma.h"', '#include "system/dma.h"\n#include "system/kvm.h"', 1)
old='''        object_initialize_child(OBJECT(s), name, &s->cpu[cpu],
                                ARM_CPU_TYPE_NAME("cortex-a53"));'''
new='''        const char *cpu_type = kvm_enabled() ? ARM_CPU_TYPE_NAME("host") :
                                                  ARM_CPU_TYPE_NAME("cortex-a53");
        object_initialize_child(OBJECT(s), name, &s->cpu[cpu], cpu_type);'''
assert old in s
s=s.replace(old,new,1)
old='        object_property_set_bool(cpuobj, "has_el3", true, &error_abort);'
new='        object_property_set_bool(cpuobj, "has_el3", !kvm_enabled(), &error_abort);'
assert old in s
s=s.replace(old,new,1)
old='''        object_property_set_int(cpuobj, "psci-conduit",
                                QEMU_PSCI_CONDUIT_SMC, &error_abort);'''
new='''        object_property_set_int(cpuobj, "psci-conduit",
                                kvm_enabled() ? QEMU_PSCI_CONDUIT_HVC :
                                                QEMU_PSCI_CONDUIT_SMC,
                                &error_abort);'''
assert old in s
s=s.replace(old,new,1)
p.write_text(s)
print("patched mt8113.c")
PY
grep -n -E 'kvm.h|kvm_enabled|has_el3|psci-conduit' qemu/hw/arm/mt8113.c | head -12
echo "== incremental build =="
date '+%T'
ninja -j4 -C qemu/build qemu-system-aarch64 > /home/jinyu/kvm-build.log 2>&1
rc=$?
echo "build_rc=$rc"; tail -8 /home/jinyu/kvm-build.log; date '+%T'