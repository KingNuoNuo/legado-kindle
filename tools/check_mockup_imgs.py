from PIL import Image
import os
d = r'D:\deepseek\legado-kindle\design\typography'
for n in ['scheme-a','scheme-b','scheme-c']:
    im = Image.open(os.path.join(d, n+'.png')).convert('L')
    w,h = im.size
    px = im.load()
    # ink bounding box of dark pixels (<120) and all non-white (<245)
    xs=[]; ys=[]
    for y in range(0,h,2):
        for x in range(0,w,2):
            if px[x,y] < 100:
                xs.append(x); ys.append(y)
    print(n, im.size, 'dark bbox', (min(xs),min(ys),max(xs),max(ys)) if xs else None)
    # row bands of dark ink count > 3 near bottom
    bands=[]; cur=None
    for y in range(0,h,2):
        cnt=sum(1 for x in range(0,w,2) if px[x,y] < 100)
        if cnt>2:
            if cur is None: cur=[y,y]
            else: cur[1]=y
        else:
            if cur is not None and cur[1]-cur[0]>=2: bands.append(cur)
            cur=None
    if cur: bands.append(cur)
    print('  bands top/bottom:', bands[:4], '...', bands[-5:])
