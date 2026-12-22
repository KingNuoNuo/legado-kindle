echo "== system =="
date '+%F %T %Z'; uptime; hostname
uname -a; head -4 /etc/os-release 2>/dev/null
echo "== cpu/kvm =="
nproc; lscpu 2>/dev/null | grep -E 'Architecture|Model name' | head -3
ls -l /dev/kvm 2>&1
python3 - <<'PY'
import os, fcntl, re
try:
    hdr=open('/usr/include/linux/kvm.h').read()
    m=re.search(r'#define\s+KVM_CAP_ARM_EL1_32BIT\s+(\d+)', hdr)
    num=int(m.group(1)); fd=os.open('/dev/kvm', os.O_RDWR)
    print('KVM_CAP_ARM_EL1_32BIT', num, '->', fcntl.ioctl(fd, 0xAE03, num))
    print('api_version', fcntl.ioctl(fd, 0xAE00, 0))
    os.close(fd)
except Exception as e:
    print('KVM_QUERY_ERR', repr(e))
PY
echo "== service =="
systemctl is-enabled eink-pw186.service 2>&1; systemctl is-active eink-pw186.service 2>&1
ps -eo pid,etime,pcpu,pmem,comm | grep qemu-system || echo "no qemu"
ss -ltn | grep -E ':5900|:2222|:2223' || echo "no listeners"
echo "== repo/binary state =="
cd /home/jinyu/eink-emulator 2>/dev/null || { echo NO_REPO; exit 0; }
grep -n -E 'kvm_enabled|system/kvm.h|has_el3' qemu/hw/arm/mt8113.c | head -6 || echo "source_restored_clean"
ls -lh qemu/build/qemu-system-aarch64
echo "== recent updates =="
tail -20 /var/log/apt/history.log 2>/dev/null | tail -12
echo "== disk =="
df -h / | tail -1
echo "== screenshot OCR =="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 200; echo