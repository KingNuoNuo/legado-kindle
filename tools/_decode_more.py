import base64, gzip, re
lines = open(r'D:/deepseek/legado-kindle/design/_more_popup_b64.txt','r', encoding='utf-8', errors='ignore').read().splitlines()
valid = [l.strip() for l in lines if l.strip() and re.fullmatch(r'[A-Za-z0-9+/=]+', l.strip()) and len(l.strip()) % 4 == 0]
b64 = ''.join(valid)
data = gzip.decompress(base64.b64decode(b64[:len(b64)//4*4], validate=False))
open(r'D:/deepseek/legado-kindle/design/_edit_page.pgm','wb').write(data)
print('bytes', len(data))
from PIL import Image
im = Image.open(r'D:/deepseek/legado-kindle/design/_edit_page.pgm')
im.save(r'D:/deepseek/legado-kindle/design/real-device-edit-content.png')
print('size', im.size)
