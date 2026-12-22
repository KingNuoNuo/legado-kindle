cd /home/jinyu/eink-emulator
rm -rf firmware/versions/kindle-paperwhite-6/5.17.1.0.4
rm -f /home/jinyu/rootfs-5.17.1.0.4.orig.img /home/jinyu/get_fw.sh /home/jinyu/par_dl.py
rm -f /home/jinyu/pw12-*.ppm /home/jinyu/pw186-shot*.ppm /home/jinyu/pw186-final*.ppm
rm -rf /tmp/l18
echo "== remaining firmware =="
ls firmware/versions/kindle-paperwhite-6/ 2>/dev/null
echo "== service still healthy =="
systemctl is-active eink-pw186.service
ss -ltn | grep ':5900'
ls -lh machines/pw186/disk.qcow2