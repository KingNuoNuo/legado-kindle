from collections import Counter
d=open(r'D:\deepseek\legado-kindle\screenshots\books\real-jr2-reader.pgm','rb').read()
i=0; tok=[]
while len(tok)<4:
    while d[i:i+1].isspace(): i+=1
    if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
    j=i
    while not d[j:j+1].isspace(): j+=1
    tok.append(d[i:j]); i=j
i+=1; w,h=int(tok[1]),int(tok[2]); px=d[i:i+w*h]
for y in [1540,1541,1542,1550,1560,1580,1600]:
    row=px[y*w:(y+1)*w]
    c=Counter(row)
    print('y',y,'vals',c.most_common(4), 'first40', list(row[:40]))
# also locate 238 pixels in blank band row 1580 columns
row=px[1580*w:1581*w]
pos=[x for x,v in enumerate(row) if v==238]
print('y1580 238 count',len(pos),'first20',pos[:20],'last10',pos[-10:])
