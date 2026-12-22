echo "== qemu git/slirp status =="
ps -eo pid,etime,pcpu,pmem,cmd | grep -E 'git clone|git-remote|index-pack|meson' | grep -v grep | head -8
du -sh /home/jinyu/eink-emulator/qemu/subprojects/slirp 2>/dev/null
ls -la /home/jinyu/eink-emulator/qemu/subprojects/slirp 2>/dev/null | head -5
echo "== network tests =="
for u in https://ftvdb.com/ https://www.amazon.com/ https://gitlab.freedesktop.org/ https://raw.githubusercontent.com/; do
  printf "%s -> " "$u"
  curl -s -o /dev/null -w "%{http_code} %{time_total}s\n" --max-time 15 "$u" || echo "FAIL($?)"
done
echo "== DNS =="
getent hosts ftvdb.com www.amazon.com gitlab.freedesktop.org | head