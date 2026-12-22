import re
p=r'D:\deepseek\legado-kindle\legado-kindle-rs\src\ui.rs'
lines=open(p,encoding='utf-8').read().split('\n')
for i in range(len(lines)-1):
    if 'canvas.fill_rect' in lines[i] and 'canvas.frame_rect' in lines[i+1]:
        print(i+1, repr(lines[i].strip()), '||', repr(lines[i+1].strip()))
