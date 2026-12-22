cd /home/jinyu/eink-emulator/qemu/build
echo "== cpu list =="
./qemu-system-aarch64 -cpu help 2>&1 | head -25
echo "== kvm aarch64 virt host test =="
timeout 3 ./qemu-system-aarch64 -accel kvm -machine virt -cpu host -m 128 -display none -serial null -monitor none 2>&1 | head -5; echo "rc=$?"
echo "== kvm aarch32 cortex-a15 test =="
timeout 3 ./qemu-system-aarch64 -accel kvm -machine virt -cpu cortex-a15 -m 128 -display none -serial null -monitor none 2>&1 | head -8; echo "rc=$?"
echo "== kvm custom machine current EL3 error (baseline) =="
timeout 3 ./qemu-system-aarch64 -accel kvm -machine mt8113-bellatrix4,board=sangria,boot-stage=u-boot,bl2=firmware/versions/kindle-paperwhite-6/5.18.6/bl2.img -m 2G -display none -serial null -monitor none 2>&1 | head -5; echo "rc=$?"