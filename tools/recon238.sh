echo "== identity =="; id; hostname; uname -a; head -6 /etc/os-release 2>/dev/null
echo "== cpu =="; nproc; lscpu 2>/dev/null | grep -E 'Architecture|Model name|CPU\(s\)|Implementer|Part|BogoMIPS|Flags' | head -8
echo "== mem/disk =="; free -h; df -h / /home 2>/dev/null
echo "== kvm =="; ls -lh /dev/kvm 2>&1; systemctl is-active libvirtd 2>&1; lsmod 2>/dev/null | grep -E '^kvm' | head -3
echo "== binaries =="; for b in python3 gcc g++ ninja pkg-config meson mke2fs e2fsck resize2fs tune2fs debugfs ssh-keygen git curl wget zstd kindletool qemu-system-aarch64 sudo su; do printf "%s: " "$b"; command -v "$b" || echo missing; done
python3 --version 2>&1
echo "== sudo =="; sudo -n true 2>&1 && echo SUDO_NOPASS || echo SUDO_NEEDS_PASS
echo "== home/ssh =="; ls -la ~ | head -20; ls -la ~/.ssh 2>/dev/null | head
echo "== net =="; ip -4 addr show | grep -E 'inet |^[0-9]' | head -10; ip route | head -5