cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
sleep 70
echo "=== GUEST STATE ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'cat /proc/loadavg; for p in 11294 11754; do [ -d /proc/$p ] && echo "$p $(cut -d" " -f14,15 /proc/$p/stat) $(tr "\0" " " < /proc/$p/cmdline | cut -c1-70)"; done; grep -a "KPPMainApp" /var/log/messages | head -20 | cut -c1-190'
echo "=== DUMP4 ==="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw5202-home5.ppm 2>&1 | tail -1
python3 - <<'PY'
d=open('/home/jinyu/pw5202-home5.ppm','rb').read(); i=0; tok=[]
while len(tok)<4:
    while d[i:i+1].isspace(): i+=1
    j=i
    while not d[j:j+1].isspace(): j+=1
    tok.append(d[i:j]); i=j
i+=1; w,h=int(tok[1]),int(tok[2]); px=d[i:]
s=px[0::77]
print('min',min(s),'max',max(s),'nuniq',len(set(s)))
PY
