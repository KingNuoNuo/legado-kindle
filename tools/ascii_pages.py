def load_pgm(path):
    d=open(path,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h]
w,h,px=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa3-settings.pgm')
def art(px,w,x0,y0,x1,y1,sx,sy):
    for y in range(y0,y1,sy):
        row=''
        for x in range(x0,x1,sx):
            mn=255
            for yy in range(y,min(y+sy,y1)):
                for xx in range(x,min(x+sx,x1)):
                    v=px[yy*w+xx]
                    if v<mn: mn=v
            row += ' ' if mn>180 else ('.' if mn>110 else ('+' if mn>50 else '#'))
        print(row)
print('SETTINGS')
art(px,w,0,0,1272,1250,10,12)
print('READER footer')
w2,h2,px2=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa4-reader.pgm')
art(px2,w2,0,1590,1272,1696,10,8)
print('MENU')
w3,h3,px3=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa5-menu.pgm')
art(px3,w3,0,850,1272,1696,14,14)
