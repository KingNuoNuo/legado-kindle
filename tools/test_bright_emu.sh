#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
cat > /home/jinyu/script_bw_emu.txt <<'EOF'
wait 500
tap 180 600
wait 2600
tap 636 848
wait 1000
tap 1009 1626
wait 900
dump /mnt/us/y023/bw1-bright.pgm
tap 812 1659
wait 700
dump /mnt/us/y023/bw2-warmplus.pgm
tap 708 1659
wait 600
tap 708 1591
wait 700
dump /mnt/us/y023/bw3-brightminus.pgm
tap 812 1591
wait 600
tap 1048 1620
wait 800
dump /mnt/us/y023/bw4-after.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; rm -f /mnt/us/y023/bw*.pgm; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script_bw_emu.txt root@127.0.0.1:/mnt/us/y023/script_bw_emu.txt </dev/null
timeout 45 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/script_bw_emu.txt > /mnt/us/y023/runBW.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" runBW.log | head -3; grep -a "script tap" runBW.log | tail -10' </dev/null 2>&1 | tail -14
timeout 50 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/bw1-bright.pgm root@127.0.0.1:/mnt/us/y023/bw2-warmplus.pgm root@127.0.0.1:/mnt/us/y023/bw3-brightminus.pgm root@127.0.0.1:/mnt/us/y023/bw4-after.pgm /home/jinyu/ </dev/null 2>&1 | tail -1
cat > /tmp/an_bw.py <<'PYEOF'
def load(n):
    d=open('/home/jinyu/'+n+'.pgm','rb').read(); p=d.split(b'\n',3); w,h=map(int,p[1].split()); return w,h,p[3]
def box(d,W,x,y,w,h,th=128):
    c=0; mins=[10**9,10**9]; maxs=[-1,-1]
    for yy in range(y,y+h):
        row=d[yy*W+x:yy*W+x+w]
        for i,v in enumerate(row):
            if v<th:
                c+=1; xx=x+i
                mins[0]=min(mins[0],xx); mins[1]=min(mins[1],yy)
                maxs[0]=max(maxs[0],xx); maxs[1]=max(maxs[1],yy)
    return c, tuple(mins+maxs) if c else None
def diff(a,b): return sum(1 for x,y in zip(a,b) if x!=y)
W,H,b1=load('bw1-bright'); _,_,b2=load('bw2-warmplus'); _,_,b3=load('bw3-brightminus'); _,_,b4=load('bw4-after')
for name,d in [('bw1',b1),('bw2',b2),('bw3',b3),('bw4',b4)]:
    print(name,'rule94=',d[94*W+600],'bar1550=',d[1550*W+10],d[1550*W+1260],'row1 label=',box(d,W,40,1560,210,62),'row2 label=',box(d,W,40,1628,210,62))
    # bar dark fill extents rows y=1591 and 1659
    r1=[x for x in range(270,640) if d[1591*W+x]==0]
    r2=[x for x in range(270,640) if d[1659*W+x]==0]
    print('   bar1 fill max=',max(r1) if r1 else None,'count=',len(r1),'bar2 fill max=',max(r2) if r2 else None,'count=',len(r2),'btn1 bg=',d[1570*W+680],d[1570*W+780],'btn2 bg=',d[1638*W+680],d[1638*W+780],'done=',d[1620*W+1050],'tools?',box(d,W,526,1560,690,132)[0])
print('diff b1/b2=',diff(b1,b2),'b1/b3=',diff(b1,b3),'b1/b4=',diff(b1,b4))
PYEOF
python3 /tmp/an_bw.py
