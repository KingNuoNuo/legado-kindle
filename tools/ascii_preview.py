import sys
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
    for y in range(y0,y1,sy):
        row=''
        for x in range(x0,x1,sx):
            # min in block (ink)
            mn=255
            for yy in range(y,min(y+sy,y1)):
                for xx in range(x,min(x+sx,x1)):
                    v=px[yy*w+xx]
                    if v<mn: mn=v
            row += ' ' if mn>180 else ('.' if mn>110 else ('+' if mn>50 else '#'))
        print(row)
w,h,px=load_pgm(r'D:\deepseek\legado-kindle\screenshots\kpw6\fa1-shelf.pgm')
print('NAV bar (x0..1272, y1540..1696, sx=12 sy=10)')
art(px,w,0,1540,1272,1696,12,10)
print('SEARCH btn area (x1060..1230,y10..110) sx=2 sy=3')
art(px,w,1060,10,1230,110,2,3)
print('CHIPS area (x40..700,y115..200) sx=5 sy=5')
art(px,w,40,115,700,200,5,5)
