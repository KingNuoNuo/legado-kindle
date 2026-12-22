def load_pgm(path):
    d=open(path,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h]
def art(px,w,x0,y0,x1,y1,sx,sy):
    chars='@%#*+=-:. '
    for y in range(y0,y1,sy):
        row=''
        for x in range(x0,x1,sx):
            s=0; n=0
            for yy in range(y,min(y+sy,y1)):
                for xx in range(x,min(x+sx,x1)):
                    s+=px[yy*w+xx]; n+=1
            v=s/n
            idx=int((255-v)/256*len(chars)); row+=chars[min(idx,len(chars)-1)]
        print(row)
w,h,px=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\shelf8.pgm')
print('SHELF8')
art(px,w,0,0,1272,1696,14,18)
print('samples shelf: page bg(10,500)=',px[500*w+10],'nav bg(10,1680)=',px[1680*w+10],'hero border(56,250)=',px[250*w+56],'hero shadow(600,436)=',px[436*w+600],'cover fill(100,600)=',px[600*w+100],'btn fill(600,1500? no)')
w2,h2,px2=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa3-settings.pgm')
print('SETTINGS')
art(px2,w2,0,0,1272,1250,14,18)
print('samples settings row: inner fill(300,150)=',px2[150*w2+300],'border top(300,104)=',px2[104*w2+300],'shadow(300,190)=',px2[190*w2+300],'btn fill(900,140)=',px2[140*w2+900])
