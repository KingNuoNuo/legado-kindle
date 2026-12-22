import re
p=r'D:\deepseek\legado-kindle\legado-kindle-rs\src\ui.rs'
src=open(p,encoding='utf-8').read()
lines=src.split('\n')
mapping={30:34, 60:68, 70:85, 80:85, 90:102, 100:102, 110:119, 120:119, 140:136, 160:153, 220:221, 225:221}
changed=0
for i,ln in enumerate(lines):
    if ('draw_text' in ln or 'draw_centered_text' in ln or 'draw_text_ink' in ln) and ln.rstrip().endswith(');'):
        m=re.search(r',\s*(\d+)\);\s*$', ln)
        if m:
            c=int(m.group(1))
            if c in mapping:
                ln=ln[:m.start(1)] + str(mapping[c]) + ln[m.end(1):]
                lines[i]=ln; changed+=1
open(p,'w',encoding='utf-8',newline='').write('\n'.join(lines))
print('quantized color calls:', changed)
