cd /home/jinyu/eink-emulator
sleep 80
echo "=== SERIAL INFO TAIL ==="
grep -a -E "^(info|debug|err) " machines/pw186/pw186.serial.log | tail -18 | tr -d "\r" | cut -c1-170
echo "=== GUEST ==="
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'uptime; top -b -n 1 2>/dev/null | sed -n "7,12p"'
echo "=== DUMP2 ==="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw5202-home3.ppm 2>&1 | tail -1
python3 - <<'PY'
def read_ppm(p):
    d=open(p,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#':
            i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:]
w,h,px=read_ppm('/home/jinyu/pw5202-home3.ppm')
mn=min(px[0::99]); mx=max(px[0::99])
print('size',w,h,'min',mn,'max',mx)
ch=' .:-=+*#%@'; cols=80; rows=32; out=[]
for ry in range(rows):
    line=''
    for rx in range(cols):
        x0=rx*w//cols; x1=max(x0+1,(rx+1)*w//cols)
        y0=ry*h//rows; y1=max(y0+1,(ry+1)*h//rows)
        s=0;n=0
        for y in range(y0,y1,max(1,(y1-y0)//4)):
            for x in range(x0,x1,max(1,(x1-x0)//4)):
                k=(y*w+x)*3; s+=px[k]; n+=1
        v=s/max(n,1); line+=ch[min(len(ch)-1,int((255-v)/256*len(ch)))]
    out.append(line)
print('\n'.join(out))
PY
