cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
python3 scripts/eink-qmp.py --machine pw186 tap 250 300 2>&1 | tail -2
sleep 2
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'cat /tmp/legado.log | tail -8' 2>&1 | tail -8
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/app-reader.ppm >/dev/null 2>&1
scp -O -q $KEY -P 2222 root@127.0.0.1:/tmp/legado.log /home/jinyu/legado.log 2>/dev/null
python3 - <<'PY'
def read_ppm(p):
    d=open(p,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h*3]
w,h,b=read_ppm('/home/jinyu/app-reader.ppm')
def dark(x0,y0,x1,y1):
    s=0;n=0
    for y in range(y0,y1,3):
        for x in range(x0,x1,3):
            k=(y*w+x)*3
            if b[k]<128: s+=1
            n+=1
    return round(s/n,3)
print('reader regions: header',dark(0,0,w,84),'body',dark(56,154,1216,1500),'footer',dark(0,1600,w,h))
PY