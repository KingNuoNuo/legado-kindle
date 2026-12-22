cd /home/jinyu/eink-emulator
echo "=== SERIAL HOME LINES ==="
grep -a -E "Showing KPP|booklet|home|Home|appmgrd.*start" machines/pw186/pw186.serial.log | tail -12 | tr -d "\r" | cut -c1-180
echo "=== SCREEN ASCII ==="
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
    i+=1; w,h=int(tok[1]),int(tok[2]); maxv=int(tok[3])
    return w,h,d[i:]
w,h,px=read_ppm('/home/jinyu/pw5202-home2.ppm')
print('size',w,h,'bytes',len(px))
ch=' .:-=+*#%@'
cols=80; rows=32
out=[]
for ry in range(rows):
    line=''
    for rx in range(cols):
        x0=rx*w//cols; x1=max(x0+1,(rx+1)*w//cols)
        y0=ry*h//rows; y1=max(y0+1,(ry+1)*h//rows)
        s=0;n=0
        for y in range(y0,y1,max(1,(y1-y0)//4)):
            for x in range(x0,x1,max(1,(x1-x0)//4)):
                k=(y*w+x)*3; s+=px[k]; n+=1
        v=s/max(n,1)
        line+=ch[min(len(ch)-1,int((255-v)/256*len(ch)))]
    out.append(line)
print('\n'.join(out))
PY
echo "=== FINAL STATE ==="
systemctl is-active eink-pw186.service
date
