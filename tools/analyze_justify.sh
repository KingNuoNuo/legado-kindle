cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'cat /mnt/us/y023/s07-reader-s1.pgm' </dev/null > /home/jinyu/justify-s07.pgm
ls -l /home/jinyu/justify-s07.pgm
python3 - <<'PY'
def read_pgm(p):
    d=open(p,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; return int(tok[1]),int(tok[2]),d[i:]
w,h,px=read_pgm('/home/jinyu/justify-s07.pgm')
print('size',w,h)
# find text bands rows with dark pixels in content region x 60..1215, y 110..1560
rows=[]
for y in range(110,1560):
    row=px[y*w+60:y*w+1215]
    dark=sum(1 for v in row if v<80)
    rows.append(dark>5)
bands=[]; start=None
for i,v in enumerate(rows):
    y=i+110
    if v and start is None: start=y
    if not v and start is not None:
        if y-start>=8: bands.append((start,y))
        start=None
if start is not None: bands.append((start,1560))
print('bands',len(bands))
for (a,b) in bands:
    xs=[x for y in range(a,b) for x in range(40,1232) if px[y*w+x]<80]
    if xs: print('band',a,b,'w',b-a,'x',min(xs),max(xs))
PY