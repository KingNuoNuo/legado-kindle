#!/bin/sh
# KPM 安装钩子：把程序与资源安装到统一总目录 /mnt/us/legado-kindle，只写 /mnt/us（不修改系统分区）
PKG_DIR=$(cd "$(dirname "$0")" && pwd)
ROOT=/mnt/us/legado-kindle
DOCS=/mnt/us/documents
mkdir -p "$ROOT/bin" "$ROOT/assets" "$ROOT/data" "$ROOT/cache/books" "$ROOT/backup" \
  "$ROOT/import/booksources" "$ROOT/import/replaces" "$ROOT/ssh" "$ROOT/logs" "$DOCS" 2>/dev/null || true
cp "$PKG_DIR/app/legado-kindle" "$ROOT/bin/legado-kindle" 2>/dev/null || true
cp "$PKG_DIR/app/legado-engine" "$ROOT/bin/legado-engine" 2>/dev/null || true
cp "$PKG_DIR/app/run.sh" "$ROOT/bin/run.sh" 2>/dev/null || true
cp "$PKG_DIR/manifest.json" "$ROOT/manifest.json" 2>/dev/null || true
chmod +x "$ROOT/bin/legado-kindle" "$ROOT/bin/legado-engine" "$ROOT/bin/run.sh" 2>/dev/null || true
for f in icon.png icon.bin splash.png splash.bin; do
  [ -f "$PKG_DIR/assets/$f" ] && cp "$PKG_DIR/assets/$f" "$ROOT/assets/$f" 2>/dev/null || true
done
[ -f "$PKG_DIR/app/ui-font.ttf" ] && cp "$PKG_DIR/app/ui-font.ttf" "$ROOT/assets/ui-font.ttf" 2>/dev/null || true
# 包目录只保留薄启动器，实际二进制统一放在总目录 bin/
cat > "$PKG_DIR/app/run.sh" <<'EOF'
#!/bin/sh
exec sh /mnt/us/legado-kindle/bin/run.sh "$@"
EOF
chmod +x "$PKG_DIR/app/run.sh" 2>/dev/null || true
rm -f "$PKG_DIR/app/legado-kindle" "$PKG_DIR/app/legado-engine" "$PKG_DIR/app/ui-font.ttf" 2>/dev/null || true
cat > "$DOCS/legado-kindle.sh" <<'EOF'
#!/bin/sh
# Name: legado-kindle
# Author: legado-kindle
# Icon: /mnt/us/legado-kindle/assets/icon.png
if [ -x /var/local/kmc/bin/kpm ]; then
  exec /var/local/kmc/bin/kpm launch legado-kindle >/dev/null 2>&1
else
  exec kpm launch legado-kindle >/dev/null 2>&1
fi
EOF
chmod +x "$DOCS/legado-kindle.sh" 2>/dev/null || true
echo "legado-kindle 已安装：在书库中点击《legado-kindle》即可启动（应用目录 $ROOT）"
exit 0
