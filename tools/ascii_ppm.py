import sys
def read_ppm(path):
    data=open(path,'rb').read(); idx=0; tok=[]
    while len(tok)<4:
        while data[idx:idx+1].isspace(): idx+=1
        if data[idx:idx+1]==b'#': idx=data.index(b'\n',idx)+1; continue
        j=idx
        while not data[j:j+1].isspace(): j+=1
        tok.append(data[idx:j]); idx=j
    idx+=1
    w,h=int(tok[1]),int(tok[2]); return w,h,data[idx:idx+w*h*3]
w,h,rgb=read_ppm(sys.argv[1])
# stats
import collections
vals=collections.Counter()
for i in range(0,len(rgb),3*997):
    vals[(rgb[i]+rgb[i+1]+rgb[i+2])//3//32]+=1
print("size",w,h,"lum_hist_8bins",[vals.get(k,0) for k in range(8)])
cols=int(sys.argv[2]) if len(sys.argv)>2 else 64
rows=max(1,int(cols*h/w*0.5))
chars=" .:-=+*#%@"
for ry in range(rows):
    line=""
    for rx in range(cols):
        x0=rx*w//cols; x1=max(x0+1,(rx+1)*w//cols)
        y0=ry*h//rows; y1=max(y0+1,(ry+1)*h//rows)
        tot=0; n=0
        stepx=max(1,(x1-x0)//6); stepy=max(1,(y1-y0)//6)
        for y in range(y0,y1,stepy):
            for x in range(x0,x1,stepx):
                i=(y*w+x)*3
                tot += (rgb[i]+rgb[i+1]+rgb[i+2])//3; n+=1
        v=tot/max(n,1)
        line += chars[min(len(chars)-1,int((255-v)/256*len(chars)))]
    print(line)
