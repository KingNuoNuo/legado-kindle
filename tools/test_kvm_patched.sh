cd /home/jinyu/eink-emulator
Q=qemu/build/qemu-system-aarch64
F=firmware/versions/kindle-paperwhite-6/5.18.6
BASE="$Q -accel kvm -name kwintest -machine mt8113-bellatrix4,board=sangria,boot-stage=u-boot,bl2=$F/bl2.img,tee=$F/tee.img,quickboot=$F/quickboot.img,device-profile=production -m 2G -bios $F/u-boot.bin -drive file=machines/pw186/disk.qcow2,if=sd,index=0,format=qcow2,snapshot=on -display none -monitor none"
echo "== KVM -S (init only, no vCPU run) =="
timeout 5 $BASE -S -serial null > /tmp/kvm_s.out 2>&1; rc=$?; echo "rc=$rc"; cat /tmp/kvm_s.out | head -20
echo "== KVM running with serial stdio 4s =="
timeout 4 $BASE -serial stdio > /tmp/kvm_run.out 2>&1; rc=$?; echo "rc=$rc"; head -40 /tmp/kvm_run.out
echo "== KVM running with -snapshot removed? no; done =="