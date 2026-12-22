#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 30 scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/data/books/70661dc823514f6c/chapters.json /home/jinyu/jipin-chapters.json </dev/null
python3 - <<'PY'
import json, re
ch = json.load(open('/home/jinyu/jipin-chapters.json', encoding='utf-8'))
print('chapters', len(ch), 'total chars', sum(len(c['text']) for c in ch))
lens = sorted(len(c['text']) for c in ch)
print('len min/med/max', lens[0], lens[len(lens)//2], lens[-1], 'empty', sum(1 for x in lens if x == 0))
for i in [0, 8, 9, 10, 900, 962]:
    c = ch[i]
    print('---', i, c['title'], 'len', len(c['text']))
    print(repr(c['text'][:160]))
bad = [c for c in ch if '<' in c['text'] or '&' in c['text'] or 'display' in c['text']]
print('bad-ish', len(bad), [b['title'] for b in bad[:5]])
dup = [c for c in ch if c['text'].startswith(c['title']) or c['text'].startswith(c['title'].split(' ')[0] + '\n')]
print('dup-head', len(dup), [d['title'] for d in dup[:5]])
# check forbidden line-start chars in paragraphs (not pagination)
print('chars total', sum(len(c['text']) for c in ch))
PY
