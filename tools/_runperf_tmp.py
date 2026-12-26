import sys
sys.path.insert(0, r'D:\deepseek\legado-kindle\tools')
import wt
client = wt.connect()
def rex(cmd, timeout=300):
    stdin, stdout, stderr = client.exec_command(cmd, timeout=timeout)
    return stdout.read().decode('utf-8','replace'), stderr.read().decode('utf-8','replace'), stdout.channel.recv_exit_status()
script = r'''
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -p 2224 root@127.0.0.1 'rm -rf /mnt/us/legado-kindle/data/data; /mnt/us/legado-kindle/bin/legado-kindle --list 2>&1 | head -3; echo ---; /mnt/us/legado-kindle/bin/legado-kindle --data /mnt/us/legado-kindle --list 2>&1 | head -3'
cat > /tmp/perf_script.txt <<'EOF'
wait 2500
tap 1113 1618
wait 2500
dump /mnt/us/legado-kindle/shot_settings.pgm
tap 159 1618
wait 2500
dump /mnt/us/legado-kindle/shot_shelf.pgm
EOF
scp -O -q $KEY -P 2224 /tmp/perf_script.txt root@127.0.0.1:/tmp/perf_script.txt
timeout 180 ssh $KEY -p 2224 root@127.0.0.1 'pkill -x legado-kindle 2>/dev/null || true; sleep 1; cd /mnt/us/legado-kindle; timeout 150 ./bin/legado-kindle --script /tmp/perf_script.txt > /mnt/us/legado-kindle/logs/perf_script.log 2>&1; echo rc=$?; grep -a -E "started: books|timing|dump" /mnt/us/legado-kindle/logs/perf_script.log | tail -12; ls -l /mnt/us/legado-kindle/shot_*.pgm'
timeout 60 ssh $KEY -p 2224 root@127.0.0.1 'cat /mnt/us/legado-kindle/shot_settings.pgm' > /home/jinyu/shot_settings.pgm
timeout 60 ssh $KEY -p 2224 root@127.0.0.1 'cat /mnt/us/legado-kindle/shot_shelf.pgm' > /home/jinyu/shot_shelf.pgm
'''
out, err, rc = rex(script, 400)
print(out[-2500:]); print("ERR", err[-500:])
client.close()
