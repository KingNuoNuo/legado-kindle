#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
cat > /home/jinyu/script_fin_emu.txt <<'EOF'
wait 500
tap 192 600
wait 2500
dump /mnt/us/y023/f1-reader.pgm
tap 1068 48
wait 600
dump /mnt/us/y023/f2-marked.pgm
tap 1068 48
wait 500
tap 871 1626
wait 800
dump /mnt/us/y023/f3-layout.pgm
tap 1100 1637
wait 600
dump /mnt/us/y023/f4-after-layout.pgm
tap 1009 1626
wait 500
dump /mnt/us/y023/f5-bright.pgm
tap 923 1626
wait 400
dump /mnt/us/y023/f6-brightplus.pgm
tap 1116 1626
wait 500
dump /mnt/us/y023/f7-after-bright.pgm
tap 1147 1626
wait 600
dump /mnt/us/y023/f8-menu.pgm
tap 500 200
wait 500
tap 78 48
wait 600
dump /mnt/us/y023/f9-shelf.pgm
EOF
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/script_fin_emu.txt root@127.0.0.1:/mnt/us/y023/script_fin_emu.txt </dev/null
timeout 45 ssh $KEY -p 2222 root@127.0.0.1 'rm -f /mnt/us/y023/data/config.json; chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; ./legado-kindle --version; ./legado-kindle --data /mnt/us/y023/data --script /mnt/us/y023/script_fin_emu.txt > /mnt/us/y023/runFIN.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" runFIN.log | head -3; cat /mnt/us/y023/data/config.json 2>/dev/null | grep -E "header_font|footer_font|brightness"' </dev/null 2>&1 | tail -12
timeout 40 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/f1-reader.pgm root@127.0.0.1:/mnt/us/y023/f2-marked.pgm root@127.0.0.1:/mnt/us/y023/f3-layout.pgm root@127.0.0.1:/mnt/us/y023/f4-after-layout.pgm root@127.0.0.1:/mnt/us/y023/f5-bright.pgm root@127.0.0.1:/mnt/us/y023/f6-brightplus.pgm root@127.0.0.1:/mnt/us/y023/f7-after-bright.pgm root@127.0.0.1:/mnt/us/y023/f8-menu.pgm root@127.0.0.1:/mnt/us/y023/f9-shelf.pgm /home/jinyu/ </dev/null 2>&1 | tail -1
cat > /tmp/an_fin.py <<'PYEOF'
def load(p):
    d=open(p,'rb').read(); parts=d.split(b'\n',3); w,h=map(int,parts[1].split()); return w,h,parts[3]
def dbox(d,W,x,y,w,h,th=128):
    mnx=10**9;mxx=-1;mny=10**9;mxy=-1;c=0
    for yy in range(y,y+h):
        row=d[yy*W+x:yy*W+x+w]
        for i,v in enumerate(row):
            if v<th:
                c+=1
                xx=x+i
                if xx<mnx:mnx=xx
                if xx>mxx:mxx=xx
                if yy<mny:mny=yy
                if yy>mxy:mxy=yy
    return c,(mnx,mny,mxx,mxy) if c else None
def diff(a,b):
    return sum(1 for x,y in zip(a,b) if x!=y)
W,H,a=load('/home/jinyu/f1-reader.pgm')
files={}
for n in ['f1-reader','f2-marked','f3-layout','f4-after-layout','f5-bright','f6-brightplus','f7-after-bright','f8-menu','f9-shelf']:
    _,_,files[n]=load('/home/jinyu/'+n+'.pgm')
print('v1 topbar right dark',dbox(a,W,980,0,292,96),'bookmark interior dark',dbox(a,W,1040,21,56,54))
print('v2 bookmark interior dark',dbox(files['f2-marked'],W,1040,21,56,54),'msg-margin dark',dbox(files['f2-marked'],W,40,1500,1200,48),'info',dbox(files['f2-marked'],W,40,1560,480,132))
print('v1 margin dark',dbox(a,W,40,1500,1200,48),'info',dbox(a,W,40,1560,480,132))
print('v1 bar', a[1550*W+10], a[1550*W+600], a[1550*W+1260], 'rule94', a[94*W+600])
print('v3 layout rule910', files['f3-layout'][910*W+600], 'footer hidden at 1550', files['f3-layout'][1550*W+10], 'top rule', files['f3-layout'][94*W+600])
print('v4 vs v1 diff', diff(files['f1-reader'],files['f4-after-layout']), 'v4 info', dbox(files['f4-after-layout'],W,40,1560,480,132))
print('v5 bright btn bg', files['f5-bright'][1600*W+700], 'done bg', files['f5-bright'][1600*W+1100], 'barfill-end-ish', [x for x in range(270,631) if files['f5-bright'][1625*W+x]==0][-1:])
print('v6 bright btn bg', files['f6-brightplus'][1600*W+700], 'done bg', files['f6-brightplus'][1600*W+1100], 'barfill-end-ish', [x for x in range(270,631) if files['f6-brightplus'][1625*W+x]==0][-1:], 'msg footer', dbox(files['f6-brightplus'],W,40,1560,480,132))
print('v7 vs v4 diff', diff(files['f4-after-layout'],files['f7-after-bright']), 'v7 info', dbox(files['f7-after-bright'],W,40,1560,480,132))
print('v8 menu top row 1550', {k:list(files['f8-menu'][1550*W+10:1550*W+1272]).count(k) for k in (0,238,255)})
print('v9 shelf rule94', files['f9-shelf'][94*W+600], 'nav bg', files['f9-shelf'][1600*W+100])
PYEOF
python3 /tmp/an_fin.py
