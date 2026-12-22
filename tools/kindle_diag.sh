echo "== date =="
date
echo "== ps =="
ps -ef | grep -E "legado|run.sh|Xorg|framework|dropbear|koreader|luajit" | grep -v grep
echo "== jobs =="
initctl status x 2>&1
initctl status framework 2>&1
initctl status lab126_gui 2>&1
echo "== log =="
tail -50 /mnt/us/legado-kindle/legado.log 2>/dev/null
echo "== real-run.out =="
cat /tmp/real-run.out 2>/dev/null
echo "== data files =="
ls -la /mnt/us/legado-kindle
echo "== active =="
lipc-get-prop com.lab126.appmgrd activeApp 2>&1
echo "== fb holders =="
for p in /proc/[0-9]*; do
  pid=${p#/proc/}
  for fd in $p/fd/*; do
    t=$(readlink "$fd" 2>/dev/null)
    case "$t" in
      /dev/fb0|/dev/input/event1) echo "$pid $(cat $p/comm 2>/dev/null) -> $t";;
    esac
  done
done 2>/dev/null | sort -u
