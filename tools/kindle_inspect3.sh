echo "== koreader procs =="
ps -ef | grep -iE "reader.lua|luajit|koreader" | grep -v grep
echo "== fb/input holders =="
for p in /proc/[0-9]*; do
  pid=${p#/proc/}
  for fd in $p/fd/*; do
    t=$(readlink "$fd" 2>/dev/null)
    case "$t" in
      /dev/fb0|/dev/input/event1) echo "$pid $(cat $p/comm 2>/dev/null) -> $t";;
    esac
  done
done 2>/dev/null | sort -u
echo "== tools =="
for t in pidof pgrep nohup timeout sleep initctl lipc-set-prop; do printf "%s: " $t; which $t 2>/dev/null || echo MISSING; done
echo "== jobs =="
initctl list 2>/dev/null | grep -E "^x |^framework |^lab126_gui |^pillow" | head
echo "== active app =="
lipc-get-prop com.lab126.appmgrd activeApp 2>&1
