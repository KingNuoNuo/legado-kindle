cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
# stop any old instance
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'pkill -f legado-kindle || true; sleep 1; rm -f /tmp/legado.log /tmp/legado.pid' 2>/dev/null
timeout 10 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us; nohup ./legado-kindle/legado-kindle --data /mnt/us/legado-kindle >/tmp/legado.log 2>&1 & echo $! > /tmp/legado.pid; echo started pid=$(cat /tmp/legado.pid)' 2>&1 | tail -2
sleep 18
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'echo PID=$(cat /tmp/legado.pid); ps | grep legado | grep -v grep; echo LOG:; cat /tmp/legado.log; free -m | head -2' 2>&1 | tail -12
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/app-shelf.ppm >/dev/null 2>&1
python3 - <<'PY'
def read_ppm(p):
    d=open(p,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h*3]
w,h,b=read_ppm('/home/jinyu/app-shelf.ppm')
def avg(x0,y0,x1,y1):
    s=0;n=0
    for y in range(y0,y1,5):
        for x in range(x0,x1,5):
            k=(y*w+x)*3; s+=b[k]; n+=1
    return round(s/n,1)
print('screen avg',avg(0,0,w,h),'card1',avg(80,150,400,420),'nav0',avg(20,1570,290,1680),'nav1',avg(340,1570,610,1680))
PY
scp -O -q $KEY -P 2222 root@127.0.0.1:/tmp/legado.log /home/jinyu/legado.log 2>/dev/null || true