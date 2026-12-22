#!/bin/bash
export DEBIAN_FRONTEND=noninteractive
set -e
mkdir -p /home/jinyu
chown 1000:1001 /home/jinyu
chmod 0755 /home/jinyu
usermod -aG kvm jinyu
echo "home created: $(ls -ld /home/jinyu)"
echo "kvm groups: $(id jinyu)"
apt-get update > /tmp/apt-update.log 2>&1
echo "apt update rc=$?"
PKGS="build-essential git ninja-build pkg-config meson python3-venv python3-pip libglib2.0-dev libpixman-1-dev libslirp-dev libfdt-dev flex bison e2fsprogs lsof zstd curl ca-certificates libgmp-dev nettle-dev libarchive-dev libssl-dev libgcrypt20-dev libgpg-error-dev zlib1g-dev unzip file"
apt-get install -y --no-install-recommends $PKGS > /tmp/apt-install.log 2>&1
r=$?
echo "apt install rc=$r"
tail -8 /tmp/apt-install.log
exit $r