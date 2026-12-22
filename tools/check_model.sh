export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
for m in kindle-paperwhite-6 kindle-basic-2024 kindle-colorsoft kindle-colorsoft-2 kindle-paperwhite-5 kindle-basic-2022; do
  printf "%s 5.17.1: " "$m"
  timeout 40 ./eink versions --model "$m" 2>&1 | grep -c '^5\.17\.1 ' 
done
echo "== dl progress =="
ls -lh build/downloads/ 2>/dev/null | tail -3
tail -2 /home/jinyu/firmware-download.log
echo "== slirp =="
du -sh qemu/subprojects/slirp 2>/dev/null
ps -eo pid,etime,cmd | grep -E 'git clone|meson setup' | grep -v grep | head -3