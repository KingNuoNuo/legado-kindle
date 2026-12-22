def load_pgm(path):
    d=open(path,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h]
w,h,px=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa1-shelf.pgm')
def show(px,w,x0,y0,x1,y1,step=1):
    for y in range(y0,y1,step):
        row=''
        for x in range(x0,x1,step):
            mn=255
            for yy in range(y,min(y+step,y1)):
                for xx in range(x,min(x+step,x1)):
                    v=px[yy*w+xx]
                    if v<mn: mn=v
            row += '#' if mn<100 else ('+' if mn<200 else ' ')
        print(row)
print('HERO continue button')
show(px,w,940,335,1200,412,2)
w2,h2,px2=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa3-settings.pgm')
print('SETTINGS plus/minus row1')
show(px2,w2,810,104,1200,194,2)
