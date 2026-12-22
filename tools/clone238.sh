#!/bin/bash
set -e
echo "== disk before =="; df -h / | tail -1
echo "== meson =="; meson --version 2>&1; pkg-config --modversion slirp 2>&1
cd /home/jinyu
if [ ! -d eink-emulator/.git ]; then
  git clone --depth 1 https://github.com/katadelos/eink-emulator.git eink-emulator 2>&1 | tail -3
fi
cd eink-emulator
git config url."https://github.com/".insteadOf "git@github.com:"
git config submodule.qemu.url https://github.com/katadelos/qemu.git
if [ ! -f qemu/configure ]; then
  git submodule update --init --depth 1 qemu 2>&1 | tail -8
fi
echo "== qemu =="; git -C qemu rev-parse --short HEAD; du -sh qemu
python3 - <<'PY'
from pathlib import Path
p=Path('eink_emulator/qemu.py')
s=p.read_text()
if '"-Dforce_fallback_for=slirp",' in s:
    s=s.replace('            "-Dforce_fallback_for=slirp",\n','')
s=s.replace('"-Db_lto=true"','"-Db_lto=false"')
s=s.replace('run(["ninja", "-C", str(QEMU_BUILD), *TARGETS])','run(["ninja", "-j4", "-C", str(QEMU_BUILD), *TARGETS])')
p.write_text(s)
print("patched")
PY
grep -n -E 'force_fallback|lto|ninja' eink_emulator/qemu.py | head -8
echo "== disk after =="; df -h / | tail -1