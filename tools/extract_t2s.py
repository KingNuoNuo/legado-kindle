import zlib, os
src = r'D:\deepseek\legado-kindle\legado-pro-src\app\src\main\assets\tc\t2s.bin'
dst = r'D:\deepseek\legado-kindle\legado-kindle-rs\assets\t2s.raw'
os.makedirs(os.path.dirname(dst), exist_ok=True)
raw = zlib.decompress(open(src,'rb').read())
open(dst,'wb').write(raw)
print('wrote', dst, len(raw))
