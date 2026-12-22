import re
p=r'D:\deepseek\legado-kindle\legado-kindle-rs\src\ui.rs'
lines=open(p,encoding='utf-8').read().split('\n')
for i,ln in enumerate(lines,1):
    if ln.lstrip().startswith(('fn ','pub fn ')): continue
    if any(k in ln for k in ['.draw_text(', '.draw_text_box_centered(', '.draw_text_ink_left_center_y(', '.draw_centered_text(', '.draw_button(', '.wrap_text(', '.text_width(', '.measure_ink(', '.fit_text(']):
        # flag lines containing a size-looking numeric 20..60 that is not a coordinate? crude: show lines with ", NN, " where NN in 20..60 and not FS
        hits=[m.group(1) for m in re.finditer(r', (\d{2})\s*[,)]', ln) if 20 <= int(m.group(1)) <= 60]
        if hits and not any(k in ln for k in ['draw_text(canvas, margin_h','draw_text(canvas, x','draw_text(canvas, 56, ty','draw_text(canvas, 48, 18','draw_text(canvas, 56, 14']):
            # skip coordinate commas? print anyway for review
            print(i, hits, '|', ln.strip()[:170])
