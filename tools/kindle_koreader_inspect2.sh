echo "== koreader.sh lines 67-112 =="
sed -n '67,112p' /var/tmp/koreader.sh
echo "== lines 214-310 =="
sed -n '214,310p' /var/tmp/koreader.sh
echo "== lines 340-400 =="
sed -n '340,400p' /var/tmp/koreader.sh
echo "== evtest grab test (2s) =="
timeout 2 evtest --grab /dev/input/event1 2>&1 | head -12
echo "evtest_rc=$?"
echo "== ps =="
ps -ef | grep -E "legado|Xorg|reader.lua|framework|awesome|pillow|dropbear" | grep -v grep | head -20
