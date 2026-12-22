cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== SERVICE ==="
systemctl is-active eink-pw186.service; systemctl show eink-pw186.service -p MainPID --value
echo "=== SERIAL INFO TAIL ==="
grep -a -E "^(info|debug|err) " machines/pw186/pw186.serial.log | tail -12 | tr -d "\r" | cut -c1-170
echo "=== SERIAL HOME MARKERS ==="
grep -a -E "Showing KPP|booklet.home|home.*start|framework:starting|framework:started" machines/pw186/pw186.serial.log | tail -8 | tr -d "\r" | cut -c1-170
echo "=== GUEST ==="
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2222 root@127.0.0.1 'echo VER=$(cat /etc/version.txt 2>/dev/null); uptime; cat /proc/loadavg; ps -ef 2>/dev/null | grep -E "java|KPPMainApp|pillowd|awesome|Xorg|opkg" | grep -v grep | cut -c1-120 | head -8; ls /mnt/us | head -8' 2>&1 | head -20
echo "=== SCREENDUMP ==="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw5202-check.ppm 2>&1 | tail -1
python3 - <<'PY'
import os
p='/home/jinyu/pw5202-check.ppm'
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
    s=px[0::77]
    print('size',w,h,'min',min(s),'max',max(s),'nuniq',len(set(s)))
    ch=' .:-=+*#%@'; cols=80; rows=30
    out=[]
    for ry in range(rows):
        line=''
        for rx in range(cols):
            x0=rx*w//cols; x1=max(x0+1,(rx+1)*w//cols)
            y0=ry*h//rows; y1=max(y0+1,(ry+1)*h//rows)
            sm=0;n=0
            for y in range(y0,y1,max(1,(y1-y0)//4)):
                for x in range(x0,x1,max(1,(x1-x0)//4)):
                    k=(y*w+x)*3; sm+=px[k]; n+=1
            v=sm/max(n,1); line+=ch[min(len(ch)-1,int((255-v)/256*len(ch)))]
        out.append(line)
    print('\n'.join(out))
PY
