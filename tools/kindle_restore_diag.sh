echo "== date =="; date
echo "== ps =="
ps -ef | grep -E "legado|Xorg|awesome|pillow|framework|reader.lua|dropbear" | grep -v "framework.conf" | grep -v grep | head -30
echo "== proc states =="
for n in Xorg awesome pillowd; do
  for p in $(pidof $n 2>/dev/null); do
    echo "$n pid=$p stat=$(cat /proc/$p/stat 2>/dev/null | awk '{print $3}')"
  done
done
echo "== jobs =="
initctl list 2>/dev/null | grep -E "^(x|framework|pillow|lab126_gui|appmgrd|scanner) " | head
echo "== active =="
lipc-get-prop com.lab126.appmgrd activeApp 2>&1
echo "== log tail =="
tail -15 /mnt/us/legado-kindle/legado.log 2>/dev/null
echo "== fb dump exists =="
ls -l /tmp/legado-fb.dump /tmp/legado-kindle-run 2>&1
