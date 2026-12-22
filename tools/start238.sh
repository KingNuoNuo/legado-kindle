sed -i 's/5\.18\.6/5.20.2.0.1/g' /etc/systemd/system/eink-pw186.service 2>/dev/null || true
systemctl daemon-reload
systemctl start eink-pw186.service
sleep 3
systemctl is-active eink-pw186.service
systemctl show eink-pw186.service -p MainPID --value
