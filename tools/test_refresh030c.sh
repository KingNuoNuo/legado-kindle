#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y030/data/library.json /home/jinyu/lib030.json </dev/null
python3 - <<'PY'
import json
p='/home/jinyu/lib030.json'
lib=json.load(open(p))
for b in lib:
    if 'long030' in b.get('source_path','') or 'long030' in b.get('title',''):
        b['last_read']=9999999999
        print('boost', b['title'], b['chapter_count'])
json.dump(lib, open(p,'w'), ensure_ascii=False)
PY
scp -O -q $KEY -P 2222 /home/jinyu/lib030.json root@127.0.0.1:/mnt/us/y030/data/library.json </dev/null
timeout 90 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; cd /mnt/us/y030; /mnt/us/y023/legado-kindle --data /mnt/us/y030/data --script /mnt/us/y030/script.txt > /mnt/us/y030/run.log 2>&1; echo rc=$?; grep -a -E "fb update|script tap|started" /mnt/us/y030/run.log | tail -40' </dev/null 2>&1 | tail -45
