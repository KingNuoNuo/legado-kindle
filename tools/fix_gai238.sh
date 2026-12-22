#!/bin/bash
if [ -f /etc/gai.conf ] && ! grep -q '^precedence ::ffff:0:0/96  100' /etc/gai.conf; then
  cp -n /etc/gai.conf /etc/gai.conf.bak 2>/dev/null || true
  echo 'precedence ::ffff:0:0/96  100' >> /etc/gai.conf
fi
tail -2 /etc/gai.conf
python3 - <<'PY'
import socket
print(socket.getaddrinfo("raw.githubusercontent.com", 443, type=socket.SOCK_STREAM)[:1])
PY