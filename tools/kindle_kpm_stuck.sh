echo "== kpm proc =="
ps -o pid,ppid,stat,wchan,etime,args -p 11531 2>/dev/null
echo "== children =="
ps -ef | grep -E "11531|install.sh|uninstall" | grep -v grep | head
echo "== fds =="
ls -l /proc/11531/fd 2>/dev/null | head -15
echo "== status =="
grep -E "State|Threads" /proc/11531/status 2>/dev/null
echo "== kpm dirs =="
ls -la /mnt/us/kmc/kpm/packages/legado-kindle 2>/dev/null
ls -la /mnt/us/kmc/kpm/packages/tmp 2>/dev/null | head
