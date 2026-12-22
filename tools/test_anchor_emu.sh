#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
cat > /home/jinyu/script_an_emu.txt <<'EOF'
wait 500
tap 488 600
wait 2600
tap 1150 800
wait 800
dump /mnt/us/y023/an1-hidden.pgm
tap 636 848
wait 1000
dump /mnt/us/y023/an2-chrome.pgm
tap 636 848
wait 1000
dump /mnt/us/y023/an3-hidden.pgm
tap 636 848
wait 900
tap 595 1626
wait 900
dump /mnt/us/y023/an4-toc.pgm
tap 400 148
wait 1300
dump /mnt/us/y023/an5-after.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; rm -f /mnt/us/y023/an*.pgm; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script_an_emu.txt root@127.0.0.1:/mnt/us/y023/script_an_emu.txt </dev/null
timeout 45 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/script_an_emu.txt > /mnt/us/y023/runAN.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" runAN.log | head -3; grep -a "script tap" runAN.log | tail -12' </dev/null 2>&1 | tail -16
timeout 60 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/an1-hidden.pgm root@127.0.0.1:/mnt/us/y023/an2-chrome.pgm root@127.0.0.1:/mnt/us/y023/an3-hidden.pgm root@127.0.0.1:/mnt/us/y023/an4-toc.pgm root@127.0.0.1:/mnt/us/y023/an5-after.pgm /home/jinyu/ </dev/null 2>&1 | tail -1
cat > /tmp/an_an.py <<'PYEOF'
def load(n):
    d=open('/home/jinyu/'+n+'.pgm','rb').read(); p=d.split(b'\n',3); w,h=map(int,p[1].split()); return w,h,p[3]
def diff(a,b): return sum(1 for x,y in zip(a,b) if x!=y)
W,H,a1=load('an1-hidden'); _,_,a2=load('an2-chrome'); _,_,a3=load('an3-hidden'); _,_,a4=load('an4-toc'); _,_,a5=load('an5-after')
print('an1==an3 diff=',diff(a1,a3))
print('an1 rule94=',a1[94*W+600],'bar1550=',a1[1550*W+10])
print('an2 rule94=',a2[94*W+600],'bar1550=',a2[1550*W+10],a2[1550*W+1260])
print('an4 toc rule94=',a4[94*W+600],'rule1568=',a4[1568*W+600])
clusters=[]; st=None
for y in range(108,1548):
    on=any(v<128 for v in a4[y*W+120:y*W+1100])
    if on and st is None: st=y
    if not on and st is not None: clusters.append((st,y-1)); st=None
if st is not None: clusters.append((st,1547))
print('an4 toc rows=',len(clusters),'first/last=',(clusters[0],clusters[-1]) if clusters else None)
print('an5 rule94=',a5[94*W+600],'bar1550=',a5[1550*W+10],a5[1550*W+1260])
PYEOF
python3 /tmp/an_an.py
