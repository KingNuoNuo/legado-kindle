#!/bin/bash
set -e
cd /home/jinyu
if [ ! -d eink-emulator/.git ]; then
  git clone --depth 1 https://github.com/katadelos/eink-emulator.git eink-emulator
fi
cd eink-emulator
git config url."https://github.com/".insteadOf "git@github.com:"
git config submodule.qemu.url https://github.com/katadelos/qemu.git
git submodule update --init --depth 1 qemu 2>&1 | tail -20 || { echo "depth1 failed, retry full"; git submodule update --init qemu 2>&1 | tail -20; }
echo "== qemu checkout =="
git -C qemu rev-parse --short HEAD 2>&1
git -C qemu log -1 --oneline 2>&1
du -sh qemu 2>/dev/null
ls qemu | head -15