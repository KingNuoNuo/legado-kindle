#!/bin/sh
echo "== notify test =="
sh /mnt/us/legado-kindle/ssh/ssh.sh notify; echo "notify_rc=$?"
echo "== restart framework to reindex covers =="
initctl restart framework 2>&1
sleep 6
initctl list 2>/dev/null | grep -E "^(x|framework|pillow|lab126_gui) "
echo "active=$(lipc-get-prop com.lab126.appmgrd activeApp 2>&1)"
echo "== docs =="
ls -l /mnt/us/documents/*.sh
echo "== ssh =="
sh /mnt/us/legado-kindle/ssh/ssh.sh status
