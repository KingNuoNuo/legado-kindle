cd /home/jinyu/eink-emulator/qemu
sed -n '1890,1995p' target/arm/kvm.c
echo "== cpu host initfn / host type =="
sed -n '805,870p' target/arm/cpu64.c
echo "== arm kvm cpu create / type check =="
grep -n -E 'kvm_arm_el1_32bit_supported|aarch64|ARM_FEATURE_AARCH64|KVM_ARM_VCPU_EL1_32BIT' target/arm/kvm.c | head -30