cd /home/jinyu/eink-emulator
echo "== backup + repair 5.17.1 rootfs =="
R17=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
if [ ! -f /home/jinyu/rootfs-5.17.1.0.4.orig.img ]; then cp $R17 /home/jinyu/rootfs-5.17.1.0.4.orig.img; fi
/usr/sbin/e2fsck -fyD $R17 2>&1 | tail -12
echo "fsck_rc=$?"
/usr/sbin/e2fsck -fn $R17 2>&1 | tail -4
echo "usrlib_entries=$(/usr/sbin/debugfs -R 'ls -l /usr/lib' $R17 2>/dev/null | wc -l)"
echo "== 186 guest procs =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; for p in /proc/[0-9]*; do c=$(tr "\0" " " < "$p/cmdline" 2>/dev/null); [ -n "$c" ] && echo "$p $c"; done | grep -v -E "dropbear|/bin/sh -e" | head -20; echo LOG:; tail -6 /tmp/framework.err 2>/dev/null; grep -i -E "framework|appmgrd" /var/log/messages | tail -5' 2>&1 | tail -32
echo "== 186 serial tail =="
tail -3 /home/jinyu/eink-emulator/machines/pw186/pw186.serial.log