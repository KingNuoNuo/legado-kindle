echo "== evtest plain =="
timeout 1 evtest /dev/input/event1 >/tmp/ev1.out 2>&1
echo "plain_rc=$?"
head -15 /tmp/ev1.out
echo "== evtest grab =="
timeout 1 evtest --grab /dev/input/event1 >/tmp/ev2.out 2>&1
echo "grab_rc=$?"
head -15 /tmp/ev2.out
echo "== koreader alive? =="
ps -ef | grep -E "reader.lua|koreader" | grep -v grep | head -5
echo "== koreader input fds =="
ls -l /proc/10077/fd 2>/dev/null | grep -E "input|fb" | head
