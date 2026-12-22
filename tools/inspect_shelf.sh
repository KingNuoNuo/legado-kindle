#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y023/data/library.json /home/jinyu/library_src.json </dev/null
python3 - <<'PY'
import json
books=json.load(open('/home/jinyu/library_src.json'))
print('count', len(books))
for b in books:
    print({k: b[k] for k in ('id','title','author','chapter_count','source_path','last_read') if k in b})
PY
