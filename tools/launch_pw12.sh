export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
nohup bash -c 'export PATH=/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink run pw12 --vnc 0.0.0.0:0 --serial-socket --qmp-socket; echo RUN_RC=$?; date' > /home/jinyu/pw12-run.log 2>&1 < /dev/null &
echo "launcher_pid=$!"
sleep 6
echo "== run log =="
tail -12 /home/jinyu/pw12-run.log
echo "== listeners =="
ss -ltn | grep -E ':5900|:2222|:2223' || echo "no target listeners yet"
echo "== qemu procs =="
ps -eo pid,etime,pcpu,pmem,rss,comm,args | grep -E 'qemu-system-aarch64' | grep -v grep | cut -c1-160 | head -3
echo "== qmp status =="
python3 scripts/eink-qmp.py --machine pw12 status 2>&1 | head -10
echo "== serial log =="
tail -8 machines/pw12/pw12.serial.log 2>&1