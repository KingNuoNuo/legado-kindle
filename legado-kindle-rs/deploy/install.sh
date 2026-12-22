#!/bin/sh
# 手动部署后在 Kindle 上执行：sh /mnt/us/legado-kindle/bin/install.sh
ROOT=${LEGADO_ROOT:-/mnt/us/legado-kindle}
DOCS=/mnt/us/documents
mkdir -p "$DOCS" 2>/dev/null || true
chmod +x "$ROOT/bin/legado-kindle" "$ROOT/bin/run.sh" 2>/dev/null || true
if [ -f "$ROOT/bin/legado-kindle.sh" ] && mkdir -p "$DOCS" 2>/dev/null; then
  cp "$ROOT/bin/legado-kindle.sh" "$DOCS/legado-kindle.sh" 2>/dev/null || true
  chmod +x "$DOCS/legado-kindle.sh" 2>/dev/null || true
fi
echo "已安装书库入口；应用目录 $ROOT"
