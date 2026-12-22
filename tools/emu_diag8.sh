cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "--- CrashRecovery/init since 09:00 ---"
grep -a -E "090[0-9][0-9]" /var/log/messages | grep -i -E "CrashRecovery|CrashLoop|init\.exe|killed by|terminated|lab126_gui|pillow" | grep -v "lipc-get-prop" | tail -25 | cut -c1-200
'
