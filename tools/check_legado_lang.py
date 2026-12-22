import re, os
p = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-legado'
data = open(p,'rb').read()
for kw in [b'rustc', b'panicked', b'cargo', b'Rust', b'gcc', b'clang', b'GCC:', b'.comment', b'libc', b'GLIBC', b'resvg', b'usvg', b'tiny-skia', b'fontdb', b'ttf-parser', b'rustybuzz', b'cosmic', b'Fira', b'Noto']:
    print(kw, data.count(kw))
# look for compiler comment section
i = data.find(b'GCC:')
print('gcc idx', i, data[i-40:i+200] if i>0 else b'')
i = data.find(b'rustc')
print('rustc idx', i, data[i-100:i+300] if i>0 else b'')
# check ELF class/machine & interpreter
print(data[:20].hex())
# check strings 'svg-hooks' context
i = data.find(b'svg-hooks')
print('svg-hooks ctx:', repr(data[i-200:i+300]))
# 'circle' context
for m in re.finditer(rb'circle', data):
    print('circle ctx', repr(data[m.start()-60:m.start()+60]))
