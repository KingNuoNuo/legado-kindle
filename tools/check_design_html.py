import re, os
p=r'D:\deepseek\legado-kindle\kpw6-ui-design.html'
s=open(p,encoding='utf-8').read()
for tag in ['div','figure','figcaption','span','svg','p','h1','h2','h3','h4','section','table','tr','td','th']:
    o=len(re.findall(r'<'+tag+r'(?:\s|>)', s)); c=len(re.findall(r'</'+tag+r'>', s))
    print(tag, o, c, 'OK' if o==c else 'MISMATCH')
print('bytes', os.path.getsize(p))
# check mockup stage blocks count
print('stages', s.count('class="stage'), 'devices', s.count('class="device"'), 'schemes', s.count('class="scheme"'))