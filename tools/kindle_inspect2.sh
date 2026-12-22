echo "== version =="
cat /etc/version 2>/dev/null; echo
cat /etc/prettyversion.txt 2>/dev/null; echo
grep -i "^VERSION" /etc/os-release 2>/dev/null
echo "== fonts cjk =="
ls /usr/java/lib/fonts/ | grep -iE "heiti|song|noto|sim|zh|cjk|fallback|han|ming|kai" | head -20
ls /usr/java/lib/fonts/STHeitiMedium.ttf 2>&1
echo "== docs sh =="
ls -l /mnt/us/documents/*.sh 2>/dev/null
cat /mnt/us/documents/JAILBROKEN.txt 2>/dev/null; echo
echo "== ps tree =="
ps -ef | grep -E "Xorg|cvm|koreader|dropbear|kterm|framework|pillow|appmgrd|awesome" | grep -v grep
echo "== active =="
lipc-get-prop com.lab126.appmgrd activeApp 2>&1
echo "== fb blank =="
ls -l /dev/fb0 /dev/input/event0 /dev/input/event1 /dev/input/event2 2>&1
echo "== kpm version =="
/var/local/kmc/bin/kpm --version 2>&1 | head -3
