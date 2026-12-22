#!/bin/bash
cp -n /etc/gai.conf /etc/gai.conf.bak 2>/dev/null || true
if ! grep -q '^precedence ::ffff:0:0/96  100' /etc/gai.conf 2>/dev/null; then
  echo 'precedence ::ffff:0:0/96  100' >> /etc/gai.conf
fi
tail -3 /etc/gai.conf
echo "== python ipv4 preference test =="
python3 - <<'PY'
import socket
print(socket.getaddrinfo("raw.githubusercontent.com", 443, type=socket.SOCK_STREAM)[:2])
PY
echo "== slirp progress =="
du -sh /home/jinyu/eink-emulator/qemu/subprojects/slirp 2>/dev/null
ps -eo pid,etime,pcpu,cmd | grep -E 'git clone|meson' | grep -v grep | head -4