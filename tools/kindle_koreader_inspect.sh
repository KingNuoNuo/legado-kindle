echo "== kpm koreader launch.sh =="
cat /mnt/us/kmc/kpm/packages/koreader/launch.sh 2>/dev/null | head -80
echo "== /var/tmp/koreader.sh (grep) =="
grep -nE "stop|start|framework|xorg|Xorg|pillow|appmgrd|lipc|fbink|eips|grab|event|input|window" /var/tmp/koreader.sh 2>/dev/null | head -80
echo "== koreader.sh head =="
head -50 /var/tmp/koreader.sh 2>/dev/null
echo "== koreader dir =="
ls /mnt/us/koreader | head -30
echo "== xorg cmdline =="
tr '\0' ' ' < /proc/3337/cmdline 2>/dev/null; echo
echo "== xorg fds =="
ls -l /proc/3337/fd 2>/dev/null | head -20
echo "== koreader logs =="
ls -lt /mnt/us/koreader/*.log /mnt/us/koreader/crash.log 2>/dev/null | head -5
echo "== grab state test via evtest? =="
which evtest fuser 2>&1
