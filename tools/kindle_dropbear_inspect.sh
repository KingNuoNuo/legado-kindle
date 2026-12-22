echo "== dropbear procs =="
ps -ef | grep dropbear | grep -v grep
for p in $(pidof dropbear); do
  echo "PID=$p cwd=$(readlink /proc/$p/cwd 2>/dev/null)"
  tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null; echo
done
echo "== help =="
/mnt/us/koreader/dropbear -h 2>&1 | head -45
echo "== files =="
ls -la /mnt/us/koreader/dropbear /mnt/us/koreader/dropbearkey 2>&1
find /mnt/us/koreader -maxdepth 3 \( -name "*host_key*" -o -name "authorized_keys" -o -name "*.pid" \) 2>/dev/null | head -20
ls -la /mnt/us/koreader/settings/ssh 2>/dev/null
ls -la /mnt/us/koreader/etc/dropbear 2>/dev/null
echo "== deps =="
ldd /mnt/us/koreader/dropbear 2>&1 | head
echo "== system ssh =="
which dropbear sshd ssh scp wget 2>&1
