echo "== identity =="; id; hostname; head -8 /etc/os-release; uname -a
echo "== resources =="; nproc; free -h; df -h / /home 2>/dev/null
echo "== virt =="; ls -l /dev/kvm 2>&1; grep -cE '(vmx|svm)' /proc/cpuinfo 2>/dev/null; systemctl is-active libvirtd 2>&1
echo "== binaries =="; for b in python3 gcc ninja pkg-config mke2fs e2fsck resize2fs tune2fs debugfs ssh-keygen git docker nix zstd kindletool qemu-system-aarch64 meson curl wget; do printf "%s: " "$b"; command -v "$b" || echo missing; done
python3 --version 2>&1
echo "== sudo =="; sudo -n true 2>&1 && echo SUDO_NOPASS || echo SUDO_NEEDS_PASS
echo "== home =="; ls -la ~ | head -30
echo "== existing eink =="; find /home /opt /srv -maxdepth 3 -iname '*eink*' 2>/dev/null | head
echo "== listening =="; (ss -ltnp 2>/dev/null || netstat -ltnp 2>/dev/null) | head -20
echo "== groups =="; groups