echo "== sudo test =="
echo '13032556926' | sudo -S -p '' id 2>&1
echo "== apt sources =="
cat /etc/apt/sources.list 2>/dev/null; ls /etc/apt/sources.list.d/ 2>/dev/null; cat /etc/apt/sources.list.d/* 2>/dev/null | head -20
echo "== network =="
wget -q -O /dev/null --timeout=15 https://deb.debian.org/ && echo "deb.debian.org OK" || echo "deb.debian.org FAIL"
wget -q -O /dev/null --timeout=15 https://github.com/ && echo "github OK" || echo "github FAIL"
echo "== display =="
echo "DISPLAY=$DISPLAY WAYLAND=$WAYLAND_DISPLAY"; ls /tmp/.X11-unix 2>/dev/null
echo "== ufw =="
echo '13032556926' | sudo -S -p '' ufw status 2>&1 | head -5