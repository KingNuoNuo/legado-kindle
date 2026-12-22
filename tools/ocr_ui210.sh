cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
scp -O -q $KEY -P 2222 root@127.0.0.1:/tmp/ui.pgm /home/jinyu/ui.pgm
ls -lh /home/jinyu/ui.pgm
echo "== OCR =="
tesseract /home/jinyu/ui.pgm stdout -l eng+chi_sim 2>/dev/null | head -25 || tesseract /home/jinyu/ui.pgm stdout 2>/dev/null | head -25
echo "== pixel stats =="
python3 - <<'PY'
d=open('/home/jinyu/ui.pgm','rb').read()
# parse header P5 w h 255
i=0; tok=[]
while len(tok)<4:
    while d[i:i+1].isspace(): i+=1
    if d[i:i+1]==b'#':
        i=d.index(b'\n',i)+1; continue
    j=i
    while not d[j:j+1].isspace(): j+=1
    tok.append(d[i:j]); i=j
i+=1
w,h=int(tok[1]),int(tok[2]); px=d[i:i+w*h]
print('size',w,h,'len',len(px),'min',min(px),'max',max(px))
# dark pixel ratio in regions
def dark(x0,y0,x1,y1):
    s=0;n=0
    for y in range(y0,y1,3):
        for x in range(x0,x1,3):
            if px[y*w+x] < 128: s+=1
            n+=1
    return round(s/n,3)
print('header',dark(0,0,1272,96),'card1',dark(60,126,420,434),'nav',dark(0,1540,1272,1696))
PY