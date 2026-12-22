cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2222 root@127.0.0.1 'echo "=== EMU documents names ==="; ls /mnt/us/documents | cat -v; echo "=== EMU sh head ==="; for f in /mnt/us/documents/*.sh; do echo "FILE: $f"; head -c 300 "$f"; echo; echo "---"; done; echo "=== EMU k2 ==="; cat /mnt/us/extensions/k2/config.xml; echo; cat /mnt/us/extensions/k2/menu.json; echo; cat /mnt/us/extensions/k2/launch.sh' 2>&1 | head -60
