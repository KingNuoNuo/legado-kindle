echo "== userns =="
unshare -Ur -m true 2>&1 && echo USERNS_MOUNT_OK || echo USERNS_MOUNT_FAIL
unshare -Ur -p -f --mount-proc true 2>&1 && echo USERNS_PID_OK || echo USERNS_PID_FAIL
echo "== network =="
wget -q -O /dev/null --timeout=20 https://cache.nixos.org/nix-cache-info && echo "cache.nixos.org OK" || echo "cache.nixos.org FAIL"
wget -q -O /dev/null --timeout=20 https://github.com/DavHau/nix-portable/releases/latest && echo "nix-portable releases OK" || echo "nix-portable releases FAIL"
wget -q -O /dev/null --timeout=20 https://tarballs.nixos.org/ && echo "tarballs OK" || echo "tarballs FAIL"
echo "== apt download tool =="
command -v apt-get apt-cache dpkg-deb tar xz gzip bunzip2 2>&1
echo "== ulimit =="
ulimit -a | head -20
echo "== os =="
getconf LONG_BIT; cat /proc/sys/kernel/unprivileged_userns_clone 2>/dev/null; cat /proc/sys/user/max_user_namespaces 2>/dev/null