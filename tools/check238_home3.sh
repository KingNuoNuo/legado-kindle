cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
sleep 70
echo "=== TOP ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'top -b -n 1 2>/dev/null | sed -n "1,4p;7,11p"'
echo "=== MESSAGES FILTER ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'grep -i -E "KPPMainApp|home|booklet|pillow|exception|error" /var/log/messages 2>/dev/null | tail -20 | cut -c1-200'
echo "=== DUMP3 ==="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw5202-home4.ppm 2>&1 | tail -1
python3 - <<'PY'
d=open('/home/jinyu/pw5202-home4.ppm','rb').read(); i=0; tok=[]
while len(tok)<4:
    while d[i:i+1].isspace(): i+=1
    j=i
    while not d[j:j+1].isspace(): j+=1
    tok.append(d[i:j]); i=j
i+=1; w,h=int(tok[1]),int(tok[2]); px=d[i:]
s=px[0::77]
print('min',min(s),'max',max(s),'unique_sample',len(set(s)))
PY
