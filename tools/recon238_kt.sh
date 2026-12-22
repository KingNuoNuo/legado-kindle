echo "=== WHICH ==="
export PATH=/home/jinyu/.local/bin:/usr/local/bin:/usr/bin:/bin
which kindletool 2>&1; ls -la /home/jinyu/.local/bin 2>/dev/null | head -20
echo "=== FIND ==="
find /home/jinyu -maxdepth 3 -iname "*kindletool*" 2>/dev/null | head -20
echo "=== BUILD LOG ==="
tail -20 /home/jinyu/kindletool-build.log 2>/dev/null
echo "=== HOME ==="
ls -la /home/jinyu | head -25
