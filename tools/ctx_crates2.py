import re, os
base = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
w = open(os.path.join(base,'kindle-worker'),'rb').read().decode('latin1')
reg = sorted(set(re.findall(r'/cargo/registry/([A-Za-z0-9_\-]+)-[0-9]', w)))
print(len(reg)); print(', '.join(reg))
m = open(os.path.join(base,'kindle-legado'),'rb').read().decode('latin1')
i = w.find('kindle-pages')
print('WORKER kindle-pages ctx:', ''.join(c if 32<=ord(c)<127 else '.' for c in w[max(0,i-500):i+500]))
# find qt/gtk/sdl/x11/framebuffer hints in main
for kw in ['X11','xcb','SDL','gtk','Qt','wayland','/dev/fb','fb0','/dev/input','evdev','ioctl','framebuffer','framebuffer']:
    print(kw, m.count(kw))