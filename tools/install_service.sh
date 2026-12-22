#!/bin/bash
cat > /etc/systemd/system/eink-pw186.service <<'EOF'
[Unit]
Description=E-ink Emulator Kindle Paperwhite 6 (5.18.6, pw186)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=jinyu
Group=jinyu
WorkingDirectory=/home/jinyu/eink-emulator
Environment=PATH=/usr/local/bin:/usr/bin:/bin
ExecStartPre=/bin/rm -f /home/jinyu/eink-emulator/machines/pw186/pw186.serial.sock
ExecStart=/home/jinyu/eink-emulator/eink run pw186 --vnc 0.0.0.0:0 --serial-socket --qmp-socket
Restart=on-failure
RestartSec=5
TimeoutStopSec=30

[Install]
WantedBy=multi-user.target
EOF
systemctl daemon-reload
systemctl enable eink-pw186.service 2>&1 | tail -2
systemctl restart eink-pw186.service
sleep 6
systemctl status eink-pw186.service --no-pager -l | head -14
ss -ltn | grep -E ':5900|:2222|:2223' || true