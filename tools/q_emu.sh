KEY="-i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
ssh $KEY -p 2222 root@127.0.0.1 'grep -E "\"title\"|\"last_read\"|\"chapter_count\"|\"added_at\"" /mnt/us/y023/data/library.json' </dev/null 2>&1
