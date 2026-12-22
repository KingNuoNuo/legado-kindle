echo "== guest devices =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'ls -l /dev/fb* /dev/input/* 2>&1 | head -20; echo FBNAME:; cat /sys/class/graphics/fb0/name 2>&1; cat /sys/class/graphics/fb0/virtual_size 2>&1; echo INPUT:; cat /proc/bus/input/devices 2>/dev/null | grep -E "Name=|Handlers=" | head -12; echo FBINK:; find / -name "fbink*" 2>/dev/null | head -10; echo FONTS:; ls /usr/java/lib/fonts 2>/dev/null | head -10; ls /usr/share/fonts 2>/dev/null | head; echo MOUNT_US:; ls -la /mnt/us | head -15; mount | grep " /mnt/us "; echo ABI:; ls -l /lib/ld-linux-armhf.so.3 2>&1; which gcc cc python3 2>&1' 2>&1 | tail -50
echo "== host rust availability =="
apt-cache policy rustc cargo 2>/dev/null | head -12
which cargo rustc 2>&1
echo "== local project docs =="
ls /home/jinyu/eink-emulator/machines/pw186 | head