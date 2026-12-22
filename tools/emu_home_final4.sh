cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'initctl start lab126_gui 2>&1 | head -2; sleep 3; echo "gui=$(initctl status lab126_gui | head -1)"; echo "pillow=$(initctl status pillow | head -1)"; echo "kpp=$(pidof KPPMainApp)"'
sleep 15
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'echo "gui=$(initctl status lab126_gui | head -1)"; echo "pillow=$(initctl status pillow | head -1)"; echo "kpp=$(pidof KPPMainApp) pillowd=$(pidof pillowd)"'
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/kl-home-final4.ppm 2>&1 | tail -1
python3 - <<'PY'
d=open('/home/jinyu/kl-home-final4.ppm','rb').read(); i=0; tok=[]
while len(tok)<4:
    while d[i:i+1].isspace(): i+=1
    j=i
    while not d[j:j+1].isspace(): j+=1
    tok.append(d[i:j]); i=j
i+=1; w,h=int(tok[1]),int(tok[2]); b=d[i:]
s=b[::77]; print('min',min(s),'max',max(s),'nuniq',len(set(s)))
PY
