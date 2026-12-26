from PIL import Image
im = Image.open(r'D:/deepseek/legado-kindle/design/real-device-effective.png').convert('L')
px = im.load(); w,h=im.size
# 右列 x 900..1200 之间找深色文字带（行）
bands=[]; inb=False
for y in range(800, 1560):
    cnt=sum(1 for x in range(880,1200) if px[x,y] < 100)
    dark = cnt > 40
    if dark and not inb: st=y; inb=True
    if not dark and inb:
        if y-st>6: bands.append((st,y-1))
        inb=False
print('right col text bands:', bands)
left=[]; inb=False
for y in range(800, 1560):
    cnt=sum(1 for x in range(480,800) if px[x,y] < 100)
    dark = cnt > 40
    if dark and not inb: st=y; inb=True
    if not dark and inb:
        if y-st>6: left.append((st,y-1))
        inb=False
print('left col text bands:', left)
