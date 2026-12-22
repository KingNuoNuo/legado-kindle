cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'md5sum /mnt/us/y023/a*.pgm; echo ---LOG---; tail -45 /mnt/us/y023/runA.log | cut -c1-200' </dev/null 2>&1 | tail -60