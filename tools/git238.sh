cd /home/jinyu/eink-emulator
echo "=== GIT ==="
git remote -v 2>&1 | head -4
git log -1 --format="%h %ci %s" 2>&1
git branch --show-current 2>&1
echo "=== LS-REMOTE ==="
timeout 15 git ls-remote origin HEAD 2>&1 | head -2
echo "=== BOOT TIMING PREV LOG ==="
grep -a -E "framework:starting|Showing KPP|Quick Boot|boot complete" machines/pw186/pw186.serial.log | tail -6 | tr -d "\r"
