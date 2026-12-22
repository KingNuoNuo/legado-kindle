import re, collections
p=r'D:\deepseek\legado-kindle\legado-kindle-rs\src\ui.rs'
lines=open(p,encoding='utf-8').read().split('\n')
func='?'
stats=collections.defaultdict(list)
for i,ln in enumerate(lines,1):
    m=re.match(r'\s*fn\s+(\w+)', ln)
    if m: func=m.group(1)
    # find draw_text(..., size, color) or draw_button(..., label, size, active)
    for m in re.finditer(r'(draw_text|draw_text_justified|draw_text_box_centered|draw_text_ink_left_center_y|draw_centered_text|draw_text_ink_left_center_y|draw_button)\(', ln):
        pass
    if any(k in ln for k in ['draw_text','draw_button','wrap_text','text_width','measure_ink']):
        # capture numeric args near likely size positions
        nums=[int(x) for x in re.findall(r'\b(\d{2})\b', ln)]
        if nums:
            stats[i]=(func, ln.strip()[:150], nums)
# recompute simpler: print all lines with sizes > 15 in draw calls
for i in sorted(stats):
    func, txt, nums = stats[i]
    print(i, func, nums, '|', txt)
