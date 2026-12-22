#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
cat > /home/jinyu/script_bm_emu.txt <<'EOF'
wait 500
tap 192 600
wait 2500
dump /mnt/us/y023/bm1.pgm
tap 1068 48
wait 600
dump /mnt/us/y023/bm2.pgm
tap 1068 48
wait 600
dump /mnt/us/y023/bm3.pgm
tap 1147 1626
wait 600
tap 78 48
wait 600
dump /mnt/us/y023/bm4-shelf.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script_bm_emu.txt root@127.0.0.1:/mnt/us/y023/script_bm_emu.txt </dev/null
timeout 40 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/script_bm_emu.txt > /mnt/us/y023/runBM.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" runBM.log | head -3; grep -a "script tap" runBM.log | tail -6' </dev/null 2>&1 | tail -15
timeout 40 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/bm1.pgm root@127.0.0.1:/mnt/us/y023/bm2.pgm root@127.0.0.1:/mnt/us/y023/bm3.pgm root@127.0.0.1:/mnt/us/y023/bm4-shelf.pgm /home/jinyu/ </dev/null 2>&1 | tail -1
cat > /tmp/an_bm.py <<'PYEOF'
def load(p):
    d=open(p,'rb').read(); parts=d.split(b'\n',3); w,h=map(int,parts[1].split()); return w,h,parts[3]
for name in ['bm1.pgm','bm2.pgm','bm3.pgm','bm4-shelf.pgm']:
    W,H,d=load('/home/jinyu/'+name)
    # find border pixels 187 in top right
    xs=[]; ys=[]
    for y in range(0,96):
        for x in range(960,1272):
            if d[y*W+x]==187: xs.append(x); ys.append(y)
    bx=(min(xs),min(ys),max(xs),max(ys)) if xs else None
    # dark pixels inside bookmark box interior
    cnt=0; vals={}
    if bx:
        for y in range(bx[1]+4, bx[3]-3):
            for x in range(bx[0]+4, bx[2]-3):
                v=d[y*W+x]
                if v<128: cnt+=1
                vals[v]=vals.get(v,0)+1
    # message area in reader body bottom
    msg=0
    for y in range(1500,1548):
        for x in range(40,900):
            if d[y*W+x]<128: msg+=1
    # top right text bbox
    print(name, 'border187 bbox=', bx, 'bookmark dark=', cnt, 'msg dark=', msg, 'top-right hist keys=', sorted(vals.keys()))
PYEOF
python3 /tmp/an_bm.py
