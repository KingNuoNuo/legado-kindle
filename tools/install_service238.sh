#!/bin/bash
export DEBIAN_FRONTEND=noninteractive
echo "== ensure no old qemu =="
ps -eo pid,comm | grep qemu-system || echo none
apt-get install -y --no-install-recommends tesseract-ocr > /tmp/tess238.log 2>&1 || true
cat > /etc/systemd/system/eink-pw186.service <<'EOF'
[Unit]
Description=E-ink Emulator Kindle Paperwhite 6 (5.18.6, pw186, ARM64)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=jinyu
WorkingDirectory=/home/jinyu/eink-emulator
Environment=PATH=/home/jinyu/.local/bin:/usr/local/bin:/usr/bin:/bin
ExecStartPre=/bin/rm -f /home/jinyu/eink-emulator/machines/pw186/pw186.serial.sock
ExecStart=/home/jinyu/eink-emulator/eink run pw186 --vnc 0.0.0.0:0 --serial-socket --qmp-socket
Restart=on-failure
RestartSec=5
TimeoutStopSec=30

[Install]
WantedBy=multi-user.target
EOF
systemctl daemon-reload
systemctl enable eink-pw186.service 2>&1 | tail -1
systemctl restart eink-pw186.service
sleep 5
echo "== status =="
systemctl is-enabled eink-pw186.service; systemctl is-active eink-pw186.service
systemctl show eink-pw186.service -p MainPID -p ExecMainStartTimestamp --value
echo "== listeners =="
ss -ltn | grep -E ':5900|:2222|:2223' || echo "none yet"
echo "== date =="; date