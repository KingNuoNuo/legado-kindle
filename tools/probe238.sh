echo "== passwd =="
getent passwd jinyu; getent group kvm; getent group Administrators
echo "== pwd/home =="
pwd; ls -ld / /home /home/jinyu 2>&1; ls -la /home 2>&1 | head
echo "== sudo test =="
echo '698Br;l-SR1vfL(' | sudo -S -p '' id 2>&1
echo "== disk =="
df -h / /tmp /home 2>/dev/null; df -i / | tail -1
echo "== existing qemu =="
/usr/bin/qemu-system-aarch64 --version 2>&1 | head -2
ls -l /usr/bin/qemu-system-* 2>/dev/null | head
echo "== disk usage top dirs =="
sudo -n true 2>/dev/null || true
du -sh /usr /var /home /opt 2>/dev/null
echo "== kernel/virt =="
ls -l /dev/kvm; cat /proc/sys/kernel/unprivileged_userns_clone 2>/dev/null
systemctl is-enabled libvirtd 2>&1