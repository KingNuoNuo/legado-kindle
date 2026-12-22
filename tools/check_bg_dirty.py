from collections import Counter
def stats(p):
    d=open(p,'rb').read()
    i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); px=d[i:i+w*h]
    # background sample region: gap between text lines? use right margin and top area
    bg = Counter(px[0:w*20])  # top 20 rows
    print(p, 'top20 rows values:', bg.most_common(6))
    # whole page histogram top values
    allc = Counter(px)
    print(' page top:', allc.most_common(10))
    # sample a blank area at bottom band y 1540..1600
    area = px[1540*w:1600*w]
    print(' blank band:', Counter(area).most_common(5))
for p in ['D:\\deepseek\\legado-kindle\\screenshots\\books\\real-jr2-reader.pgm','D:\\deepseek\\legado-kindle\\screenshots\\books\\real-jr3-page2.pgm','D:\\deepseek\\legado-kindle\\screenshots\\books\\real-jr1-shelf.pgm']:
    stats(p)
