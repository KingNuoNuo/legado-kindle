echo "== date =="; date
echo "== version =="
grep -A2 '"version"' /mnt/us/kmc/kpm/packages/legado-kindle/manifest.json 2>/dev/null | head -4
echo "== ps =="
ps -ef | grep -E "legado|Xorg|awesome|pillow|framework|reader.lua" | grep -v "framework.conf" | grep -v grep | head -20
echo "== jobs =="
initctl list 2>/dev/null | grep -E "^(x|framework|pillow|lab126_gui) "
echo "== config =="
cat /mnt/us/legado-kindle/config.json 2>/dev/null; echo
echo "== log tail 80 =="
tail -80 /mnt/us/legado-kindle/legado.log 2>/dev/null
echo "== active =="
lipc-get-prop com.lab126.appmgrd activeApp 2>&1
