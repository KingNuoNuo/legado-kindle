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
def show(x0,y0,x1,y1,step=1):
    for y in range(y0,y1,step):
        row=''
        for x in range(x0,x1,step):
            best=255
            for yy in range(y,min(y+step,y1)):
                for xx in range(x,min(x+step,x1)):
                    best=min(best,px[yy*w+xx])
            row += '#' if best<80 else ('+' if best<180 else ' ')
        print(row)
print('SHELF ICON')
show(136,1579,182,1625)
print('DISCOVER ICON')
show(136+318,1579,182+318,1625)
print('SEARCH BTN ICON + TEXT')
show(1100,34,1220,94,2)
