#!/bin/sh
# 在服务器上安装/更新 feedback-server（需要 sudo）。
set -e
APP_DIR=/opt/feedback-server
HERE=$(cd "$(dirname "$0")" && pwd)
BIN_SRC="$HERE/../feedback-server"
[ -f "$BIN_SRC" ] || BIN_SRC="$HERE/feedback-server"
[ -f "$BIN_SRC" ] || { echo "找不到 feedback-server 二进制"; exit 1; }
sudo mkdir -p "$APP_DIR/data"
# 先复制到临时文件再原子替换，避免覆盖正在运行的二进制时报 Text file busy
sudo cp "$BIN_SRC" "$APP_DIR/feedback-server.new"
sudo chmod 755 "$APP_DIR/feedback-server.new"
sudo mv -f "$APP_DIR/feedback-server.new" "$APP_DIR/feedback-server"
if [ ! -f "$APP_DIR/config.env" ]; then
  sudo tee "$APP_DIR/config.env" >/dev/null <<EOF
FEEDBACK_BIND=0.0.0.0:28633
FEEDBACK_DATA_DIR=$APP_DIR/data
# 新反馈邮件通知（可选）：取消注释并填写
# SMTP_HOST=smtp.163.com
# SMTP_PORT=465
# SMTP_USERNAME=your@163.com
# SMTP_PASSWORD=authorization-code
# SMTP_FROM=your@163.com
# SMTP_SECURITY=force_tls
# FEEDBACK_NOTIFY_TO=724788032@qq.com
EOF
  sudo chmod 600 "$APP_DIR/config.env"
fi
sudo cp "$HERE/feedback-server.service" /etc/systemd/system/feedback-server.service
sudo chown -R ubuntu:ubuntu "$APP_DIR"
sudo systemctl daemon-reload
sudo systemctl enable feedback-server >/dev/null 2>&1 || true
sudo systemctl restart feedback-server
sleep 1
sudo systemctl --no-pager --full status feedback-server | head -12
