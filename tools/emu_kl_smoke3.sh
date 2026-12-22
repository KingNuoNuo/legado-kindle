cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
sleep 20
echo "=== ps ==="
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'ps -ef | grep -E "kindle-legado|kindle-session|open-reader|fb-session|framework-session|power-session|screen-refresh" | grep -v grep | cut -c1-130 | head -12'
echo "=== launch.log tail ==="
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'tail -25 /var/local/kindle-legado/launch.log 2>/dev/null | cut -c1-180'
echo "=== screendump ==="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/kl-smoke3.ppm 2>&1 | tail -1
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
w,h,a=load('/home/jinyu/kl-smoke.ppm')
_,_,b=load('/home/jinyu/kl-smoke3.ppm')
diff=sum(1 for x,y in zip(a[::97],b[::97]) if x!=y)
print('diff_sample', diff, 'of', len(a[::97]), 'min', min(b), 'max', max(b))
ch=' .:-=+*#%@'; cols=80; rows=30; out=[]
for ry in range(rows):
    line=''
    for rx in range(cols):
        x0=rx*w//cols; x1=max(x0+1,(rx+1)*w//cols); y0=ry*h//rows; y1=max(y0+1,(ry+1)*h//rows)
        s=0;n=0
        for y in range(y0,y1,max(1,(y1-y0)//4)):
            for x in range(x0,x1,max(1,(x1-x0)//4)):
                k=(y*w+x)*3; s+=b[k]; n+=1
        v=s/max(n,1); line+=ch[min(len(ch)-1,int((255-v)/256*len(ch)))]
    out.append(line)
print('\n'.join(out))
PY
