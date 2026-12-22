#!/bin/bash
export DEBIAN_FRONTEND=noninteractive
dpkg --configure -a > /tmp/dpkg-fix.log 2>&1 || true
apt-get update > /tmp/apt-update.log 2>&1
u=$?
echo "apt update rc=$u"
if [ $u -ne 0 ]; then tail -20 /tmp/apt-update.log; exit $u; fi
PKGS="build-essential git ninja-build pkg-config meson python3-venv python3-pip libglib2.0-dev libpixman-1-dev libslirp-dev libfdt-dev flex bison e2fsprogs lsof zstd curl ca-certificates libgmp-dev nettle-dev libarchive-dev libssl-dev libgcrypt20-dev libgpg-error-dev zlib1g-dev unzip file"
apt-get install -y --no-install-recommends $PKGS > /tmp/apt-install.log 2>&1
r=$?
echo "apt install rc=$r"
tail -20 /tmp/apt-install.log
exit $r