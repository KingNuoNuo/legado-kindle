echo "== id/uname =="
id; uname -a
cat /etc/kindle-version 2>/dev/null; echo
tr '\0' ' ' < /proc/device-tree/model 2>/dev/null; echo
echo "== fb =="
cat /sys/class/graphics/fb0/name 2>/dev/null; echo
cat /sys/class/graphics/fb0/virtual_size 2>/dev/null; echo
cat /sys/class/graphics/fb0/bits_per_pixel 2>/dev/null; echo
echo "== input =="
grep -E "Name=|Handlers=" /proc/bus/input/devices | head -40
echo "== fonts =="
ls /usr/java/lib/fonts/ 2>/dev/null | head -20
echo "== /mnt/us =="
ls -la /mnt/us | head -40
echo "== documents =="
ls /mnt/us/documents 2>/dev/null | head -20
echo "== KPM =="
ls -l /var/local/kmc/bin/kpm 2>/dev/null
ls /mnt/us/kpm 2>/dev/null | head
echo "== init =="
which initctl
initctl status x 2>&1
initctl status framework 2>&1
ls -l /etc/init.d/framework 2>&1
ps | grep -E "Xorg|cvm|pillow|dropbear|koreader|kterm" | grep -v grep | head -20
echo "== mem/disk =="
free -m | head -3
df -h /mnt/us /tmp / 2>/dev/null
echo "== mount =="
mount | grep -E " /mnt/us | /tmp | / " | head -5
