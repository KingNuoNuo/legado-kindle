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
print('settings row1 top-left corner (48,104):', [px[(104+dy)*w+(48+dx)] for dy,dx in [(0,0),(1,1),(3,3),(5,5),(0,8),(8,0)]])
w2,h2,px2=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa5-menu.pgm')
print('menu button (60,890) corner:', [px2[(890+dy)*w2+(60+dx)] for dy,dx in [(0,0),(1,1),(4,4),(8,8),(0,10),(10,0)]])
print('menu panel top edge (0,870)/(2,872):', px2[870*w2+0], px2[872*w2+2])
w3,h3,px3=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa2-search.pgm')
print('search input corner (40,112):', [px3[(112+dy)*w3+(40+dx)] for dy,dx in [(0,0),(2,2),(4,4),(6,6),(0,8),(8,0)]])
