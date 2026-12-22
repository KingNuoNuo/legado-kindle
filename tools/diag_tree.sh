cd /home/jinyu/eink-emulator
echo "== host uptime =="; uptime
echo "== service =="; systemctl status eink-pw186.service --no-pager -l | head -14
echo "== qemu proc =="; ps -eo pid,etime,pcpu,pmem,rss,comm | grep qemu-system || echo none
echo "== listeners =="; ss -ltn | grep -E ':5900|:2222|:2223' || echo none
echo "== qmp =="; timeout 5 python3 scripts/eink-qmp.py --machine pw186 status 2>&1 | head -5
echo "== serial tail =="; tail -25 machines/pw186/pw186.serial.log | tr -d '\r'
echo "== serial milestones =="; grep -a -E 'framework:starting|KPP|fs99|sys99|Unmounting|login:|kernel panic|Oops|watchdog' machines/pw186/pw186.serial.log | tail -15