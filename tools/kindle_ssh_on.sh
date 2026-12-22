chmod +x /mnt/us/legado-kindle/ssh/ssh.sh /mnt/us/documents/SSH开关.sh 2>/dev/null || true
sh /mnt/us/legado-kindle/ssh/ssh.sh on
sleep 1
ps -ef | grep dropbear | grep -v grep
tail -5 /mnt/us/legado-kindle/ssh.log 2>/dev/null
