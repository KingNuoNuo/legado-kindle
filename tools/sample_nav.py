def load_pgm(path):
    d=open(path,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h]
w,h,px=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\shelf8.pgm')
for x in [0,10,50,78,79,90,100,150,158,159,240,318,400,700,1000,1271]:
    print(x, [px[y*w+x] for y in [1540,1543,1550,1560,1600,1660,1690,1695]])
