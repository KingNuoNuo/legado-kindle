import sys, zlib, struct

def read_pgm(path):
    d=open(path,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1
    w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h]

def write_png_gray(path,w,h,px):
    raw=bytearray()
    for y in range(h):
        raw.append(0); raw.extend(px[y*w:(y+1)*w])
    def chunk(tag,data): return struct.pack('>I',len(data))+tag+data+struct.pack('>I',zlib.crc32(tag+data)&0xffffffff)
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,8,0,0,0,0))+chunk(b'IDAT',zlib.compress(bytes(raw),6))+chunk(b'IEND',b'')
    open(path,'wb').write(png)

def ascii_art(w,h,px,cols=72):
    rows=int(cols*h/w*0.5)
    chars=' .:-=+*#%@'
    for ry in range(rows):
        line=''
        for rx in range(cols):
            x0=rx*w//cols; x1=max(x0+1,(rx+1)*w//cols)
            y0=ry*h//rows; y1=max(y0+1,(ry+1)*h//rows)
            s=0;n=0
            for y in range(y0,y1,max(1,(y1-y0)//5)):
                for x in range(x0,x1,max(1,(x1-x0)//5)):
                    s+=px[y*w+x]; n+=1
            v=s/max(n,1)
            line+=chars[min(len(chars)-1,int((255-v)/256*len(chars)))]
        print(line)

src,dst=sys.argv[1],sys.argv[2]
w,h,px=read_pgm(src)
write_png_gray(dst,w,h,px)
print('converted',w,h,'->',dst)
if len(sys.argv)>3: ascii_art(w,h,px,int(sys.argv[3]))
