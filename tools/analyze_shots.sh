cd /home/jinyu/native-shots
python3 - <<'PY'
import subprocess, os
def read_ppm(p):
    d=open(p,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h*3]
for fn in sorted(os.listdir('.'), key=lambda x:int(x.split('-')[1].split('.')[0])):
    p=fn
    w,h,b=read_ppm(p)
    def dark(x0,y0,x1,y1):
        s=0;n=0
        for y in range(y0,y1,4):
            for x in range(x0,x1,4):
                k=(y*w+x)*3
                if b[k]<128: s+=1
                n+=1
        return round(s/n,2)
    try:
        txt=subprocess.check_output(['tesseract',p,'stdout'],stderr=subprocess.DEVNULL,timeout=15).decode('utf-8','replace')
        txt=' '.join(txt.split())[:90]
    except Exception as e:
        txt='ERR'
    print(fn, 'body',dark(50,100,1220,1500),'bottom',dark(0,1500,1272,1696),'top',dark(0,0,1272,100),'nav0',dark(10,1560,300,1680),'|',txt)
PY