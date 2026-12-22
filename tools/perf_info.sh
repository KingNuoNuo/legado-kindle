cd /home/jinyu/eink-emulator
echo "== host cpu =="; lscpu | grep -E 'Model name|^CPU\(s\)|Thread|Core|Flags' | head -6
echo "== guest cpus =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'grep -c ^processor /proc/cpuinfo; cat /proc/loadavg' 2>&1 | tail -3
echo "== qmp cpus =="
python3 scripts/eink-qmp.py --machine pw186 status 2>&1 | head -3
echo "== checkpoint docs =="
sed -n '116,160p' docs/storage.md