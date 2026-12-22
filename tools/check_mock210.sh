echo ===script023===; cat /home/jinyu/script023.txt 2>/dev/null | head -40
echo ===mock.json===; head -c 1200 /home/jinyu/mock.json 2>/dev/null; echo
echo ===mock_source_server===; head -60 /home/jinyu/mock_source_server.py 2>/dev/null
echo ===guest===; cd /home/jinyu/eink-emulator; KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"; timeout 10 ssh $KEY -p 2222 root@127.0.0.1 'echo alive; ls /mnt/us | head' 2>&1 | head -8