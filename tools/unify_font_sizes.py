import re
p=r'D:\deepseek\legado-kindle\legado-kindle-rs\src\ui.rs'
src=open(p,encoding='utf-8').read()
lines=src.split('\n')
tok={58:'FS_DISPLAY',52:'FS_H1',48:'FS_H1',44:'FS_H1',42:'FS_BUTTON',40:'FS_INPUT',38:'FS_H2',36:'FS_H2',34:'FS_ITEM',33:'FS_ITEM',32:'FS_ITEM',30:'FS_ITEM',29:'FS_BUTTON',28:'FS_BODY',27:'FS_BODY',26:'FS_META',25:'FS_META',24:'FS_META',23:'FS_META',22:'FS_META'}
def conv(n):
    return tok.get(int(n), n)
changed=0
for i,ln in enumerate(lines):
    if ln.lstrip().startswith(('fn ','pub fn ')):
        continue
    orig=ln
    if 'draw_button(' in ln:
        if 'KB_W, KB_H, &s, 50, false' in ln:
            ln=ln.replace(', 50, false', ', FS_KEY, false')
        else:
            ln=re.sub(r', (\d+), ((?:true|false|self\.ime\.ascii))\);', lambda m: f', FS_BUTTON, {m.group(2)});', ln)
    elif 'draw_centered_text(' in ln:
        ln=re.sub(r', (\d+), (G_\w+|\d+)\);\s*$', lambda m: f', FS_BUTTON, {m.group(2)});', ln)
    elif any(k in ln for k in ['.draw_text(', '.draw_text_box_centered(', '.draw_text_ink_left_center_y(']):
        if '.draw_text_box_centered(canvas, bx, CAND_Y, KB_W, 86, &s, 48, 0)' in ln:
            ln=ln.replace(', &s, 48, 0);', ', &s, FS_KEY, 0);')
        else:
            m=re.search(r', (\d+), (G_\w+|\d+)\);\s*$', ln)
            if m:
                ln=ln[:m.start(1)]+conv(m.group(1))+ln[m.end(1):]
    # size args in width/measure/wrap/fit helper calls
    for fn in ['text_width','measure_ink']:
        def repl(m):
            n=int(m.group(2)); return m.group(1)+conv(n)+m.group(3)
        ln=re.sub(r'(\.'+fn+r'\([^()]*?,\s*)(\d+)(\))', repl, ln)
    def replfit(m):
        n=int(m.group(2)); return m.group(1)+conv(n)+m.group(3)
    ln=re.sub(r'(fit_text\([^;]*, )(\d+)(, [A-Za-z_]+\))', replfit, ln)
    ln=re.sub(r'(\.wrap_text\([^;]*, )(\d+)(, )', replfit, ln)
    if ln!=orig:
        lines[i]=ln; changed+=1
open(p,'w',encoding='utf-8',newline='').write('\n'.join(lines))
print('changed lines', changed)
# report remaining numeric size args in draw/width calls
for i,ln in enumerate(lines,1):
    if any(k in ln for k in ['.draw_text(', '.draw_button(', '.draw_centered_text(', '.draw_text_box_centered(', '.draw_text_ink_left_center_y(', '.text_width(', '.measure_ink(', '.fit_text(', '.wrap_text(']):
        m=re.search(r', (\d{2}), (?:G_\w+|\d+|true|false)\)?', ln)
        if m: print('REMAIN', i, ln.strip()[:160])
