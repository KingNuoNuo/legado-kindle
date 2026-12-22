cd /home/jinyu/eink-emulator
echo "=== FIRMWARE TREE ==="
find firmware -maxdepth 4 | head -60
echo "=== GIT ==="
git log -1 --oneline 2>/dev/null; git status --short 2>/dev/null | head -10
echo "=== MACHINE FILES ==="
ls -la machines/pw186 | head -20
for f in machines/pw186/*.json machines/pw186/*.toml machines/pw186/*.cfg machines/pw186/*.conf machines/pw186/*.env; do [ -f "$f" ] && echo "--- $f" && cat "$f"; done
echo "=== IMAGES ==="
ls -la images build/images 2>/dev/null | head -30
echo "=== DOCS ==="
ls docs | head -30
echo "=== SCRIPTS ==="
ls scripts | head -30
