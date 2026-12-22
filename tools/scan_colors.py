import re, collections
p=r'D:\deepseek\legado-kindle\legado-kindle-rs\src\ui.rs'
lines=open(p,encoding='utf-8').read().split('\n')
cnt=collections.Counter()
for ln in lines:
    if 'draw_text' in ln or 'draw_centered_text' in ln or 'draw_text_ink' in ln:
        m=re.search(r',\s*(\d+)\)\s*;\s*$', ln.strip())
        if m: cnt[int(m.group(1))]+=1
print(sorted(cnt.items()))
# remaining fill_rect/frame_rect pairs
for i in range(len(lines)-1):
    if 'canvas.fill_rect' in lines[i] and 'canvas.frame_rect' in lines[i+1]:
        print('PAIR', i+1, repr(lines[i].strip()), '||', repr(lines[i+1].strip()))
