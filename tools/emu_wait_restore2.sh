cd /home/jinyu/eink-emulator
sleep 25
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'echo kpp=$(pidof KPPMainApp); ps -ef | grep -E "power-ready|kindle" | grep -v grep | cut -c1-100 | head -3; echo "powerd=$(lipc-get-prop com.lab126.powerd state)"; echo "screensaver=$(lipc-get-prop com.lab126.powerd goingToScreenSaver 2>&1)"'
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/kl-restored2.ppm 2>&1 | tail -1
python3 - <<'PY'
def load(p):
    d=open(p,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:]
w,h,b=load('/home/jinyu/kl-restored2.ppm')
s=b[::77]; print('min',min(s),'max',max(s),'nuniq',len(set(s)))
ch=' .:-=+*#%@'; cols=84; rows=36; out=[]
for ry in range(rows):
    line=''
    for rx in range(cols):
        x0=rx*w//cols; x1=max(x0+1,(rx+1)*w//cols); y0=ry*h//rows; y1=max(y0+1,(ry+1)*h//rows)
        sm=0;n=0
        for y in range(y0,y1,max(1,(y1-y0)//4)):
            for x in range(x0,x1,max(1,(x1-x0)//4)):
                k=(y*w+x)*3; sm+=b[k]; n+=1
        v=sm/max(n,1); line+=ch[min(len(ch)-1,int((255-v)/256*len(ch)))]
    out.append(line)
print('\n'.join(out))
PY
