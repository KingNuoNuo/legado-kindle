import re
p=r'D:\deepseek\legado-kindle\legado-kindle-rs\src\ui.rs'
lines=open(p,encoding='utf-8').read().split('\n')
print('--- lines with numeric font-size args in draw/width calls ---')
for i,ln in enumerate(lines,1):
    if ln.lstrip().startswith(('fn ','pub fn ')): continue
    if any(k in ln for k in ['.draw_text(', '.draw_text_box_centered(', '.draw_text_ink_left_center_y(', '.draw_centered_text(', '.draw_button(', '.wrap_text(', '.text_width(', '.measure_ink(', '.fit_text(']):
        m=re.search(r', (\d+), (?:if |G_|255|0|68|85|102|119)', ln)
        if m and not any(k in ln for k in ['.draw_text(canvas, margin_h','.draw_text(canvas, x','.draw_text(canvas, 56, ty','.draw_text(canvas, 48, 18','.draw_text(canvas, 56, 14']):
            # could be coordinate; try detect numeric right before color-like expr at end
            m2=re.search(r', (\d{2}), (?:(?:if |G_|255|0|34|68|85|102|119)\b[^\n]*?)\);\s*$', ln)
            if m2: print(i, ln.strip()[:160])
print('--- fs token usage counts ---')
import collections
c=collections.Counter(re.findall(r'\bFS_[A-Z0-9]+\b', '\n'.join(lines)))
print(sorted(c.items()))
print('--- leftover suspicious gray literals in ui.rs ---')
for i,ln in enumerate(lines,1):
    if 'draw_' in ln or 'fill_rect' in ln or 'frame_rect' in ln or 'fill_round_rect' in ln or 'stroke_round_rect' in ln:
        for m in re.finditer(r', (\d+)\);?\s*$', ln):
            v=int(m.group(1))
            if v not in (0,17,34,51,68,85,102,119,136,153,170,187,204,221,238,255) and v>15:
                print('GRAY', i, v, ln.strip()[:140])
