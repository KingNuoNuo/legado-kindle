import os
base = r'D:\deepseek\legado-kindle\screenshots\real038'
def load(p):
    d=open(p,'rb').read(); parts=d.split(b'\n',3); w,h=map(int,parts[1].split()); return w,h,parts[3]
def dbox(d,W,x,y,w,h,th=128):
    mnx=10**9;mxx=-1;mny=10**9;mxy=-1;c=0
    for yy in range(y,y+h):
        row=d[yy*W+x:yy*W+x+w]
        for i,v in enumerate(row):
            if v<th:
                c+=1; xx=x+i
                if xx<mnx:mnx=xx
                if xx>mxx:mxx=xx
                if yy<mny:mny=yy
                if yy>mxy:mxy=yy
    return c,(mnx,mny,mxx,mxy) if c else None
W,H,a=load(os.path.join(base,'rv1-reader.pgm'))
for n in ['rv1-reader','rv2-marked','rv3-toc','rv4-layout','rv5-bright']:
    _,_,d=load(os.path.join(base,n+'.pgm'))
    print('====',n)
    print(' rule94(600)=',d[94*W+600],' bg40(600)=',d[40*W+600],' bar1550:',d[1550*W+10],d[1550*W+600],d[1550*W+1260],' y1557(600)=',d[1557*W+600])
    print(' top title dark:', dbox(d,W,110,4,880,86), 'right dark:', dbox(d,W,980,0,292,96))
    print(' bookmark interior dark:', dbox(d,W,1000,20,130,56))
    print(' info:', dbox(d,W,40,1560,480,132), ' tools:', dbox(d,W,526,1560,690,132), ' margin1500..1548:', dbox(d,W,40,1500,1200,48))
    for i in range(5):
        tx=526+i*138
        print('  tool',i, dbox(d,W,tx+2,1570,136,110), 'sep=', d[1626*W+tx] if i>0 else '-')
    print(' footer bg:', d[1600*W+100], d[1600*W+700], d[1600*W+1100], 'donebg', d[1580*W+1100])
    print(' layout rule910(600)=', d[910*W+600], ' panel1550(10)=', d[1550*W+10])
