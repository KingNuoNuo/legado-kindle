export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
echo "== prop registration grep =="
grep -rn -E '"has_el2"|"has_el3"|"rvbar"' qemu/target/arm/*.c | head -12
python3 - <<'PY'
from pathlib import Path
p=Path('/home/jinyu/eink-emulator/qemu/hw/arm/mt8113.c')
s=p.read_text()
old='''        object_property_set_bool(cpuobj, "has_el2", false, &error_abort);
        object_property_set_bool(cpuobj, "has_el3", !kvm_enabled(), &error_abort);'''
new='''        if (!kvm_enabled()) {
            object_property_set_bool(cpuobj, "has_el2", false, &error_abort);
            object_property_set_bool(cpuobj, "has_el3", true, &error_abort);
        }'''
assert old in s
s=s.replace(old,new,1)
p.write_text(s)
print("guarded has_el2/has_el3")
PY
ninja -j4 -C qemu/build qemu-system-aarch64 > /home/jinyu/kvm-build.log 2>&1
rc=$?
echo "build_rc=$rc"; tail -5 /home/jinyu/kvm-build.log
Q=qemu/build/qemu-system-aarch64
F=firmware/versions/kindle-paperwhite-6/5.18.6
BASE="$Q -accel kvm -name kwintest -machine mt8113-bellatrix4,board=sangria,boot-stage=u-boot,bl2=$F/bl2.img,tee=$F/tee.img,quickboot=$F/quickboot.img,device-profile=production -m 2G -bios $F/u-boot.bin -drive file=machines/pw186/disk.qcow2,if=sd,index=0,format=qcow2,snapshot=on -display none -monitor none"
echo "== KVM -S =="
timeout 5 $BASE -S -serial null > /tmp/kvm_s.out 2>&1; echo "rc=$?"; head -15 /tmp/kvm_s.out
echo "== KVM run 4s =="
timeout 4 $BASE -serial stdio > /tmp/kvm_run.out 2>&1; echo "rc=$?"; head -25 /tmp/kvm_run.out