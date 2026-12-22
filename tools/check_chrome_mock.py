from PIL import Image
import os
d = r'D:\deepseek\legado-kindle\design\chrome'
for n in ['scheme-a','scheme-b','scheme-c']:
    im = Image.open(os.path.join(d, n+'.png')).convert('L'); w,h=im.size; px=im.load()
    xs=[]; ys=[]
    for y in range(0,h,2):
        for x in range(0,w,2):
            if px[x,y] < 90: xs.append(x); ys.append(y)
    print(n, im.size, 'dark bbox', (min(xs),min(ys),max(xs),max(ys)))
    # bottom-most dark rows
    rows=[y for y in range(1400,h,2) if any(px[x,y]<90 for x in range(0,w,2))]
    print('  bottom dark y min/max:', (min(rows),max(rows)) if rows else None)
