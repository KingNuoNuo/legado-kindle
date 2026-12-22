import os, struct, re
base = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin'
for tgt in ['kindlehf','kindlepw2']:
    print('=== TARGET', tgt)
    d = os.path.join(base, tgt)
    for f in sorted(os.listdir(d)):
        fp = os.path.join(d, f)
        data = open(fp, 'rb').read()
        mach = struct.unpack('<H', data[18:20])[0] if data[:4]==b'\x7fELF' else None
        cls = data[4] if data[:4]==b'\x7fELF' else None
        endian = data[5] if data[:4]==b'\x7fELF' else None
        go = data.find(b'\xff Go buildinf:') >= 0
        gor = len(re.findall(rb'goroutine ', data))
        rust = len(re.findall(rb'rustc|rust_begin_unwind|core::panicking|RUST_BACKTRACE', data))
        gcc = len(re.findall(rb'GCC:|clang version|GLIBCXX|libstdc\+\+', data))
        webkit = len(re.findall(rb'WebKit|JavaScriptCore|chromium|CEF|WebView', data, re.I))
        print(f'{f:16s} size={len(data):9d} elf={data[:4]==b"\x7fELF"} cls={cls} mach={mach} go={go} gor={gor} rust={rust} gcc={gcc} webkit={webkit}')
        if go:
            m = re.search(rb'go1\.[0-9]+(\.[0-9]+)?', data)
            print('   goversion:', m.group(0).decode() if m else '?')
            for pat in [rb'path\t([^\n]{0,80})', rb'mod\t([^\n]{0,80})']:
                for mm in list(re.finditer(pat, data))[:6]: print('   ', mm.group(0)[:100].decode('latin1'))
        # compiler comment
        m = re.search(rb'GCC: \([^)]+\) [0-9.]+', data)
        if m: print('   gcc:', m.group(0).decode('latin1'))