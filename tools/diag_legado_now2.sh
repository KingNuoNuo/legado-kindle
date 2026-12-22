cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2222 root@127.0.0.1 'bash -s' <<'EOS' 2>&1 | head -80
echo "=== PS ==="
ps -ef 2>/dev/null | grep -i -E "legado|eink-rs|run.sh" | grep -v grep | cut -c1-150
echo "=== FILES ==="
ls -la --time-style=+%H:%M /mnt/us/legado-kindle 2>/dev/null | head -15
echo "=== LOG ==="
tail -30 /mnt/us/legado-kindle/legado.log 2>/dev/null | cut -c1-200
echo "=== LIVE OUT ==="
tail -10 /tmp/legado-live.out 2>/dev/null | cut -c1-200
EOS
echo "=== MESSAGES ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'tail -15 /var/log/messages | cut -c1-180'
echo "=== SCREENDUMP ==="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/now-238.ppm 2>&1 | tail -1
python3 - <<'PY'
import os
p='/home/jinyu/now-238.ppm'
if os.path.exists(p):
    d=open(p,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#':
            i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); px=d[i:]
    print('size',w,h,'bytes',len(d))
PY
