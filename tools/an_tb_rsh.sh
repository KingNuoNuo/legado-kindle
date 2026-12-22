cat > /tmp/an_tb.py <<'PYEOF'
import sys, gzip
def load(p):
    d = open(p,'rb').read()
    # P5\n1272 1696\n255\n
    parts = d.split(b'\n', 3)
    w, h = map(int, parts[1].split())
    data = parts[3]
    return w, h, data
def hist(data, x, y, w, h, W):
    vals = {}
    for yy in range(y, y+h):
        row = data[yy*W + x: yy*W + x + w]
        for v in row:
            vals[v] = vals.get(v, 0) + 1
    return vals
def dark_bbox(data, W, x, y, w, h, th=128):
    minx=10**9; maxx=-1; miny=10**9; maxy=-1; cnt=0
    for yy in range(y, y+h):
        row = data[yy*W + x: yy*W + x + w]
        for i,v in enumerate(row):
            if v < th:
                cnt += 1
                xx = x+i
                if xx<minx: minx=xx
                if xx>maxx: maxx=xx
                if yy<miny: miny=yy
                if yy>maxy: maxy=yy
    if cnt==0: return (0,None)
    return (cnt,(minx,miny,maxx,maxy))
def ascii_art(data, W, x, y, w, h, sx, sy):
    out=[]
    for yy in range(y, y+h, sy):
        line=''
        for xx in range(x, x+w, sx):
            tot=0; n=0
            for dy in range(0,sy,2):
                for dx in range(0,sx,2):
                    if yy+dy<y+h and xx+dx<x+w:
                        tot += data[(yy+dy)*W + xx+dx]; n+=1
            v = tot//max(1,n)
            line += '#' if v<70 else ('+' if v<160 else ('.' if v<240 else ' '))
        out.append(line)
    return '\n'.join(out)
for name in sys.argv[1:]:
    W,H,d = load('/home/jinyu/'+name)
    print('====', name, W, H)
    print('rule(600,94)=', d[94*W+600], 'rule(10,94)=', d[94*W+10], 'bg(600,40)=', d[40*W+600])
    print('topbar dark:', dark_bbox(d,W,0,0,W,94), 'title:', dark_bbox(d,W,105,5,800,86), 'right:', dark_bbox(d,W,980,0,292,96))
    # bookmark interior and button border
    print('right top hist:', {k:v for k,v in sorted(hist(d,980,0,292,96,W).items()) if v>200})
    print('bar row y1550:', {k:v for k,v in sorted(hist(d,0,1550,W,4,W).items()) if v>50})
    print('bar row y1548 left/right:', d[1548*W+10], d[1548*W+600], d[1548*W+1260], 'y1557:', d[1557*W+600])
    print('info:', dark_bbox(d,W,40,1560,480,132), 'tools:', dark_bbox(d,W,526,1560,690,132))
    for i in range(5):
        tx=526+i*138
        print('  tool',i, dark_bbox(d,W,tx+2,1570,136,110), 'sep=', d[1626*W+tx] if i>0 else '-')
    print('footer bg pixels (100,1600)=',d[1600*W+100],'(650,1600)=',d[1600*W+650],'(700,1600)=',d[1600*W+700],'(1100,1600)=',d[1600*W+1100],'(1100,1580)=',d[1580*W+1100])
    print('right footer controls:', dark_bbox(d,W,560,1570,656,110))
    print('message area:', dark_bbox(d,W,60,1500,900,48))
    if name in ('tb1-reader.pgm','tb2-marked.pgm','tb7-bright.pgm','tb10-menu.pgm'):
        print('--- top ascii ---')
        print(ascii_art(d,W,0,0,1272,96,12,8))
        print('--- footer ascii ---')
        print(ascii_art(d,W,0,1540,1272,156,12,8))

PYEOF
python3 /tmp/an_tb.py tb1-reader.pgm tb2-marked.pgm tb3-toc.pgm tb5-layout.pgm tb7-bright.pgm tb8-brightplus.pgm tb10-menu.pgm tb11-center-menu.pgm tb12-shelf.pgm
