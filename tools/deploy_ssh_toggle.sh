#!/bin/sh
rm -f /mnt/us/documents/open-ssh.sh /mnt/us/documents/close-ssh.sh
for f in /mnt/us/documents/*SSH.sh; do [ -e "$f" ] && rm -f "$f"; done
chmod +x /mnt/us/legado-kindle/ssh/ssh.sh /mnt/us/legado-kindle/ssh/fbink /mnt/us/documents/ssh-toggle.sh 2>/dev/null || true
echo "== md5 local device =="
md5sum /mnt/us/legado-kindle/ssh/ssh.sh /mnt/us/legado-kindle/icon.png /mnt/us/legado-kindle/ssh/icon-ssh.png /mnt/us/documents/ssh-toggle.sh
echo "== syntax =="
sh -n /mnt/us/legado-kindle/ssh/ssh.sh; echo "ssh_sh_rc=$?"
sh -n /mnt/us/documents/ssh-toggle.sh; echo "toggle_rc=$?"
echo "== status =="
sh /mnt/us/legado-kindle/ssh/ssh.sh status
echo "== docs =="
ls -l /mnt/us/documents/*.sh
echo "== app log =="
tail -5 /mnt/us/legado-kindle/legado.log
