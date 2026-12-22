import re
fp = r'D:\deepseek\legado-kindle\tools\qq_js\PbphJxG0.js'
js = open(fp, encoding='utf-8', errors='replace').read()
i = js.rfind('export{')
print('export stmt at', i, 'len', len(js))
print(js[i:i+3000])
# find assignments to variables near 'trpc' list names
# search for 'a8' not possible (minified). find all const definitions that equal endpoints
for m in re.finditer(r'([A-Za-z_$][A-Za-z0-9_$]*)="trpc\.[^"]+"', js):
    print('ALIAS', m.group(1), '=', m.group(2))