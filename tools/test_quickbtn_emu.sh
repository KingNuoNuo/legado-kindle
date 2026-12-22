#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
cat > /home/jinyu/script_qb_emu.txt <<'EOF'
wait 500
tap 180 600
wait 2600
tap 636 848
wait 1000
tap 1009 1626
wait 900
dump /mnt/us/y023/qb1-panel.pgm
tap 883 1591
wait 900
dump /mnt/us/y023/qb2-brightoff.pgm
tap 883 1591
wait 900
dump /mnt/us/y023/qb3-brightback.pgm
tap 750 1659
wait 900
dump /mnt/us/y023/qb4-warm1.pgm
tap 883 1659
wait 900
dump /mnt/us/y023/qb5-warmoff.pgm
tap 883 1659
wait 900
dump /mnt/us/y023/qb6-warmback.pgm
tap 638 1659
wait 700
tap 1096 1620
wait 900
dump /mnt/us/y023/qb7-after.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; rm -f /mnt/us/y023/qb*.pgm; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script_qb_emu.txt root@127.0.0.1:/mnt/us/y023/script_qb_emu.txt </dev/null
timeout 50 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/script_qb_emu.txt > /mnt/us/y023/runQB.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" runQB.log | head -3; grep -a "script tap" runQB.log | tail -12' </dev/null 2>&1 | tail -16
timeout 60 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/qb1-panel.pgm root@127.0.0.1:/mnt/us/y023/qb2-brightoff.pgm root@127.0.0.1:/mnt/us/y023/qb3-brightback.pgm root@127.0.0.1:/mnt/us/y023/qb4-warm1.pgm root@127.0.0.1:/mnt/us/y023/qb5-warmoff.pgm root@127.0.0.1:/mnt/us/y023/qb6-warmback.pgm root@127.0.0.1:/mnt/us/y023/qb7-after.pgm /home/jinyu/ </dev/null 2>&1 | tail -1
cat > /tmp/an_qb.py <<'PYEOF'
def load(n):
    d=open('/home/jinyu/'+n+'.pgm','rb').read(); p=d.split(b'\n',3); w,h=map(int,p[1].split()); return w,h,p[3]
def box(d,W,x,y,w,h,th=128):
    c=0; mnx=10**9; mxx=-1; mny=10**9; mxy=-1
    for yy in range(y,y+h):
        for i,v in enumerate(d[yy*W+x:yy*W+x+w]):
            if v<th:
                c+=1; xx=x+i
                if xx<mnx:mnx=xx
                if xx>mxx:mxx=xx
                if yy<mny:mny=yy
                if yy>mxy:mxy=yy
    return c,(mnx,mny,mxx,mxy) if c else None
def diff(a,b): return sum(1 for x,y in zip(a,b) if x!=y)
files={}
for n in ['qb1-panel','qb2-brightoff','qb3-brightback','qb4-warm1','qb5-warmoff','qb6-warmback','qb7-after']:
    W,H,d=load(n); files[n]=d
for n,d in files.items():
    r1=[x for x in range(240,570) if d[1591*W+x]==0]
    r2=[x for x in range(240,570) if d[1659*W+x]==0]
    print(n,'lbl1=',box(d,W,40,1560,190,62)[1] and box(d,W,40,1560,190,62)[0],
          'bar1=',(min(r1),max(r1),len(r1)) if r1 else None,
          'quick1=',box(d,W,810,1560,146,62),
          'lbl2=',box(d,W,40,1628,190,62)[0],
          'bar2=',(min(r2),max(r2),len(r2)) if r2 else None,
          'quick2=',box(d,W,810,1628,146,62),
          'done=',d[1620*W+1096],'rowbtn1=',d[1570*W+640],d[1570*W+750],'rowbtn2=',d[1638*W+640],d[1638*W+750])
print('diff qb1/qb3=',diff(files['qb1-panel'],files['qb3-brightback']),'qb4/qb6=',diff(files['qb4-warm1'],files['qb6-warmback']))
PYEOF
python3 /tmp/an_qb.py
