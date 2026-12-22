import os
from PIL import Image
base = r'D:\deepseek\legado-kindle\screenshots\real038'
for n in ['rv1-reader','rv2-marked','rv4-layout','rv5-bright']:
    im = Image.open(os.path.join(base, n+'.pgm'))
    out = os.path.join(base, n+'.png')
    im.save(out)
    print(out, os.path.getsize(out))
